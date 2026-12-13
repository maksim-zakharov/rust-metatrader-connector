//! Бинарный протокол MT5 Web Terminal.

use rand::RngCore;

use crate::constants::{
    BAR_RECORD_LEN, CID_LEN, FRAME_HEADER_LEN, FULL_SYMBOL_CONTRACT_OFFSET,
    FULL_SYMBOL_CURRENCY_PROFIT_OFFSET, FULL_SYMBOL_DIGITS_OFFSET, FULL_SYMBOL_POINT_OFFSET,
    FULL_SYMBOL_RECORD_LEN, FULL_SYMBOL_TRADE_OFFSET, INNER_HEADER_LEN, PASSWORD_HASH_LEN,
    SYMBOL_RECORD_LEN, TICK_RECORD_LEN, TOKEN_LEN, TRADE_SWAP_LONG_OFFSET, TRADE_SWAP_MODE_OFFSET,
    TRADE_SWAP_SHORT_OFFSET,
};
use crate::crypto::{hex_decode, hex_encode};
use crate::error::{Error, Result};
use crate::models::{Candle, SymbolSwap};

/// Линейный сериализатор (Ac.serialize).
#[derive(Debug, Default)]
pub struct Builder {
    buf: Vec<u8>,
}

impl Builder {
    /// Новый сериализатор.
    pub fn new() -> Self {
        Self {
            buf: Vec::with_capacity(256),
        }
    }

    /// Буфер.
    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    /// Буфер по ссылке.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buf
    }

    /// u8.
    pub fn u8(mut self, v: u8) -> Self {
        self.buf.push(v);
        self
    }

    /// u16 LE.
    pub fn u16(mut self, v: u16) -> Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }

    /// i32 LE.
    pub fn i32(mut self, v: i32) -> Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }

    /// u32 LE.
    pub fn u32(mut self, v: u32) -> Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }

    /// u64 LE.
    pub fn u64(mut self, v: u64) -> Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }

    /// f64 LE.
    pub fn f64(mut self, v: f64) -> Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }

    /// UTF-16LE fixed field.
    pub fn str16(mut self, s: &str, max_chars: usize, byte_len: usize) -> Self {
        self.buf
            .extend_from_slice(&encode_str16_field(s, max_chars, byte_len));
        self
    }

    /// Raw fixed length.
    pub fn raw(mut self, data: &[u8], byte_len: usize) -> Self {
        let mut field = vec![0u8; byte_len];
        let n = data.len().min(byte_len);
        field[..n].copy_from_slice(&data[..n]);
        self.buf.extend_from_slice(&field);
        self
    }
}

fn encode_str16_field(s: &str, max_chars: usize, byte_len: usize) -> Vec<u8> {
    let mut units: Vec<u16> = s.encode_utf16().collect();
    if max_chars > 0 && units.len() > max_chars {
        units.truncate(max_chars);
    }
    let mut field = vec![0u8; byte_len];
    for (i, u) in units.into_iter().enumerate() {
        if 2 * i + 1 >= byte_len {
            break;
        }
        field[2 * i..2 * i + 2].copy_from_slice(&u.to_le_bytes());
    }
    field
}

/// Линейный парсер.
#[derive(Debug)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    err: Option<String>,
}

impl<'a> Reader<'a> {
    /// Парсер с offset.
    pub fn new(data: &'a [u8], offset: usize) -> Self {
        Self {
            data,
            pos: offset,
            err: None,
        }
    }

    /// Первая ошибка.
    pub fn err(&self) -> Option<&str> {
        self.err.as_deref()
    }

    /// Позиция.
    pub fn pos(&self) -> usize {
        self.pos
    }

    fn need(&mut self, n: usize) -> bool {
        if self.err.is_some() {
            return false;
        }
        if self.pos + n > self.data.len() {
            self.err = Some(format!(
                "parse: выход за границы (pos={} need={} len={})",
                self.pos,
                n,
                self.data.len()
            ));
            return false;
        }
        true
    }

    /// u8.
    pub fn u8(&mut self) -> u8 {
        if !self.need(1) {
            return 0;
        }
        let v = self.data[self.pos];
        self.pos += 1;
        v
    }

    /// u16.
    pub fn u16(&mut self) -> u16 {
        if !self.need(2) {
            return 0;
        }
        let v = u16::from_le_bytes(self.data[self.pos..self.pos + 2].try_into().unwrap());
        self.pos += 2;
        v
    }

    /// i32.
    pub fn i32(&mut self) -> i32 {
        if !self.need(4) {
            return 0;
        }
        let v = i32::from_le_bytes(self.data[self.pos..self.pos + 4].try_into().unwrap());
        self.pos += 4;
        v
    }

