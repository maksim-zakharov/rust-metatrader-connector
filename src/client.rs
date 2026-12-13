//! Асинхронный WS-клиент MT5 Web Terminal.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures_util::{SinkExt, StreamExt};
use parking_lot::Mutex;
use tokio::sync::{mpsc, oneshot, Notify};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message;
use tracing::{debug, info, warn};

use crate::config::Mt5Config;
use crate::constants::{
    canonical_symbol, nearest_supported_period, period_enum_from_minutes, period_minutes_from_tf,
    resolve_api_symbol, tf_key_from_minutes, CMD_ACCOUNT, CMD_FULL_SYMBOLS, CMD_HANDSHAKE,
    CMD_LOGIN, CMD_PING, CMD_RATES, CMD_SUBSCRIBE, CMD_SYMBOLS_LIST, CMD_TICK_EVENT,
    DEFAULT_SERVER_OFFSET_SEC, FRAME_HEADER_LEN, WS_COMMAND_TIMEOUT, WS_PING_INTERVAL,
};
use crate::crypto::{decrypt_aes_cbc, device_cid, encrypt_aes_cbc, static_key};
use crate::error::{Error, Result};
use crate::models::{
    aggregate_candles, Account, Candle, Quote, SymbolInfo, SymbolSwap, TickerInfo,
};
use crate::protocol::{
    build_handshake_body, build_id_list, build_inner, build_login_body, build_rates_body,
    merge_tick_into_quote, pack_frame, parse_account, parse_bars, parse_full_symbol_swap,
    parse_handshake, parse_login, parse_response, parse_symbols_list, parse_ticks, price_scale,
    server_offset_from_tick, LoginParams, Response, Tick,
};

struct PendingReq {
    frame: Vec<u8>,
    tx: oneshot::Sender<Response>,
}

struct SharedState {
    ready: bool,
    intentional_close: bool,
    auth_failed: bool,
    session_key: Vec<u8>,
    token: Vec<u8>,
    session: u64,
    pending: HashMap<u16, VecDeque<PendingReq>>,
    symbols: HashMap<String, SymbolInfo>,
    symbol_by_id: HashMap<u32, SymbolInfo>,
    last_quotes: HashMap<String, Quote>,
    quote_refs: HashMap<String, usize>,
    quote_chans: HashMap<String, Vec<mpsc::UnboundedSender<Quote>>>,
    active_subs: HashMap<u32, bool>,
    write_tx: Option<mpsc::UnboundedSender<Vec<u8>>>,
}

/// Клиент MT5 Web Terminal.
pub struct Mt5Client {
    config: Mt5Config,
    cid: Vec<u8>,
    state: Arc<Mutex<SharedState>>,
    ready_notify: Arc<Notify>,
    server_offset_sec: Arc<AtomicI64>,
    runtime_stop: Arc<Notify>,
    joined: Mutex<Option<tokio::task::JoinHandle<()>>>,
}

impl Mt5Client {
    /// Создать клиент (подключение через [`Self::connect`]).
    pub fn new(config: Mt5Config) -> Self {
        let static_k = static_key().unwrap_or_default();
        Self {
            cid: device_cid(&config.cid_seed),
            config,
            state: Arc::new(Mutex::new(SharedState {
                ready: false,
                intentional_close: false,
                auth_failed: false,
                session_key: static_k,
                token: Vec::new(),
                session: 0,
                pending: HashMap::new(),
                symbols: HashMap::new(),
                symbol_by_id: HashMap::new(),
                last_quotes: HashMap::new(),
                quote_refs: HashMap::new(),
                quote_chans: HashMap::new(),
                active_subs: HashMap::new(),
                write_tx: None,
            })),
            ready_notify: Arc::new(Notify::new()),
            server_offset_sec: Arc::new(AtomicI64::new(DEFAULT_SERVER_OFFSET_SEC)),
            runtime_stop: Arc::new(Notify::new()),
            joined: Mutex::new(None),
        }
    }

    /// Есть учётные данные.
    pub fn has_credentials(&self) -> bool {
        self.config.has_credentials()
    }

    /// WSS URL.
    pub fn ws_url(&self) -> &str {
        &self.config.endpoint.ws_url
    }

