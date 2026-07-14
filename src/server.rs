use crate::engine::{Order, Side};
use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::sync::mpsc::Sender;

pub fn start_server(tx: Sender<Order>) {
    // 1. Bind the listener to port 7878
    let listener = TcpListener::bind("127.0.0.1:7878").expect("Could not bind to port");
    println!("TCP Server listening on 127.0.0.1:7878...");

    // 2. Accept incoming client connections
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                println!("New client connected!");
                
                // We clone the sender so each connection thread gets its own channel handle
                let tx_clone = tx.clone();

                // Spawn a thread for each client so one slow client doesn't block others
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(stream);
                    let mut line = String::new();

                    // 3. Keep reading lines from this client until they disconnect
                    // .read_line() returns Ok(0) when the client closes the connection
                    while reader.read_line(&mut line).unwrap_or(0) > 0 {
                        if let Some(order) = parse_order(line.trim()) {
                            let _ = tx_clone.send(order);
                        }
                        line.clear();
                    }
                    println!("Client disconnected.");
                });
            }
            Err(e) => {
                eprintln!("Connection failed: {}", e);
            }
        }
    }
}

fn parse_order(line: &str) -> Option<Order> {
    let mut split = line.split_whitespace();

    // 1. Pull all 4 items out safely. If any are missing, return None.
    if let (Some(side_str), Some(ticker_str), Some(price_str), Some(qty_str)) = 
        (split.next(), split.next(), split.next(), split.next()) 
    {
        let side = match side_str {
            "BUY" => Side::Buy,
            "SELL" => Side::Sell,
            _ => return None, // Invalid side string!
        };

        // 3. Parse the integers safely. 
        let price = price_str.parse::<u64>().ok()?;
        let quantity = qty_str.parse::<u64>().ok()?;

        // 4. Finally, build and return the order
        // Replace the old blocky struct instantiation with this clean function call:
        Some(Order::new(
            1, 
            side, 
            ticker_str.to_string(), 
            price, 
            quantity
        )) 
    } else {
        None // Not enough words in the string
    }
}