    /// u32.
    pub fn u32(&mut self) -> u32 {
        if !self.need(4) {
            return 0;
        }
        let v = u32::from_le_bytes(self.data[self.pos..self.pos + 4].try_into().unwrap());
        self.pos += 4;
        v
    }

    /// i64.
    pub fn i64(&mut self) -> i64 {
        if !self.need(8) {
            return 0;
        }
        let v = i64::from_le_bytes(self.data[self.pos..self.pos + 8].try_into().unwrap());
        self.pos += 8;
        v
    }

    /// u64.
    pub fn u64(&mut self) -> u64 {
        if !self.need(8) {
            return 0;
        }
        let v = u64::from_le_bytes(self.data[self.pos..self.pos + 8].try_into().unwrap());
        self.pos += 8;
        v
    }

    /// f64.
    pub fn f64(&mut self) -> f64 {
        if !self.need(8) {
            return 0.0;
        }
        let v = f64::from_le_bytes(self.data[self.pos..self.pos + 8].try_into().unwrap());
        self.pos += 8;
        v
    }

    /// UTF-16LE fixed.
    pub fn str16(&mut self, byte_len: usize) -> String {
        if !self.need(byte_len) {
            return String::new();
        }
        let s = decode_utf16_le(&self.data[self.pos..self.pos + byte_len]);
        self.pos += byte_len;
        s
    }

    /// Raw fixed.
    pub fn raw(&mut self, byte_len: usize) -> Vec<u8> {
        if !self.need(byte_len) {
            return Vec::new();
        }
        let out = self.data[self.pos..self.pos + byte_len].to_vec();
        self.pos += byte_len;
        out
    }
}

/// UTF-16LE до первого 0.
pub fn decode_utf16_le(field: &[u8]) -> String {
    let mut units = Vec::with_capacity(field.len() / 2);
    let mut i = 0;
    while i + 1 < field.len() {
        let u = u16::from_le_bytes([field[i], field[i + 1]]);
        if u == 0 {
            break;
        }
        units.push(u);
        i += 2;
    }
    String::from_utf16_lossy(&units).trim().to_string()
}

/// Inner до шифрования: [rnd][rnd][cmd][body].
pub fn build_inner(cmd: u16, body: &[u8]) -> Vec<u8> {
    let mut inner = vec![0u8; INNER_HEADER_LEN + body.len()];
    let mut rnd = [0u8; 2];
    rand::thread_rng().fill_bytes(&mut rnd);
    inner[0] = rnd[0];
    inner[1] = rnd[1];
    inner[2..4].copy_from_slice(&cmd.to_le_bytes());
    inner[INNER_HEADER_LEN..].copy_from_slice(body);
    inner
}

/// Исходящий кадр: [len][1][encrypted].
pub fn pack_frame(encrypted: &[u8]) -> Vec<u8> {
    let mut frame = vec![0u8; FRAME_HEADER_LEN + encrypted.len()];
    frame[0..4].copy_from_slice(&(encrypted.len() as u32).to_le_bytes());
    frame[4..8].copy_from_slice(&1u32.to_le_bytes());
    frame[FRAME_HEADER_LEN..].copy_from_slice(encrypted);
    frame
}

/// Расшифрованный ответ.
#[derive(Debug, Clone)]
pub struct Response {
    /// resCommand.
    pub command: u16,
    /// resCode (0 = OK).
    pub code: u8,
    /// Body.
    pub body: Vec<u8>,
}

/// Parse plain после decrypt.
pub fn parse_response(plain: &[u8]) -> Result<Response> {
    if plain.len() < 5 {
        return Err(Error::protocol(format!(
            "короткий ответ {} байт",
            plain.len()
        )));
    }
    Ok(Response {
        command: u16::from_le_bytes([plain[2], plain[3]]),
        code: plain[4],
        body: plain[5..].to_vec(),
    })
}

/// Тело handshake cmd 0.
pub fn build_handshake_body(token: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; TOKEN_LEN];
    let n = token.len().min(TOKEN_LEN);
    out[..n].copy_from_slice(&token[..n]);
    out
}

/// Результат handshake.
#[derive(Debug, Clone)]
pub struct HandshakeResult {
    /// Token 64 байта.
    pub token: Vec<u8>,
    /// Session AES key.
    pub session_key: Vec<u8>,
}

