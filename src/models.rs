//! Модели данных MT5 Web Terminal.

use serde::{Deserialize, Serialize};

/// Свеча (unix seconds).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candle {
    /// Unix seconds.
    pub time: i64,
    /// Open.
    pub open: f64,
    /// High.
    pub high: f64,
    /// Low.
    pub low: f64,
    /// Close.
    pub close: f64,
    /// Volume (real либо tick).
    pub volume: f64,
}

/// Инструмент из каталога cmd 6.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SymbolInfo {
    /// Каноническое имя (XAUUSD).
    pub symbol: String,
    /// Имя в терминале (XAUUSDrfd / #WTI).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mt5_symbol: String,
    /// Описание.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Точность цены.
    pub digits: i32,
    /// Внутренний id для cmd 7.
    pub id: u32,
    /// Путь MarketWatch.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub path: String,
    /// trade_calc_mode.
    #[serde(default)]
    pub calc_mode: i32,
    /// Базовый символ.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub basis: String,
    /// Сектор.
    #[serde(default)]
    pub sector: i32,
}

/// Тикер для REST tickers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TickerInfo {
    /// Symbol.
    pub symbol: String,
    /// Contract (= symbol).
    pub contract: String,
    /// Last.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub last: f64,
    /// Bid.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub bid: f64,
    /// Ask.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub ask: f64,
    /// Digits.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub digits: i32,
    /// Description.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}

/// Свопы символа (cmd 18 → trade config).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SymbolSwap {
    /// Канонический символ.
    pub symbol: String,
    /// Сырой swap long из MT5.
    pub swap_long_raw: f64,
    /// Сырой swap short из MT5.
    pub swap_short_raw: f64,
    /// Режим расчёта (0=off, 1=points, 2..5=currency, 6..7=interest%).
    pub swap_mode: u32,
    /// Деньги за 1 лот / сутки (валюта прибыли) — long.
    pub swap_long_per_lot: f64,
    /// Деньги за 1 лот / сутки (валюта прибыли) — short.
    pub swap_short_per_lot: f64,
    /// Валюта прибыли символа.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub currency: String,
    /// Point.
    pub point: f64,
    /// Contract size.
    pub contract_size: f64,
    /// Digits.
    pub digits: i32,
}

/// Снимок счёта (CMD_ACCOUNT = 3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// Номер счёта (из конфига логина).
    pub login: u64,
    /// Balance.
    pub balance: f64,
    /// Equity (если 0 в кадре — = balance).
    pub equity: f64,
    /// Валюта депозита.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub currency: String,
    /// Имя trade-server из кадра (или fallback).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub server: String,
    /// Плечо 1:N.
    pub leverage: u16,
    /// Смещение серверного времени относительно UTC (сек).
    pub timezone_shift_seconds: i64,
    /// Флаг DST из кадра.
    pub daylight_mode: u8,
}

/// Live-котировка.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    /// Symbol.
    pub symbol: String,
    /// Bid.
    pub bid: f64,
    /// Ask.
    pub ask: f64,
    /// Last сделки.
    pub last_price: f64,
    /// Last либо mid.
    pub price: f64,
    /// Unix ms.
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub timestamp: i64,
}

/// Live-свеча из агрегации тиков.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveCandle {
    /// Symbol.
    pub symbol: String,
    /// TF ключ (`15m`).
    pub tf: String,
    /// Unix seconds начала бара.
    pub time: i64,
    /// Open.
    pub open: f64,
    /// High.
    pub high: f64,
    /// Low.
    pub low: f64,
    /// Close.
    pub close: f64,
    /// Число тиков.
    pub volume: f64,
}

fn is_zero_f64(v: &f64) -> bool {
    *v == 0.0
}
fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}
fn is_zero_i64(v: &i64) -> bool {
    *v == 0
}

/// Агрегация баров в более крупный период.
pub fn aggregate_candles(rows: &[Candle], period_sec: i64) -> Vec<Candle> {
    if period_sec <= 0 || rows.is_empty() {
        return rows.to_vec();
    }
    let mut sorted = rows.to_vec();
    sorted.sort_by_key(|c| c.time);
    let mut out = Vec::with_capacity(sorted.len() / 2 + 1);
    let mut cur: Option<Candle> = None;
    for row in sorted {
        let bucket = row.time - row.time.rem_euclid(period_sec);
        match cur.as_mut() {
            None => {
                let mut c = row;
                c.time = bucket;
                cur = Some(c);
            }
            Some(c) if c.time != bucket => {
                out.push(c.clone());
                let mut n = row;
                n.time = bucket;
                *c = n;
            }
            Some(c) => {
                if row.high > c.high {
                    c.high = row.high;
                }
                if row.low < c.low {
                    c.low = row.low;
                }
                c.close = row.close;
                c.volume += row.volume;
            }
        }
    }
    if let Some(c) = cur {
        out.push(c);
    }
    out
}