    /// Смещение серверного времени (сек).
    pub fn server_offset_sec(&self) -> i64 {
        self.server_offset_sec.load(Ordering::Relaxed)
    }

    /// Dial + handshake + login + каталог.
    pub async fn connect(&self) -> Result<()> {
        if !self.has_credentials() {
            return Err(Error::MissingCredentials);
        }
        {
            let st = self.state.lock();
            if st.ready {
                return Ok(());
            }
            if st.auth_failed {
                return Err(Error::AuthRejected(0));
            }
        }
        self.spawn_connection();
        self.wait_ready(Duration::from_secs(60)).await
    }

    /// Закрыть соединение.
    pub async fn close(&self) {
        {
            let mut st = self.state.lock();
            st.intentional_close = true;
            st.ready = false;
            st.write_tx = None;
            st.pending.clear();
            st.quote_chans.clear();
            st.quote_refs.clear();
        }
        self.runtime_stop.notify_waiters();
        let handle = self.joined.lock().take();
        if let Some(h) = handle {
            let _ = h.await;
        }
    }

    /// Каталог символов.
    pub async fn symbols(&self) -> Result<Vec<SymbolInfo>> {
        self.ensure_ready().await?;
        let mut out: Vec<_> = self.state.lock().symbols.values().cloned().collect();
        out.sort_by(|a, b| a.symbol.cmp(&b.symbol));
        Ok(out)
    }

    /// Снимок счёта (balance / equity / currency) через CMD_ACCOUNT.
    pub async fn account(&self) -> Result<Account> {
        self.ensure_ready().await?;
        let resp = self.request(CMD_ACCOUNT, &[]).await?;
        if resp.code != 0 {
            return Err(Error::protocol(format!("cmd 3 resCode={}", resp.code)));
        }
        Ok(parse_account(
            &resp.body,
            self.config.login,
            &self.config.endpoint.origin,
        ))
    }

    /// Инфо по символу.
    pub fn lookup_symbol(&self, symbol: &str) -> Option<SymbolInfo> {
        let key = resolve_api_symbol(symbol).to_ascii_uppercase();
        self.state.lock().symbols.get(&key).cloned()
    }

    /// Свопы символа через cmd 18 (full symbol → trade.swap_*).
    pub async fn get_symbol_swap(&self, symbol: &str) -> Result<SymbolSwap> {
        self.ensure_ready().await?;
        let info = self
            .lookup_symbol(symbol)
            .ok_or_else(|| Error::SymbolNotFound(symbol.to_string()))?;
        let last_price = self
            .state
            .lock()
            .last_quotes
            .get(&info.symbol)
            .map(|q| {
                if q.price > 0.0 {
                    q.price
                } else if q.last_price > 0.0 {
                    q.last_price
                } else if q.bid > 0.0 && q.ask > 0.0 {
                    (q.bid + q.ask) / 2.0
                } else {
                    q.bid.max(q.ask)
                }
            })
            .unwrap_or(0.0);
        let mut body = Vec::with_capacity(8);
        body.extend_from_slice(&1u32.to_le_bytes());
        body.extend_from_slice(&info.id.to_le_bytes());
        let resp = self.request(CMD_FULL_SYMBOLS, &body).await?;
        if resp.code != 0 {
            return Err(Error::protocol(format!("cmd 18 resCode={}", resp.code)));
        }
        parse_full_symbol_swap(&resp.body, &info.symbol, last_price)
    }

    /// История баров (from/to unix sec, 0 = без границы).
    pub async fn get_rates(
        &self,
        symbol: &str,
        period_minutes: i32,
        from_sec: i64,
        to_sec: i64,
    ) -> Result<Vec<Candle>> {
        let period_enum = period_enum_from_minutes(period_minutes)
            .ok_or(Error::UnsupportedPeriod(period_minutes))?;
        self.ensure_ready().await?;
        let info = self
            .lookup_symbol(symbol)
            .ok_or_else(|| Error::SymbolNotFound(symbol.to_string()))?;
        let offset = self.server_offset_sec();
        let mut srv_from = from_sec;
        let mut srv_to = to_sec;
        if srv_from > 0 {
            srv_from += offset;
        }
        if srv_to > 0 {
            srv_to += offset;
        }
        let body = build_rates_body(&info.mt5_symbol, period_enum, srv_from, srv_to);
        let resp = self.request(CMD_RATES, &body).await?;
        if resp.code != 0 {
            return Err(Error::protocol(format!("cmd 11 resCode={}", resp.code)));
        }
        let mut bars = parse_bars(&resp.body);
        for b in &mut bars {
            b.time -= offset;
        }
        Ok(bars)
    }