/// Parse handshake body.
pub fn parse_handshake(body: &[u8]) -> Result<HandshakeResult> {
    if body.len() < 2 + TOKEN_LEN + 16 {
        return Err(Error::protocol(format!(
            "handshake: короткое тело {}",
            body.len()
        )));
    }
    let token = body[2..2 + TOKEN_LEN].to_vec();
    let key = body[2 + TOKEN_LEN..].to_vec();
    match key.len() {
        16 | 24 | 32 => {}
        n => {
            return Err(Error::protocol(format!("handshake: ключ {n} байт")));
        }
    }
    Ok(HandshakeResult {
        token,
        session_key: key,
    })
}

/// Параметры login cmd 28.
#[derive(Debug, Clone)]
pub struct LoginParams {
    /// Номер счёта.
    pub login: u64,
    /// Пароль или hex-hash 320 символов.
    pub password: String,
    /// OTP.
    pub otp: String,
    /// Device cid 16 байт.
    pub cid: Vec<u8>,
    /// Версия терминала.
    pub version: u32,
    /// URL страницы.
    pub url: String,
    /// Сессия прошлого логина.
    pub session: u64,
}

impl Default for LoginParams {
    fn default() -> Self {
        Self {
            login: 0,
            password: String::new(),
            otp: String::new(),
            cid: vec![0; CID_LEN],
            version: 0,
            url: String::new(),
            session: 0,
        }
    }
}

fn truncate_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

fn clamp_i32(v: i64) -> i32 {
    if v > i32::MAX as i64 {
        i32::MAX
    } else if v < 0 {
        0
    } else {
        v as i32
    }
}

fn is_finite(values: &[f64]) -> bool {
    values.iter().all(|v| v.is_finite())
}

/// Тело cmd 28.
pub fn build_login_body(p: &LoginParams) -> Vec<u8> {
    let mut hash = None;
    let mut plain = String::new();
    if p.password.len() == 2 * PASSWORD_HASH_LEN {
        if let Ok(decoded) = hex_decode(&p.password) {
            if decoded.len() == PASSWORD_HASH_LEN {
                hash = Some(decoded);
            }
        }
    }
    let hash = hash.unwrap_or_else(|| {
        plain = truncate_chars(&p.password, 32);
        vec![0u8; PASSWORD_HASH_LEN]
    });
    let url = truncate_chars(&p.url, 128);
    let url_len = url.chars().count() as u32;
    Builder::new()
        .u32(p.version)
        .str16(&plain, 32, 64)
        .str16(&truncate_chars(&p.otp, 64), 64, 128)
        .raw(&p.cid, CID_LEN)
        .str16("", 32, 64)
        .str16("", 32, 64)
        .u64(0)
        .str16("", 64, 128)
        .u32(url_len)
        .str16(&url, 128, 256)
        .u64(p.login)
        .raw(&hash, PASSWORD_HASH_LEN)
        .u64(p.session)
        .into_bytes()
}

/// Результат login.
#[derive(Debug, Clone)]
pub struct LoginResult {
    /// Hex hash пароля.
    pub password_hash_hex: String,
    /// Session id.
    pub session: u64,
}

/// Parse login body.
pub fn parse_login(body: &[u8]) -> Result<LoginResult> {
    let mut r = Reader::new(body, 0);
    let hash = r.raw(PASSWORD_HASH_LEN);
    let session = r.u64();
    if let Some(e) = r.err() {
        return Err(Error::protocol(e.to_string()));
    }
    Ok(LoginResult {
        password_hash_hex: hex_encode(&hash),
        session,
    })
}

/// Декод тела CMD_ACCOUNT (layout как в MT5 Web Terminal / broker-wire-webterm).
///
/// `login` и `server` — из конфига вызывающего; `server` используется, если кадр пуст.
/// Короткое тело не ошибка: недостающие поля = 0 / пусто.
pub fn parse_account(body: &[u8], login: u64, server: &str) -> crate::models::Account {
    // u8 + i32 + i32 + f64 + f64 + w32 + u32 + u32 + w128 + u16 + w64 + w128 + i32 + u8
    let mut o = 0usize;
    let take = |o: &mut usize, n: usize| -> &[u8] {
        let s = (*o).min(body.len());
        *o = (*o + n).min(body.len());
        &body[s..*o]
    };
    let f64_at = |b: &[u8]| -> f64 {
        if b.len() < 8 {
            return 0.0;
        }
        f64::from_le_bytes(b[..8].try_into().unwrap())
    };
    let u16_at = |b: &[u8]| -> u16 {
        if b.len() < 2 {
            return 0;
        }
        u16::from_le_bytes(b[..2].try_into().unwrap())
    };
    let i32_at = |b: &[u8]| -> i32 {
        if b.len() < 4 {
            return 0;
        }
        i32::from_le_bytes(b[..4].try_into().unwrap())
    };

    let _ = take(&mut o, 1);
    let _ = take(&mut o, 4);
    let _ = take(&mut o, 4);
    let balance = f64_at(take(&mut o, 8));
    let mut equity = f64_at(take(&mut o, 8));
    let currency = decode_utf16_le(take(&mut o, 64));
    let _ = take(&mut o, 4);
    let _ = take(&mut o, 4);
    let _ = take(&mut o, 256);
    let leverage = u16_at(take(&mut o, 2));
    let parsed_server = decode_utf16_le(take(&mut o, 128));
    let _ = take(&mut o, 256);
    let timezone_shift_seconds = i32_at(take(&mut o, 4)) as i64;
    let daylight_mode = take(&mut o, 1).first().copied().unwrap_or(0);
    if equity == 0.0 {
        equity = balance;
    }
    crate::models::Account {
        login,
        balance,
        equity,
        currency,
        server: if parsed_server.is_empty() {
            server.to_string()
        } else {
            parsed_server
        },
        leverage,
        timezone_shift_seconds,
        daylight_mode,
    }
}

