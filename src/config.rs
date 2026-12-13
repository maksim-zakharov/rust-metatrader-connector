//! Конфиг клиента MT5 Web Terminal (без знания о брокерах).

use crate::constants::DEFAULT_USER_AGENT;

/// WSS URL + Origin (задаёт вызывающий код / фронт).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    /// `wss://…/terminal`.
    pub ws_url: String,
    /// Origin для handshake.
    pub origin: String,
}

impl Endpoint {
    /// Новый endpoint.
    pub fn new(ws_url: impl Into<String>, origin: impl Into<String>) -> Self {
        Self {
            ws_url: ws_url.into(),
            origin: origin.into(),
        }
    }
}

/// Конфигурация клиента.
#[derive(Debug, Clone)]
pub struct Mt5Config {
    /// Endpoint терминала.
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
    /// Конфиг: endpoint + учётные данные.
    pub fn new(endpoint: Endpoint, login: u64, password: impl Into<String>) -> Self {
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