    /// Свечи по tf (`15m`, `1h`, `D`) с агрегацией при необходимости.
    pub async fn get_candles(
        &self,
        symbol: &str,
        from_sec: i64,
        to_sec: i64,
        tf: &str,
    ) -> Result<Vec<Candle>> {
        let minutes = period_minutes_from_tf(tf).unwrap_or(15);
        let base = nearest_supported_period(minutes);
        let mut bars = self.get_rates(symbol, base, from_sec, to_sec).await?;
        if base != minutes {
            bars = aggregate_candles(&bars, i64::from(minutes) * 60);
        }
        Ok(bars)
    }

    /// Последние котировки.
    pub fn snapshot_quotes(&self) -> Vec<Quote> {
        self.state.lock().last_quotes.values().cloned().collect()
    }

    /// Тикеры: каталог + last quotes.
    pub async fn tickers(&self) -> Result<Vec<TickerInfo>> {
        let symbols = self.symbols().await?;
        let quotes = self.state.lock().last_quotes.clone();
        Ok(symbols
            .into_iter()
            .map(|s| {
                let q = quotes.get(&s.symbol);
                TickerInfo {
                    symbol: s.symbol.clone(),
                    contract: s.symbol.clone(),
                    last: q.map(|x| x.price).unwrap_or(0.0),
                    bid: q.map(|x| x.bid).unwrap_or(0.0),
                    ask: q.map(|x| x.ask).unwrap_or(0.0),
                    digits: s.digits,
                    description: s.description,
                }
            })
            .collect())
    }

    /// Подписка на тики символа.
    pub async fn subscribe_quotes(&self, symbol: &str) -> Result<mpsc::UnboundedReceiver<Quote>> {
        let key = resolve_api_symbol(symbol).to_ascii_uppercase();
        if key.is_empty() {
            return Err(Error::SymbolNotFound(symbol.to_string()));
        }
        self.ensure_ready().await?;
        let (tx, rx) = mpsc::unbounded_channel();
        {
            let mut st = self.state.lock();
            *st.quote_refs.entry(key.clone()).or_insert(0) += 1;
            st.quote_chans.entry(key).or_default().push(tx);
        }
        let _ = self.flush_subscriptions().await;
        Ok(rx)
    }

    /// Отписка.
    pub async fn unsubscribe_quotes(&self, symbol: &str) {
        let key = resolve_api_symbol(symbol).to_ascii_uppercase();
        {
            let mut st = self.state.lock();
            match st.quote_refs.get(&key).copied() {
                Some(1) | Some(0) => {
                    st.quote_refs.remove(&key);
                    st.quote_chans.remove(&key);
                }
                Some(n) => {
                    st.quote_refs.insert(key, n - 1);
                }
                None => {}
            }
        }
        let _ = self.flush_subscriptions().await;
    }

    async fn ensure_ready(&self) -> Result<()> {
        if !self.has_credentials() {
            return Err(Error::MissingCredentials);
        }
        {
            let st = self.state.lock();
            if st.ready {
                return Ok(());
            }
            if st.auth_failed {
                return Err(Error::AuthRejected(0));
            }
        }
        if self.joined.lock().is_none() {
            self.spawn_connection();
        }
        self.wait_ready(Duration::from_secs(60)).await
    }

    async fn wait_ready(&self, max: Duration) -> Result<()> {
        let start = Instant::now();
        loop {
            {
                let st = self.state.lock();
                if st.ready {
                    return Ok(());
                }
                if st.auth_failed {
                    return Err(Error::AuthRejected(0));
                }
            }
            if start.elapsed() > max {
                return Err(Error::NotReady);
            }
            tokio::select! {
                _ = self.ready_notify.notified() => {}
                _ = tokio::time::sleep(Duration::from_millis(50)) => {}
            }
        }
    }

