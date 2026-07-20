# htrader-rs: A Simple Hobby Limit Order Book in Rust

A lightweight, concurrent matching engine built as a personal hobby project using the Rust standard library and Tokio. This project is a learning experiment to explore concurrency, basic order matching, and networking in Rust.

## How It Works (Design)

The project uses a simple decoupled setup:

*   **`engine.rs`:** Handles basic asset liquidity and order matching using `BTreeMap`.
*   **`server.rs`:** A simple TCP server that reads client connections and processes line-based commands.
*   **`main.rs`:** Connects the network server to the matching engine using Tokio's asynchronous `mpsc` channels to route incoming orders.
*   **`event_log.rs`:** A helper thread that writes events to a log file (`htrader.log`) for simple replay/recovery.

##  Key Implementation Details

*   **Encapsulation:** Orders are constructed and modified within the engine module to keep the state management simple.
*   **Basic Optimization:** Avoids unnecessary dynamic dispatch where possible (e.g., avoiding `Box<dyn Iterator>`) to keep iterations straightforward.
*   **Basic Error Handling:** Prefers mapping errors safely (`.ok()?` or `Result`) rather than panicking on bad inputs.

## Running the Project

To run unit tests and verify the matching logic:
```bash
cargo test
```

To run the application:
```bash
cargo run
```