/// [count][id...].
pub fn build_id_list(ids: &[u32]) -> Vec<u8> {
    let mut b = Builder::new().u32(ids.len() as u32);
    for id in ids {
        b = b.u32(*id);
    }
    b.into_bytes()
}

/// Тело cmd 11.
pub fn build_rates_body(symbol: &str, period_enum: u16, from_sec: i64, to_sec: i64) -> Vec<u8> {
    Builder::new()
        .str16(&truncate_chars(symbol, 32), 32, 64)
        .u16(period_enum)
        .i32(clamp_i32(from_sec))
        .i32(clamp_i32(to_sec))
        .into_bytes()
}

/// Parse bars cmd 11.
pub fn parse_bars(body: &[u8]) -> Vec<Candle> {
    let n = body.len() / BAR_RECORD_LEN;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let rec = &body[i * BAR_RECORD_LEN..(i + 1) * BAR_RECORD_LEN];
        let t = i32::from_le_bytes(rec[0..4].try_into().unwrap()) as i64;
        let open = f64::from_le_bytes(rec[4..12].try_into().unwrap());
        let high = f64::from_le_bytes(rec[12..20].try_into().unwrap());
        let low = f64::from_le_bytes(rec[20..28].try_into().unwrap());
        let close = f64::from_le_bytes(rec[28..36].try_into().unwrap());
        let tick_vol = u32::from_le_bytes(rec[36..40].try_into().unwrap());
        let real_vol = f64::from_le_bytes(rec[40..48].try_into().unwrap());
        if t <= 0 || !is_finite(&[open, high, low, close]) || close <= 0.0 {
            continue;
        }
        let mut vol = real_vol;
        if vol <= 0.0 || vol.is_nan() {
            vol = tick_vol as f64;
        }
        out.push(Candle {
            time: t,
            open,
            high,
            low,
            close,
            volume: vol,
        });
    }
    out
}

/// Тик события 8.
#[derive(Debug, Clone)]
pub struct Tick {
    /// Symbol id.
    pub symbol_id: u32,
    /// Unix seconds.
    pub time: i64,
    /// Mask: 1 bid, 2 ask, 4 last.
    pub fields: u32,
    /// Bid.
    pub bid: f64,
    /// Ask.
    pub ask: f64,
    /// Last.
    pub last: f64,
    /// Tick volume.
    pub tick_volume: i64,
    /// Ms inside second.
    pub time_ms_delta: u32,
    /// Flags.
    pub flags: u16,
}

impl Tick {
    /// Время в мс.
    pub fn time_ms(&self) -> i64 {
        self.time * 1000 + self.time_ms_delta as i64
    }
}

/// Parse ticks.
pub fn parse_ticks(body: &[u8]) -> Vec<Tick> {
    let n = body.len() / TICK_RECORD_LEN;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let mut r = Reader::new(body, i * TICK_RECORD_LEN);
        let tick = Tick {
            symbol_id: r.u32(),
            time: r.i32() as i64,
            fields: r.u32(),
            bid: r.f64(),
            ask: r.f64(),
            last: r.f64(),
            tick_volume: r.i64(),
            time_ms_delta: r.u32(),
            flags: r.u16(),
        };
        if r.err().is_some() {
            break;
        }
        out.push(tick);
    }
    out
}

fn read_f64_at(data: &[u8], offset: usize) -> Option<f64> {
    let end = offset.checked_add(8)?;
    if end > data.len() {
        return None;
    }
    Some(f64::from_le_bytes(data[offset..end].try_into().ok()?))
}

