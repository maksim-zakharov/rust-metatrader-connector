//! Ошибки клиента MT5 Web Terminal.

use thiserror::Error;

/// Результат операций крейта.
pub type Result<T> = std::result::Result<T, Error>;

/// Ошибка клиента.
#[derive(Debug, Error)]
pub enum Error {
    /// Не заданы логин/пароль.
    #[error("mt5: не заданы login/password")]
    MissingCredentials,
    /// Логин отклонён сервером.
    #[error("mt5: логин отклонён сервером (resCode={0})")]
    AuthRejected(u8),
    /// Соединение не готово.
    #[error("mt5: соединение не готово")]
    NotReady,
    /// Нет активного WS-соединения.
    #[error("mt5: нет соединения")]
    NotConnected,
    /// Таймаут ожидания ответа на команду.
    #[error("mt5: таймаут команды {0}")]
    CommandTimeout(u16),
    /// Соединение закрыто во время ожидания ответа.
    #[error("mt5: соединение закрыто во время команды")]
    ConnectionClosed,
    /// Символ отсутствует в каталоге.
    #[error("mt5: символ {0:?} отсутствует в каталоге")]
    SymbolNotFound(String),
    /// Неподдерживаемый период свечей (минуты).
    #[error("mt5: неподдерживаемый период {0} мин")]
    UnsupportedPeriod(i32),
    /// Ошибка протокола / парсинга.
    #[error("mt5: {0}")]
    Protocol(String),
    /// Криптография.
    #[error("mt5 crypto: {0}")]
    Crypto(String),
    /// WebSocket.
    #[error("mt5 ws: {0}")]
    WebSocket(String),
    /// URL.
    #[error("mt5 url: {0}")]
    Url(#[from] url::ParseError),
    /// Внутренняя ошибка канала.
    #[error("mt5: канал команд")]
    Channel,
}

impl Error {
    /// Короткое сообщение протокола.
    pub(crate) fn protocol(msg: impl Into<String>) -> Self {
        Self::Protocol(msg.into())
    }

    /// Короткое сообщение crypto.
    pub(crate) fn crypto(msg: impl Into<String>) -> Self {
        Self::Crypto(msg.into())
    }
}