    fn spawn_connection(&self) {
        {
            let mut st = self.state.lock();
            st.intentional_close = false;
            st.auth_failed = false;
        }
        if self.joined.lock().is_some() {
            return;
        }
        let config = self.config.clone();
        let state = Arc::clone(&self.state);
        let ready_notify = Arc::clone(&self.ready_notify);
        let runtime_stop = Arc::clone(&self.runtime_stop);
        let server_offset = Arc::clone(&self.server_offset_sec);
        let cid = self.cid.clone();
        let handle = tokio::spawn(async move {
            if let Err(e) = run_session(
                config,
                cid,
                state,
                ready_notify,
                runtime_stop,
                server_offset,
            )
            .await
            {
                warn!("mt5 session: {e}");
            }
        });
        *self.joined.lock() = Some(handle);
    }

    async fn request(&self, cmd: u16, body: &[u8]) -> Result<Response> {
        {
            let st = self.state.lock();
            if !st.ready || st.write_tx.is_none() {
                return Err(Error::NotReady);
            }
        }
        raw_request(&self.state, cmd, body).await
    }

    async fn flush_subscriptions(&self) -> Result<()> {
        let (ids, desired, changed, write_tx, key) = {
            let st = self.state.lock();
            let mut desired: Vec<String> = st.quote_refs.keys().cloned().collect();
            desired.sort();
            let mut ids = Vec::new();
            for sym in &desired {
                if let Some(info) = st.symbols.get(sym) {
                    ids.push(info.id);
                }
            }
            ids.sort_unstable();
            let changed = ids.len() != st.active_subs.len()
                || ids.iter().any(|id| !st.active_subs.contains_key(id));
            (
                ids,
                desired,
                changed,
                st.write_tx.clone(),
                st.session_key.clone(),
            )
        };
        let Some(write_tx) = write_tx else {
            return Ok(());
        };
        if !changed {
            return Ok(());
        }
        let encrypted = encrypt_aes_cbc(&build_inner(CMD_SUBSCRIBE, &build_id_list(&ids)), &key)?;
        write_tx
            .send(pack_frame(&encrypted))
            .map_err(|_| Error::NotConnected)?;
        {
            let mut st = self.state.lock();
            st.active_subs = ids.into_iter().map(|id| (id, true)).collect();
        }
        info!(symbols = ?desired, "mt5: subscribe тики");
        Ok(())
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

async fn raw_request(state: &Arc<Mutex<SharedState>>, cmd: u16, body: &[u8]) -> Result<Response> {
    let (rx, maybe_send) = {
        let mut st = state.lock();
        let write_tx = st.write_tx.clone().ok_or(Error::NotConnected)?;
        let encrypted = encrypt_aes_cbc(&build_inner(cmd, body), &st.session_key)?;
        let frame = pack_frame(&encrypted);
        let (tx, rx) = oneshot::channel();
        let queue = st.pending.entry(cmd).or_default();
        let is_head = queue.is_empty();
        queue.push_back(PendingReq {
            frame: frame.clone(),
            tx,
        });
        (rx, is_head.then_some((write_tx, frame)))
    };
    if let Some((tx, frame)) = maybe_send {
        tx.send(frame).map_err(|_| Error::NotConnected)?;
    }
    match timeout(WS_COMMAND_TIMEOUT, rx).await {
        Ok(Ok(resp)) => Ok(resp),
        Ok(Err(_)) => Err(Error::ConnectionClosed),
        Err(_) => Err(Error::CommandTimeout(cmd)),
    }
}

fn ensure_rustls_provider() {
    // rustls 0.23: без process-level CryptoProvider падает ClientConfig.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
}

async fn run_session(
    config: Mt5Config,
    cid: Vec<u8>,
    state: Arc<Mutex<SharedState>>,
    ready_notify: Arc<Notify>,
    runtime_stop: Arc<Notify>,
    server_offset: Arc<AtomicI64>,
) -> Result<()> {
    ensure_rustls_provider();
    let mut request = config
        .endpoint
        .ws_url
        .as_str()
        .into_client_request()
        .map_err(|e| Error::WebSocket(e.to_string()))?;
    {
        let headers = request.headers_mut();
        headers.insert(
            "Origin",
            config
                .endpoint
                .origin
                .parse()
                .map_err(|e| Error::WebSocket(format!("Origin: {e}")))?,
        );
        headers.insert(
            "User-Agent",
            config
                .user_agent
                .parse()
                .map_err(|e| Error::WebSocket(format!("User-Agent: {e}")))?,
        );
        if !config.cookie.trim().is_empty() {
            headers.insert(
                "Cookie",
                config
                    .cookie
                    .parse()
                    .map_err(|e| Error::WebSocket(format!("Cookie: {e}")))?,
            );
        }
    }

    let (ws, _) = tokio_tungstenite::connect_async(request)
        .await
        .map_err(|e| Error::WebSocket(e.to_string()))?;
    let (mut sink, mut stream) = ws.split();
    let (write_tx, mut write_rx) = mpsc::unbounded_channel::<Vec<u8>>();

    {
        let mut st = state.lock();
        st.write_tx = Some(write_tx);
        st.session_key = static_key()?;
        st.pending.clear();
        st.active_subs.clear();
        st.ready = false;
    }

    let state_w = Arc::clone(&state);
    let writer = tokio::spawn(async move {
        while let Some(frame) = write_rx.recv().await {
            if sink.send(Message::Binary(frame.into())).await.is_err() {
                break;
            }
        }
        state_w.lock().write_tx = None;
    });

    let session = Arc::new(SessionHandle {
        state: Arc::clone(&state),
        server_offset: Arc::clone(&server_offset),
        config: config.clone(),
        cid,
    });

    // Read-loop должен идти ДО handshake — иначе ответы cmd 0/28/6 зависают в буфере.
    let reader_session = Arc::clone(&session);
    let reader_stop = Arc::clone(&runtime_stop);
    let reader = tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = reader_stop.notified() => break,
                msg = stream.next() => {
                    match msg {
                        Some(Ok(Message::Binary(data))) => {
                            if data.len() <= FRAME_HEADER_LEN {
                                continue;
                            }
                            reader_session.on_frame(&data[FRAME_HEADER_LEN..]);
                        }
                        Some(Ok(_)) => {}
                        Some(Err(e)) => {
                            debug!("mt5 read: {e}");
                            break;
                        }
                        None => break,
                    }
                }
            }
        }
    });

    if let Err(e) = session.handshake_and_login().await {
        warn!("mt5 handshake/login: {e}");
        if matches!(e, Error::AuthRejected(_)) {
            state.lock().auth_failed = true;
        }
        state.lock().ready = false;
        ready_notify.notify_waiters();
        runtime_stop.notify_waiters();
        reader.abort();
        writer.abort();
        return Err(e);
    }

    {
        let mut st = state.lock();
        st.ready = true;
        st.auth_failed = false;
    }
    ready_notify.notify_waiters();
    info!(
        url = %config.endpoint.ws_url,
        login = config.login,
        "mt5: готово (handshake + login + каталог)"
    );

    let ping_state = Arc::clone(&state);
    let ping_stop = Arc::clone(&runtime_stop);
    let ping_task = tokio::spawn(async move {
        let mut ticker = tokio::time::interval(WS_PING_INTERVAL);
        loop {
            tokio::select! {
                _ = ping_stop.notified() => break,
                _ = ticker.tick() => {
                    if ping_state.lock().write_tx.is_none() {
                        break;
                    }
                    if raw_request(&ping_state, CMD_PING, &[]).await.is_err() {
                        warn!("mt5: ping не прошёл");
                        break;
                    }
                }
            }
        }
    });

    tokio::select! {
        _ = runtime_stop.notified() => {}
        _ = reader => {}
    }

    ping_task.abort();
    writer.abort();
    {
        let mut st = state.lock();
        st.ready = false;
        st.write_tx = None;
        st.pending.clear();
    }
    ready_notify.notify_waiters();
    Ok(())
}