fn read_u32_at(data: &[u8], offset: usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    if end > data.len() {
        return None;
    }
    Some(u32::from_le_bytes(data[offset..end].try_into().ok()?))
}

fn read_str16_at(data: &[u8], offset: usize, byte_len: usize) -> String {
    let end = offset.saturating_add(byte_len);
    if end > data.len() {
        return String::new();
    }
    decode_utf16_le(&data[offset..end])
}

/// Деньги за лот / сутки из сырого swap MT5.
pub fn swap_money_per_lot(
    mode: u32,
    raw: f64,
    point: f64,
    contract_size: f64,
    last_price: f64,
) -> f64 {
    if !raw.is_finite() {
        return 0.0;
    }
    match mode {
        0 => 0.0,
        1 => {
            // points
            if point > 0.0 && contract_size > 0.0 {
                raw * point * contract_size
            } else {
                raw
            }
        }
        2 | 3 | 4 | 5 => raw, // currency units / lot
        6 | 7 => {
            // annual interest %
            if last_price > 0.0 && contract_size > 0.0 {
                last_price * contract_size * (raw / 100.0) / 365.0
            } else {
                raw
            }
        }
        _ => raw,
    }
}

/// Parse cmd 18 body → свопы (count=1, одна запись FULL_SYMBOL).
pub fn parse_full_symbol_swap(
    body: &[u8],
    canonical: &str,
    last_price: f64,
) -> Result<SymbolSwap> {
    if body.len() < 4 {
        return Err(Error::protocol("full symbol: пустое тело"));
    }
    let count = u32::from_le_bytes(body[0..4].try_into().unwrap()) as usize;
    if count == 0 {
        return Err(Error::SymbolNotFound(canonical.to_string()));
    }
    if count != 1 || body.len() < 4 + FULL_SYMBOL_RECORD_LEN {
        return Err(Error::protocol(format!(
            "full symbol: count={count} len={}",
            body.len()
        )));
    }
    let rec = &body[4..4 + FULL_SYMBOL_RECORD_LEN];
    let digits = read_u32_at(rec, FULL_SYMBOL_DIGITS_OFFSET).unwrap_or(0) as i32;
    let point = read_f64_at(rec, FULL_SYMBOL_POINT_OFFSET).unwrap_or(0.0);
    let contract_size = read_f64_at(rec, FULL_SYMBOL_CONTRACT_OFFSET).unwrap_or(0.0);
    let currency = read_str16_at(rec, FULL_SYMBOL_CURRENCY_PROFIT_OFFSET, 64);
    let trade = &rec[FULL_SYMBOL_TRADE_OFFSET..];
    let swap_mode = read_u32_at(trade, TRADE_SWAP_MODE_OFFSET).unwrap_or(0);
    let swap_long_raw = read_f64_at(trade, TRADE_SWAP_LONG_OFFSET).unwrap_or(0.0);
    let swap_short_raw = read_f64_at(trade, TRADE_SWAP_SHORT_OFFSET).unwrap_or(0.0);
    Ok(SymbolSwap {
        symbol: canonical.to_string(),
        swap_long_raw,
        swap_short_raw,
        swap_mode,
        swap_long_per_lot: swap_money_per_lot(
            swap_mode,
            swap_long_raw,
            point,
            contract_size,
            last_price,
        ),
        swap_short_per_lot: swap_money_per_lot(
            swap_mode,
            swap_short_raw,
            point,
            contract_size,
            last_price,
        ),
        currency,
        point,
        contract_size,
        digits,
    })
}

/// Parse symbols cmd 6.
pub fn parse_symbols_list(body: &[u8]) -> Result<Vec<crate::models::SymbolInfo>> {
    if body.len() < 4 {
        return Err(Error::protocol("symbols: пустое тело"));
    }
    let count = u32::from_le_bytes(body[0..4].try_into().unwrap()) as usize;
    let mut out = Vec::with_capacity(count);
    let mut pos = 4;
    for _ in 0..count {
        if pos + SYMBOL_RECORD_LEN > body.len() {
            break;
        }
        let mut r = Reader::new(body, pos);
        let info = crate::models::SymbolInfo {
            symbol: r.str16(64),
            mt5_symbol: String::new(),
            description: r.str16(128),
            digits: r.u32() as i32,
            id: r.u32(),
            path: r.str16(256),
            calc_mode: r.u32() as i32,
            basis: r.str16(64),
            sector: r.u16() as i32,
        };
        if let Some(e) = r.err() {
            return Err(Error::protocol(e.to_string()));
        }
        if !info.symbol.is_empty() {
            out.push(info);
        }
        pos += SYMBOL_RECORD_LEN;
    }
    Ok(out)
}

