//! Константы протокола MT5 Web Terminal.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Duration;

/// User-Agent как у браузера (по умолчанию).
pub const DEFAULT_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/152.0.0.0 Safari/537.36";

/// Debounce flush подписок cmd 7.
pub const WS_FLUSH_DEBOUNCE: Duration = Duration::from_millis(300);
/// Стартовый backoff reconnect.
pub const WS_RECONNECT_DELAY: Duration = Duration::from_secs(3);
/// Потолок backoff.
pub const WS_RECONNECT_MAX_DELAY: Duration = Duration::from_secs(120);
/// Интервал ping cmd 51.
pub const WS_PING_INTERVAL: Duration = Duration::from_secs(20);
/// Таймаут ответа на команду.
pub const WS_COMMAND_TIMEOUT: Duration = Duration::from_secs(20);
/// Лимит кадра (информативно).
pub const WS_READ_LIMIT: usize = 32 << 20;

/// Заголовок исходящего кадра: len u32 + count u32.
pub const FRAME_HEADER_LEN: usize = 8;
/// Заголовок inner: rnd, rnd, cmd u16.
pub const INNER_HEADER_LEN: usize = 4;
/// Длина сессионного токена.
pub const TOKEN_LEN: usize = 64;
/// Размер записи бара cmd 11.
pub const BAR_RECORD_LEN: usize = 48;
/// Размер записи тика cmd 8.
pub const TICK_RECORD_LEN: usize = 50;
/// Размер записи символа cmd 6 (Mh).
pub const SYMBOL_RECORD_LEN: usize = 526;
/// Device fingerprint.
pub const CID_LEN: usize = 16;
/// Хеш пароля в login.
pub const PASSWORD_HASH_LEN: usize = 160;

/// Обфусцированный статический AES-ключ из бандла терминала.
pub const OBFUSCATED_STATIC_KEY: &str =
    "13ef13b2b76dd8:5795gdcfb2fdc1ge85bf768f54773d22fff996e3ge75g5:75";

/// Команды MT5 Web Terminal (resCommand).
pub const CMD_HANDSHAKE: u16 = 0;
/// Logout.
pub const CMD_LOGOUT: u16 = 2;
/// Account.
pub const CMD_ACCOUNT: u16 = 3;
/// Список символов.
pub const CMD_SYMBOLS_LIST: u16 = 6;
/// Подписка на тики.
pub const CMD_SUBSCRIBE: u16 = 7;
/// Push тиков.
pub const CMD_TICK_EVENT: u16 = 8;
/// История баров.
pub const CMD_RATES: u16 = 11;
/// Полная спецификация символа (свопы / контракт).
pub const CMD_FULL_SYMBOLS: u16 = 18;
/// Login.
pub const CMD_LOGIN: u16 = 28;
/// Keep-alive.
pub const CMD_PING: u16 = 51;

/// Размер записи full symbol (cmd 18), pymt5 FULL_SYMBOL_SCHEMA.
pub const FULL_SYMBOL_RECORD_LEN: usize = 3068;
/// Offset trade-blob внутри full symbol.
pub const FULL_SYMBOL_TRADE_OFFSET: usize = 1536;
/// Offset digits u32.
pub const FULL_SYMBOL_DIGITS_OFFSET: usize = 1392;
/// Offset point f64.
pub const FULL_SYMBOL_POINT_OFFSET: usize = 1396;
/// Offset contract_size f64.
pub const FULL_SYMBOL_CONTRACT_OFFSET: usize = 1456;
/// Offset currency_profit UTF-16LE (32 chars).
pub const FULL_SYMBOL_CURRENCY_PROFIT_OFFSET: usize = 1308;
/// Offset swap_mode внутри trade-blob.
pub const TRADE_SWAP_MODE_OFFSET: usize = 540;
/// Offset swap_long f64 внутри trade-blob.
pub const TRADE_SWAP_LONG_OFFSET: usize = 544;
/// Offset swap_short f64 внутри trade-blob.
pub const TRADE_SWAP_SHORT_OFFSET: usize = 552;

/// Флаг bid в тике.
pub const TICK_FIELD_BID: u32 = 1;
/// Флаг ask.
pub const TICK_FIELD_ASK: u32 = 2;
/// Флаг last.
pub const TICK_FIELD_LAST: u32 = 4;

/// Дефолтное смещение серверного времени MT5 (UTC+3).
pub const DEFAULT_SERVER_OFFSET_SEC: i64 = 3 * 3600;

/// Каноническое имя MT5 → без `#` и суффикса `rfd`.
pub fn canonical_symbol(mt5_symbol: &str) -> String {
    let mut s = mt5_symbol.trim().to_string();
    if let Some(rest) = s.strip_prefix('#') {
        s = rest.to_string();
    }
    if s.len() > 3 && s[s.len() - 3..].eq_ignore_ascii_case("rfd") {
        s.truncate(s.len() - 3);
    }
    s.to_ascii_uppercase()
}

