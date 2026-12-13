//! Конфиг и пресеты брокеров MT5 Web Terminal.

use crate::constants::{
    ALFAFOREX_ORIGIN, ALFAFOREX_WS_URL, BCSFOREX_ORIGIN, BCSFOREX_WS_URL, DEFAULT_USER_AGENT,
};

/// Предустановленный брокер (хост/origin).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrokerPreset {
    /// AlfaForex (`trade.alfaforex.ru`).
    AlfaForex,
    /// BCS Forex (`mt5.bcs-forex.ru`).
    BcsForex,
}

impl BrokerPreset {
    /// Разбор строки `alfa` / `alfaforex` / `bcs` / `bcsforex`.
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "alfa" | "alfaforex" | "alfafx" => Some(Self::AlfaForex),
            "bcs" | "bcsforex" | "bcsfx" => Some(Self::BcsForex),
            _ => None,
        }
    }

    /// Идентификатор для UI/API.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AlfaForex => "alfaforex",
            Self::BcsForex => "bcsforex",
        }
    }

    /// Endpoint брокера.
    pub fn endpoint(self) -> Endpoint {
        match self {
            Self::AlfaForex => Endpoint {
                ws_url: ALFAFOREX_WS_URL.to_string(),
                origin: ALFAFOREX_ORIGIN.to_string(),
            },
            Self::BcsForex => Endpoint {
                ws_url: BCSFOREX_WS_URL.to_string(),
                origin: BCSFOREX_ORIGIN.to_string(),
            },
        }
    }
}

/// WSS URL + Origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    /// `wss://…/terminal`.
    pub ws_url: String,
    /// Origin для handshake.
    pub origin: String,
}

/// Конфигурация клиента.
#[derive(Debug, Clone)]
pub struct Mt5Config {
    /// Endpoint брокера.
    pub endpoint: Endpoint,
    /// Номер счёта MT5.
    pub login: u64,
    /// Пароль (инвесторский достаточно для market data).
    pub password: String,
    /// User-Agent.
    pub user_agent: String,
    /// Cookie (опционально).
    pub cookie: String,
    /// Версия терминала для cmd 28.
    pub version: u32,
    /// Seed для device cid.
    pub cid_seed: String,
}

impl Mt5Config {
    /// Конфиг из пресета + учётных данных.
    pub fn from_broker(broker: BrokerPreset, login: u64, password: impl Into<String>) -> Self {
        Self {
            endpoint: broker.endpoint(),
            login,
            password: password.into(),
            user_agent: DEFAULT_USER_AGENT.to_string(),
            cookie: String::new(),
            version: 0,
            cid_seed: String::new(),
        }
    }

    /// Произвольный endpoint.
    pub fn custom(endpoint: Endpoint, login: u64, password: impl Into<String>) -> Self {
        Self {
            endpoint,
            login,
            password: password.into(),
            user_agent: DEFAULT_USER_AGENT.to_string(),
            cookie: String::new(),
            version: 0,
            cid_seed: String::new(),
        }
    }

    /// Задать cookie.
    pub fn with_cookie(mut self, cookie: impl Into<String>) -> Self {
        self.cookie = cookie.into();
        self
    }

    /// Задать User-Agent.
    pub fn with_user_agent(mut self, ua: impl Into<String>) -> Self {
        self.user_agent = ua.into();
        self
    }

    /// Задать cid seed.
    pub fn with_cid_seed(mut self, seed: impl Into<String>) -> Self {
        self.cid_seed = seed.into();
        self
    }

    /// Есть логин и пароль.
    pub fn has_credentials(&self) -> bool {
        self.login > 0 && !self.password.trim().is_empty()
    }
}
