# rust-metatrader-connector — контекст для LLM

Rust-клиент MetaTrader 5 Web Terminal (бинарный WSS): handshake/login, каталог, тики, история баров.
Брокер-агностичный: `Endpoint { ws_url, origin }` задаёт вызывающий код (пресеты — на фронте).

Источник протокола: `crypto-signals-bot/golang/internal/alfaforex` (зеркало `bcsforex`).

## Preflight

```bash
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

Live e2e (нужен `.env` с `MT5_LOGIN` / `MT5_PASSWORD`):

```bash
cargo test --features live --test live_e2e -- --ignored --nocapture
```

## Публикация

Крейт внутренний: `publish = false`. На crates.io не публиковать.
Потребители подключают его локальным `path` к соседнему репозиторию.
