# rust-metatrader-connector

Rust-клиент **MetaTrader 5 Web Terminal** (бинарный WebSocket).

Протокол портирован из Go (`alfaforex` / `bcsforex` в [crypto-signals-bot](https://github.com/maksim-zakharov/crypto-signals-bot)).

Библиотека **не знает о брокерах**: `ws_url` и `origin` передаёт вызывающий код (фронт / приложение).

Внутренний крейт: на crates.io не публикуется. Подключение — локальный `path` к соседнему репозиторию.

## Пример

```rust
use rust_metatrader_connector::{Endpoint, Mt5Client, Mt5Config};

#[tokio::main]
async fn main() -> rust_metatrader_connector::Result<()> {
    let endpoint = Endpoint::new(
        "wss://trade.alfaforex.ru/terminal",
        "https://trade.alfaforex.ru",
    );
    let cfg = Mt5Config::new(endpoint, 12345678, "password");
    let client = Mt5Client::new(cfg);
    client.connect().await?;
    let symbols = client.symbols().await?;
    println!("symbols: {}", symbols.len());
    client.close().await;
    Ok(())
}
```

## Тесты

```bash
cargo test
# live:
cargo test --features live --test live_e2e -- --ignored --nocapture
```

## License

MIT
