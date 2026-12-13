//! Rust-клиент **MetaTrader 5 Web Terminal** (бинарный WSS).
//!
//! Брокер-агностичный слой: handshake → login → каталог → тики/история.
//! Пресеты: [`BrokerPreset::AlfaForex`], [`BrokerPreset::BcsForex`].
//!
//! Учётные данные передаются в [`Mt5Config`] — библиотека не читает их из `.env`
//! (кроме live-тестов с feature `live`).

#![deny(missing_docs)]

pub mod client;
pub mod config;
pub mod constants;
pub mod crypto;
pub mod error;
pub mod models;
pub mod protocol;

pub use client::{candle_tf_key, Mt5Client};
pub use config::{BrokerPreset, Endpoint, Mt5Config};
pub use constants::{
    canonical_symbol, nearest_supported_period, period_enum_from_minutes, period_minutes_from_tf,
    resolve_api_symbol, tf_key_from_minutes, ALFAFOREX_ORIGIN, ALFAFOREX_WS_URL, BCSFOREX_ORIGIN,
    BCSFOREX_WS_URL,
};
pub use error::{Error, Result};
pub use models::{aggregate_candles, Candle, LiveCandle, Quote, SymbolInfo, TickerInfo};