/// Смещение серверного времени (сек), округлённое до 30 минут.
pub fn server_offset_from_tick(tick_ms: i64, now_ms: i64) -> i64 {
    const HALF_HOUR_MS: i64 = 30 * 60 * 1000;
    let diff = tick_ms - now_ms;
    let rounded = if diff < 0 {
        (diff - HALF_HOUR_MS / 2) / HALF_HOUR_MS
    } else {
        (diff + HALF_HOUR_MS / 2) / HALF_HOUR_MS
    };
    rounded * HALF_HOUR_MS / 1000
}

/// Убрать server TZ из времени тика.
pub fn normalize_tick_time(tick_ms: i64, now_ms: i64) -> i64 {
    if tick_ms <= 0 {
        return now_ms;
    }
    tick_ms - server_offset_from_tick(tick_ms, now_ms) * 1000
}

/// Делитель цен: 10^digits.
pub fn price_scale(digits: i32) -> f64 {
    if digits <= 0 {
        1.0
    } else {
        10f64.powi(digits)
    }
}

/// Слить тик в котировку.
pub fn merge_tick_into_quote(
    prev: &crate::models::Quote,
    had_prev: bool,
    tick: &Tick,
    symbol: &str,
    scale: f64,
    now_ms: i64,
) -> crate::models::Quote {
    use crate::constants::{TICK_FIELD_ASK, TICK_FIELD_BID, TICK_FIELD_LAST};
    use crate::models::Quote;

    let mut q = if had_prev {
        let mut q = prev.clone();
        q.symbol = symbol.to_string();
        q
    } else {
        Quote {
            symbol: symbol.to_string(),
            ..Default::default()
        }
    };
    let scale = if scale <= 0.0 { 1.0 } else { scale };
    let bid = tick.bid / scale;
    let ask = tick.ask / scale;
    let last = tick.last / scale;
    if tick.fields & TICK_FIELD_BID != 0 && bid > 0.0 {
        q.bid = bid;
    }
    if tick.fields & TICK_FIELD_ASK != 0 && ask > 0.0 {
        q.ask = ask;
    }
    if tick.fields & TICK_FIELD_LAST != 0 && last > 0.0 {
        q.last_price = last;
    }
    if tick.fields == 0 {
        if bid > 0.0 {
            q.bid = bid;
        }
        if ask > 0.0 {
            q.ask = ask;
        }
        if last > 0.0 {
            q.last_price = last;
        }
    }
    q.price = if q.bid > 0.0 && q.ask > 0.0 {
        (q.bid + q.ask) / 2.0
    } else if q.bid > 0.0 {
        q.bid
    } else if q.ask > 0.0 {
        q.ask
    } else {
        q.last_price
    };
    q.timestamp = normalize_tick_time(tick.time_ms(), now_ms);
    q
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{
        canonical_symbol, nearest_supported_period, period_enum_from_minutes,
        period_minutes_from_tf, resolve_api_symbol, CMD_LOGIN, INNER_HEADER_LEN, TICK_FIELD_ASK,
        TICK_FIELD_BID,
    };
    use crate::crypto::device_cid;
    use crate::models::{aggregate_candles, Quote};

    #[test]
    fn фрейминг_inner_и_pack() {
        let body = [1u8, 2, 3];
        let inner = build_inner(CMD_LOGIN, &body);
        assert_eq!(inner.len(), INNER_HEADER_LEN + 3);
        assert_eq!(u16::from_le_bytes([inner[2], inner[3]]), CMD_LOGIN);
        let frame = pack_frame(&[9, 9, 9, 9]);
        assert_eq!(u32::from_le_bytes(frame[0..4].try_into().unwrap()), 4);
        assert_eq!(u32::from_le_bytes(frame[4..8].try_into().unwrap()), 1);
    }

    #[test]
    fn parse_response_читает_команду() {
        let plain = [0xaa, 0xbb, 0x1c, 0x00, 0x00, 0xde, 0xad];
        let resp = parse_response(&plain).unwrap();
        assert_eq!(resp.command, CMD_LOGIN);
        assert_eq!(resp.code, 0);
        assert_eq!(resp.body, [0xde, 0xad]);
    }

    #[test]
    fn login_body_фиксированного_размера() {
        let body = build_login_body(&LoginParams {
            login: 1100097657,
            password: "secret".into(),
            cid: device_cid("seed"),
            url: "https://trade.alfaforex.ru/terminal".into(),
            ..Default::default()
        });
        assert_eq!(body.len(), 912);
        assert_eq!(body[4], b's');
        assert_eq!(body[5], 0);
        assert_eq!(body[6], b'e');
        assert_eq!(
            u64::from_le_bytes(body[736..744].try_into().unwrap()),
            1100097657
        );
    }

    #[test]
    fn parse_account_читает_balance_equity() {
        // Минимальный кадр до leverage/server (offset 353+) — заполняем 744 байт.
        let mut body = vec![0u8; 744];
        // offset 9: balance, 17: equity
        body[9..17].copy_from_slice(&12_345.67f64.to_le_bytes());
        body[17..25].copy_from_slice(&12_400.0f64.to_le_bytes());
        // currency UTF-16LE "USD" at 25..89
        let usd: Vec<u8> = "USD"
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        body[25..25 + usd.len()].copy_from_slice(&usd);
        // leverage at 353
        body[353..355].copy_from_slice(&100u16.to_le_bytes());
        // server UTF-16LE at 355..483
        let srv: Vec<u8> = "Demo-Server"
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        body[355..355 + srv.len()].copy_from_slice(&srv);
        // timezone at 739
        body[739..743].copy_from_slice(&10_800i32.to_le_bytes());

        let acc = parse_account(&body, 1100097657, "fallback");
        assert_eq!(acc.login, 1100097657);
        assert!((acc.balance - 12_345.67).abs() < 1e-9);
        assert!((acc.equity - 12_400.0).abs() < 1e-9);
        assert_eq!(acc.currency, "USD");
        assert_eq!(acc.server, "Demo-Server");
        assert_eq!(acc.leverage, 100);
        assert_eq!(acc.timezone_shift_seconds, 10_800);
    }

    #[test]
    fn rates_body_и_периоды() {
        let body = build_rates_body("XAUUSD", 16385, 1_700_000_000, 1_700_003_600);
        assert_eq!(body.len(), 64 + 2 + 4 + 4);
        assert_eq!(decode_utf16_le(&body[..64]), "XAUUSD");
        assert_eq!(u16::from_le_bytes(body[64..66].try_into().unwrap()), 16385);
        assert_eq!(period_enum_from_minutes(1440), Some(16408));
        assert_eq!(period_minutes_from_tf("15"), Some(15));
        assert_eq!(period_minutes_from_tf("1h"), Some(60));
        assert_eq!(period_minutes_from_tf("D"), Some(1440));
        assert_eq!(nearest_supported_period(120), 60);
        assert_eq!(nearest_supported_period(15), 15);
    }

    #[test]
    fn canonical_и_алиасы() {
        assert_eq!(canonical_symbol("XAUUSDrfd"), "XAUUSD");
        assert_eq!(canonical_symbol("#WTI"), "WTI");
        assert_eq!(canonical_symbol("#SBER"), "SBER");
        assert_eq!(resolve_api_symbol("GOLD"), "XAUUSD");
        assert_eq!(resolve_api_symbol("BRENT"), "LCO");
        assert_eq!(resolve_api_symbol("AAPL"), "AAPL");
    }

    #[test]
    fn parse_bars_48() {
        let mut rec = vec![0u8; BAR_RECORD_LEN];
        rec[0..4].copy_from_slice(&1_700_000_000u32.to_le_bytes());
        rec[4..12].copy_from_slice(&2000.5f64.to_le_bytes());
        rec[12..20].copy_from_slice(&2010f64.to_le_bytes());
        rec[20..28].copy_from_slice(&1990f64.to_le_bytes());
        rec[28..36].copy_from_slice(&2005f64.to_le_bytes());
        rec[36..40].copy_from_slice(&123u32.to_le_bytes());
        rec[40..48].copy_from_slice(&0f64.to_le_bytes());
        let bars = parse_bars(&rec);
        assert_eq!(bars.len(), 1);
        let b = &bars[0];
        assert_eq!(b.time, 1_700_000_000);
        assert_eq!(b.open, 2000.5);
        assert_eq!(b.volume, 123.0);
    }

    #[test]
    fn parse_ticks_50() {
        let mut rec = vec![0u8; TICK_RECORD_LEN];
        rec[0..4].copy_from_slice(&42u32.to_le_bytes());
        rec[4..8].copy_from_slice(&1_700_000_000u32.to_le_bytes());
        rec[8..12].copy_from_slice(&(TICK_FIELD_BID | TICK_FIELD_ASK).to_le_bytes());
        rec[12..20].copy_from_slice(&1.1f64.to_le_bytes());
        rec[20..28].copy_from_slice(&1.2f64.to_le_bytes());
        rec[28..36].copy_from_slice(&0f64.to_le_bytes());
        rec[36..44].copy_from_slice(&7i64.to_le_bytes());
        rec[44..48].copy_from_slice(&500u32.to_le_bytes());
        rec[48..50].copy_from_slice(&3u16.to_le_bytes());
        let ticks = parse_ticks(&rec);
        assert_eq!(ticks.len(), 1);
        let tk = &ticks[0];
        assert_eq!(tk.symbol_id, 42);
        assert_eq!(tk.bid, 1.1);
        assert_eq!(tk.time_ms(), 1_700_000_000_500);
        let q = merge_tick_into_quote(&Quote::default(), false, tk, "EURUSD", 1.0, tk.time_ms());
        assert!((q.price - 1.15).abs() < 1e-9);
    }

    #[test]
    fn parse_symbols_mh() {
        let mut body = vec![0u8; 4 + SYMBOL_RECORD_LEN];
        body[0..4].copy_from_slice(&1u32.to_le_bytes());
        let rec = Builder::new()
            .str16("XAUUSD", 32, 64)
            .str16("Gold vs US Dollar", 64, 128)
            .u32(2)
            .u32(777)
            .str16("Metals\\XAUUSD", 128, 256)
            .u32(0)
            .str16("", 32, 64)
            .u16(0)
            .into_bytes();
        body[4..4 + rec.len()].copy_from_slice(&rec);
        let list = parse_symbols_list(&body).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].symbol, "XAUUSD");
        assert_eq!(list[0].id, 777);
        assert_eq!(list[0].digits, 2);
    }

    #[test]
    fn aggregate_candles_час() {
        let rows = vec![
            Candle {
                time: 3600,
                open: 1.0,
                high: 2.0,
                low: 0.5,
                close: 1.5,
                volume: 1.0,
            },
            Candle {
                time: 3600 + 900,
                open: 1.5,
                high: 3.0,
                low: 1.0,
                close: 2.5,
                volume: 1.0,
            },
            Candle {
                time: 7200,
                open: 2.5,
                high: 2.6,
                low: 2.4,
                close: 2.55,
                volume: 1.0,
            },
        ];
        let out = aggregate_candles(&rows, 3600);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].high, 3.0);
        assert_eq!(out[0].low, 0.5);
        assert_eq!(out[0].close, 2.5);
        assert_eq!(out[0].volume, 2.0);
    }

    #[test]
    fn server_offset_и_scale() {
        let now = 1_789_623_369_000i64;
        assert_eq!(
            server_offset_from_tick(now + 3 * 3600 * 1000 + 7_000, now),
            3 * 3600
        );
        assert_eq!(server_offset_from_tick(now - 2_000, now), 0);
        assert_eq!(price_scale(5), 100_000.0);
        assert_eq!(price_scale(0), 1.0);
        let now_ms = 1_758_090_000_000i64;
        let tk = Tick {
            symbol_id: 1,
            time: (now_ms + 3 * 3600 * 1000) / 1000 - 1,
            fields: TICK_FIELD_BID | TICK_FIELD_ASK,
            bid: 428762.0,
            ask: 428807.0,
            last: 0.0,
            tick_volume: 0,
            time_ms_delta: 500,
            flags: 0,
        };
        let q = merge_tick_into_quote(
            &Quote::default(),
            false,
            &tk,
            "XAUUSD",
            price_scale(2),
            now_ms,
        );
        assert!((q.bid - 4287.62).abs() < 1e-9);
        assert!((q.ask - 4288.07).abs() < 1e-9);
        let d = q.timestamp - now_ms;
        assert!(d > -2000 && d < 2000);
    }

    #[test]
    fn swap_money_points_и_interest() {
        // mode 1: points → money = raw * point * contract
        let money = swap_money_per_lot(1, -3.0, 0.01, 100.0, 0.0);
        assert!((money - (-3.0)).abs() < 1e-9);
        // mode 2: currency as-is
        assert!((swap_money_per_lot(2, -1.25, 0.01, 100.0, 2000.0) - (-1.25)).abs() < 1e-9);
        // mode 6: annual % → daily
        let interest = swap_money_per_lot(6, 5.0, 0.01, 100.0, 2000.0);
        let expected = 2000.0 * 100.0 * (5.0 / 100.0) / 365.0;
        assert!((interest - expected).abs() < 1e-9);
        assert_eq!(swap_money_per_lot(0, 10.0, 0.01, 100.0, 1.0), 0.0);
    }
}
