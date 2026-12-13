# rust-metatrader-connector

Rust-клиент **MetaTrader 5 Web Terminal** (бинарный WebSocket): AlfaForex, BCS Forex и совместимые брокеры.

Протокол портирован из Go-пакетов `alfaforex` / `bcsforex` ([crypto-signals-bot](https://github.com/maksim-zakharov/crypto-signals-bot)).

## Возможности

- Handshake (cmd 0) + login (cmd 28) + каталог символов (cmd 6)
- История свечей (cmd 11), snapshot/подписка на тики (cmd 7 / 8)
- Пресеты брокеров: `AlfaForex`, `BcsForex`

## Пример

```rust
use rust_metatrader_connector::{BrokerPreset, Mt5Client, Mt5Config};

#[tokio::main]
async fn main() -> rust_metatrader_connector::Result<()> {
    let cfg = Mt5Config::from_broker(BrokerPreset::AlfaForex, 12345678, "password");
    let client = Mt5Client::new(cfg);
    client.connect().await?;
    let symbols = client.symbols().await?;
    println!("symbols: {}", symbols.len());
    let candles = client.get_candles("XAUUSD", 0, 0, "15m").await?;
    println!("candles: {}", candles.len());
    client.close().await;
    Ok(())
}
```

## Тесты

```bash
cargo test
# live (нужен .env):
cargo test --features live --test live_e2e -- --ignored --nocapture
```

Скопируйте `.env.example` → `.env` и задайте `MT5_LOGIN` / `MT5_PASSWORD` (и при необходимости `MT5_BROKER=alfa|bcs`).

## License

MIT
