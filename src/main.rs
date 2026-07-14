mod engine;
mod server;

use engine::Engine;
use std::sync::mpsc;
use std::thread;

fn main() {
    let (tx, rx) = mpsc::channel();

    // 1. Spawn the Engine Thread
    thread::spawn(move || {
        let mut engine = Engine::new();
        println!("🚀 Matching Engine started...");
        
        while let Ok(order) = rx.recv() {
            engine.process_order(order);
        }
    });

    // 2. Start the Server on the main thread
    server::start_server(tx);
}