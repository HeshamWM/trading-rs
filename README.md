# Trading-rs: An Ultra-Fast Limit Order Book in Rust

A lightweight, concurrent, low-latency electronic trading matching engine built completely from scratch using the Rust standard library. No bloated frameworks, no third-party dependencies—just raw systems programming.

## 🚀 Architecture

The project is built using a decoupled, event-driven architecture designed to minimize thread blocking and latency:

*   **`engine.rs` (The Brain):** Manages asset liquidity using `BTreeMap` structures. Buy orders are read forward (`.next()`) and Sell orders are read backward (`.next_back()`) to achieve maximum cache locality and continuous execution.
*   **`server.rs` (The Network Gateway):** A multi-threaded TCP server that wraps incoming client lines in a `BufReader`, parses commands on individual connection threads, and passes structured data.
*   **`main.rs` (The Core Pipeline):** Employs an Asynchronous Message Passing design using Rust’s native `mpsc` (Multi-Producer, Single-Consumer) channels to safely ship orders from the network thread directly into the isolated engine thread.

## ⚡ Key Engineering Decisions

*   **Strict Encapsulation:** Order internals are completely hidden from the network layer. Struct instantiation is restricted exclusively to defensive constructors (`Order::new()`) inside the engine domain.
*   **Zero-Allocation Inlining:** Avoided the common pitfall of dynamic dispatch (`Box<dyn Iterator>`). Logic paths are explicitly mirrored inside native arms to allow the compiler to inline optimizations aggressively.
*   **Panic-Safe Parsing:** Replaced high-risk runtime operations (`.unwrap()`) with short-circuiting operator chains (`.ok()?`), ensuring malformed network packets drop gracefully without taking down the matching engine thread.

## 🛠️ Testing & Verification

The core matching loop is fully unit-tested to guarantee algorithmic accuracy under complex execution scenarios:

*   **Partial Fill Processing:** Validated execution metrics where incoming aggressive orders partially consume resting orders, calculating exact quantity differences and maintaining structural position integrity.

To execute the test suite:
```bash
cargo test