struct SessionHandle {
    state: Arc<Mutex<SharedState>>,
    server_offset: Arc<AtomicI64>,
    config: Mt5Config,
    cid: Vec<u8>,
}

impl SessionHandle {
    async fn handshake_and_login(&self) -> Result<()> {
        let token = self.state.lock().token.clone();
        let hs = raw_request(&self.state, CMD_HANDSHAKE, &build_handshake_body(&token)).await?;
        if hs.code != 0 {
            return Err(Error::protocol(format!("handshake: resCode={}", hs.code)));
        }
        let result = parse_handshake(&hs.body)?;
        {
            let mut st = self.state.lock();
            st.token = result.token;
            st.session_key = result.session_key;
        }
        let session = self.state.lock().session;
        let login_resp = raw_request(
            &self.state,
            CMD_LOGIN,
            &build_login_body(&LoginParams {
                login: self.config.login,
                password: self.config.password.clone(),
                cid: self.cid.clone(),
                version: self.config.version,
                url: format!("{}/terminal", self.config.endpoint.origin),
                session,
                ..Default::default()
            }),
        )
        .await?;
        if login_resp.code != 0 {
            return Err(Error::AuthRejected(login_resp.code));
        }
        if let Ok(parsed) = parse_login(&login_resp.body) {
            self.state.lock().session = parsed.session;
        }
        self.load_catalog().await
    }

