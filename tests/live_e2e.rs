//! Live e2e: connect → get symbols / symbol / candles / tickers.
//!
//! ```bash
//! cargo test --features live --test live_e2e -- --ignored --nocapture
//! ```
//!
//! Нужны `MT5_WS_URL`, `MT5_ORIGIN`, `MT5_LOGIN`, `MT5_PASSWORD`.

#![cfg(feature = "live")]

use std::env;
use std::time::{SystemTime, UNIX_EPOCH};

use rust_metatrader_connector::{Endpoint, Mt5Client, Mt5Config};

fn load_config() -> Option<Mt5Config> {
    let _ = dotenvy::dotenv();
    let login: u64 = env::var("MT5_LOGIN").ok()?.parse().ok()?;
    let password = env::var("MT5_PASSWORD").ok()?;
    let ws_url = env::var("MT5_WS_URL").ok()?;
    let origin = env::var("MT5_ORIGIN").ok()?;
    if password.trim().is_empty()
        || login == 0
        || ws_url.trim().is_empty()
        || origin.trim().is_empty()
    {
        return None;
    }

    let mut cfg = Mt5Config::new(Endpoint::new(ws_url, origin), login, password);
    if let Ok(cookie) = env::var("MT5_COOKIE") {
        cfg = cfg.with_cookie(cookie);
    }
    if let Ok(seed) = env::var("MT5_CID_SEED") {
        cfg = cfg.with_cid_seed(seed);
    }
    Some(cfg)
}

fn now_sec() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[tokio::test]
#[ignore = "нужен .env с MT5_WS_URL/MT5_ORIGIN/MT5_LOGIN/MT5_PASSWORD"]
async fn live_get_symbols_symbol_candles_tickers() {
    let Some(cfg) = load_config() else {
        panic!("задайте MT5_WS_URL, MT5_ORIGIN, MT5_LOGIN и MT5_PASSWORD в .env");
    };
    let _ = tracing_subscriber::fmt()
        .with_env_filter("rust_metatrader_connector=info")
        .try_init();

    let client = Mt5Client::new(cfg);
    client.connect().await.expect("connect/handshake/login");

    let symbols = client.symbols().await.expect("get symbols");
    assert!(
        !symbols.is_empty(),
        "каталог символов пуст — проверьте хост/логин"
    );
    println!("symbols: {}", symbols.len());

    let sample = symbols
        .iter()
        .find(|s| s.symbol == "XAUUSD" || s.symbol == "EURUSD")
        .or_else(|| symbols.first())
        .expect("хотя бы один символ");
    let info = client.lookup_symbol(&sample.symbol).expect("lookup_symbol");
    assert_eq!(info.id, sample.id);
    println!(
        "symbol {} id={} digits={}",
        info.symbol, info.id, info.digits
    );

    let to = now_sec();
    let from = to - 6 * 3600;
    let candles = client
        .get_candles(&sample.symbol, from, to, "15m")
        .await
        .expect("get candles");
    println!("candles {}: {}", sample.symbol, candles.len());
    assert!(!candles.is_empty(), "ожидали хотя бы одну свечу за 6 часов");

    let tickers = client.tickers().await.expect("tickers");
    assert_eq!(tickers.len(), symbols.len());
    println!("tickers: {}", tickers.len());

    let mut rx = client
        .subscribe_quotes(&sample.symbol)
        .await
        .expect("subscribe");
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    let snap = client.snapshot_quotes();
    println!("snapshot quotes: {}", snap.len());
    let _ = rx.try_recv();

    client.unsubscribe_quotes(&sample.symbol).await;
    client.close().await;
}