/// Алиасы CEX/TradeFi → канонический символ.
fn cex_aliases() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        HashMap::from([
            ("GOLD", "XAUUSD"),
            ("XAU", "XAUUSD"),
            ("PAXG", "XAUUSD"),
            ("XAUT", "XAUUSD"),
            ("xyz:GOLD", "XAUUSD"),
            ("NCCOGOLD2USD", "XAUUSD"),
            ("XAUUSD", "XAUUSD"),
            ("SILVER", "XAGUSD"),
            ("XAG", "XAGUSD"),
            ("xyz:SILVER", "XAGUSD"),
            ("NCCOXAG2USD", "XAGUSD"),
            ("XAGUSD", "XAGUSD"),
            ("XPT", "XPTUSD"),
            ("PLATINUM", "XPTUSD"),
            ("XPTUSD", "XPTUSD"),
            ("XPD", "XPDUSD"),
            ("PALLADIUM", "XPDUSD"),
            ("XPDUSD", "XPDUSD"),
            ("EUR", "EURUSD"),
            ("EURUSD", "EURUSD"),
            ("USDRUB", "USDRUB"),
            ("EURRUB", "EURRUB"),
            ("CNYRUB", "CNYRUB"),
            ("CNHRUB", "CNYRUB"),
            ("USDCNH", "USDCNY"),
            ("USDCNY", "USDCNY"),
            ("EURCNH", "EURCNY"),
            ("EURCNY", "EURCNY"),
            ("BRENT", "LCO"),
            ("BRN", "LCO"),
            ("XBRUSD", "LCO"),
            ("UKOUSD", "LCO"),
            ("LCO", "LCO"),
            ("WTI", "WTI"),
            ("OIL", "WTI"),
            ("XTI", "WTI"),
            ("XTIUSD", "WTI"),
            ("USOIL", "WTI"),
            ("CL", "WTI"),
            ("CL-OIL", "WTI"),
            ("NATGAS", "NGAS"),
            ("NG", "NGAS"),
            ("NGAS", "NGAS"),
            ("XNG", "NGAS"),
            ("NG-C", "NGAS"),
            ("SPX500", "SPX"),
            ("SPY", "SPX"),
            ("SP500", "SPX"),
            ("US500", "SPX"),
            ("SPX", "SPX"),
            ("NAS100", "NDX"),
            ("US100", "NDX"),
            ("NDX", "NDX"),
            ("US30", "DJI"),
            ("DJI", "DJI"),
            ("DE40", "DAX"),
            ("GER40", "DAX"),
            ("DAX", "DAX"),
            ("UK100", "FTSE"),
            ("FTSE", "FTSE"),
            ("FR40", "CAC"),
            ("CAC", "CAC"),
            ("JP225", "N225"),
            ("N225", "N225"),
        ])
    })
}

/// Нормализация тикера к каноническому символу.
pub fn resolve_api_symbol(ticker: &str) -> String {
    let t = ticker.trim();
    if t.is_empty() {
        return String::new();
    }
    let map = cex_aliases();
    if let Some(alias) = map.get(t) {
        return (*alias).to_string();
    }
    let upper = t.to_ascii_uppercase();
    if let Some(alias) = map.get(upper.as_str()) {
        return (*alias).to_string();
    }
    canonical_symbol(t)
}

/// tf фронта → минуты.
pub fn period_minutes_from_tf(tf: &str) -> Option<i32> {
    let normalized = tf.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "d" | "1d" | "86400" => return Some(1440),
        "w" | "1w" => return Some(10080),
        "m" | "1mo" | "1month" | "mn" | "mn1" => return Some(43200),
        _ => {}
    }
    if let Some(num) = normalized.strip_suffix("min") {
        return num.parse().ok().filter(|n| *n > 0);
    }
    if let Some(num) = normalized.strip_suffix('m') {
        return num.parse().ok().filter(|n| *n > 0);
    }
    if let Some(num) = normalized.strip_suffix('h') {
        return num.parse::<i32>().ok().filter(|n| *n > 0).map(|n| n * 60);
    }
    let sec: i32 = normalized.parse().ok()?;
    if sec <= 0 {
        return None;
    }
    if sec < 60 {
        return Some(sec);
    }
    if sec % 60 == 0 {
        return Some(sec / 60);
    }
    None
}

/// Минуты → ключ `15m` / `1h` / `1d`.
pub fn tf_key_from_minutes(minutes: i32) -> String {
    if minutes >= 43200 {
        "1M".into()
    } else if minutes >= 10080 {
        "1w".into()
    } else if minutes >= 1440 && minutes % 1440 == 0 {
        format!("{}d", minutes / 1440)
    } else if minutes >= 60 && minutes % 60 == 0 {
        format!("{}h", minutes / 60)
    } else {
        format!("{minutes}m")
    }
}

/// Период MT5 ENUM из минут.
pub fn period_enum_from_minutes(minutes: i32) -> Option<u16> {
    Some(match minutes {
        1 => 1,
        5 => 5,
        15 => 15,
        30 => 30,
        60 => 16385,
        240 => 16388,
        1440 => 16408,
        10080 => 32769,
        43200 => 49153,
        _ => return None,
    })
}

/// Ближайший меньший поддерживаемый период.
pub fn nearest_supported_period(minutes: i32) -> i32 {
    const SUPPORTED: [i32; 9] = [43200, 10080, 1440, 240, 60, 30, 15, 5, 1];
    for p in SUPPORTED {
        if minutes >= p && minutes % p == 0 {
            return p;
        }
    }
    1
}