    async fn load_catalog(&self) -> Result<()> {
        let resp = raw_request(&self.state, CMD_SYMBOLS_LIST, &[]).await?;
        if resp.code != 0 {
            return Err(Error::protocol(format!("cmd 6 resCode={}", resp.code)));
        }
        let list = parse_symbols_list(&resp.body)?;
        let mut st = self.state.lock();
        st.symbols.clear();
        st.symbol_by_id.clear();
        for mut s in list {
            s.mt5_symbol = s.symbol.clone();
            s.symbol = canonical_symbol(&s.mt5_symbol);
            if st.symbols.contains_key(&s.symbol) {
                continue;
            }
            st.symbol_by_id.insert(s.id, s.clone());
            st.symbols.insert(s.symbol.clone(), s);
        }
        info!(count = st.symbols.len(), "mt5: каталог символов загружен");
        Ok(())
    }

    fn on_frame(&self, encrypted: &[u8]) {
        let key = self.state.lock().session_key.clone();
        let plain = match decrypt_aes_cbc(encrypted, &key) {
            Ok(p) => p,
            Err(e) => {
                debug!("mt5 decrypt: {e}");
                return;
            }
        };
        let resp = match parse_response(&plain) {
            Ok(r) => r,
            Err(_) => return,
        };

        let mut next_frame = None;
        let mut delivered = false;
        {
            let mut st = self.state.lock();
            if let Some(queue) = st.pending.get_mut(&resp.command) {
                if let Some(head) = queue.pop_front() {
                    let _ = head.tx.send(resp.clone());
                    delivered = true;
                    if let Some(next) = queue.front() {
                        next_frame = Some(next.frame.clone());
                    }
                }
            }
            if let Some(frame) = next_frame {
                if let Some(tx) = &st.write_tx {
                    let _ = tx.send(frame);
                }
            }
        }
        if delivered {
            return;
        }
        if resp.command == CMD_TICK_EVENT {
            self.on_ticks(parse_ticks(&resp.body));
        }
    }

    fn on_ticks(&self, ticks: Vec<Tick>) {
        for tick in ticks {
            let (quote, senders) = {
                let mut st = self.state.lock();
                let Some(info) = st.symbol_by_id.get(&tick.symbol_id).cloned() else {
                    continue;
                };
                let key = info.symbol.to_ascii_uppercase();
                let prev = st.last_quotes.get(&key).cloned().unwrap_or_default();
                let had = st.last_quotes.contains_key(&key);
                let now = now_ms();
                let offset = server_offset_from_tick(tick.time_ms(), now);
                if (-14 * 3600..=14 * 3600).contains(&offset) {
                    self.server_offset.store(offset, Ordering::Relaxed);
                }
                let quote = merge_tick_into_quote(
                    &prev,
                    had,
                    &tick,
                    &info.symbol,
                    price_scale(info.digits),
                    now,
                );
                if quote.price <= 0.0 {
                    continue;
                }
                st.last_quotes.insert(key.clone(), quote.clone());
                let senders = st.quote_chans.get(&key).cloned().unwrap_or_default();
                (quote, senders)
            };
            for tx in senders {
                let _ = tx.send(quote.clone());
            }
        }
    }
}

impl Drop for Mt5Client {
    fn drop(&mut self) {
        self.runtime_stop.notify_waiters();
    }
}

/// Ключ таймфрейма для UI.
pub fn candle_tf_key(tf: &str) -> String {
    period_minutes_from_tf(tf)
        .map(tf_key_from_minutes)
        .unwrap_or_else(|| tf.trim().to_ascii_lowercase())
}
