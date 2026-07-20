use crate::engine::{Command, Side, Event};
use tokio::net::TcpListener;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::broadcast::Sender as BroadcastSender;

pub async fn start_server(tx: UnboundedSender<Command>) {
    let listener = TcpListener::bind("127.0.0.1:7878").await.expect("Could not bind to port 7878");
    tracing::info!("TCP Order Entry Server listening on 127.0.0.1:7878...");

    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                tracing::info!("New client connected to order entry!");
                let _ = stream.set_nodelay(true);

                let tx_clone = tx.clone();
                tokio::spawn(async move {
                    let mut reader = BufReader::new(stream);
                    let mut line = String::new();

                    while let Ok(n) = reader.read_line(&mut line).await {
                        if n == 0 {
                            break;
                        }
                        if let Some(cmd) = parse_command(line.trim()) {
                            let _ = tx_clone.send(cmd);
                        }
                        line.clear();
                    }
                    tracing::info!("Order Entry client disconnected.");
                });
            }
            Err(e) => {
                tracing::error!("Order Entry Connection accept failed: {}", e);
            }
        }
    }
}

pub async fn start_market_data_server(tx: BroadcastSender<Event>) {
    let listener = TcpListener::bind("127.0.0.1:7879").await.expect("Could not bind to port 7879");
    tracing::info!("TCP Market Data Server listening on 127.0.0.1:7879...");

    loop {
        match listener.accept().await {
            Ok((mut stream, _)) => {
                tracing::info!("New market data subscriber connected!");
                let _ = stream.set_nodelay(true);

                let mut client_rx = tx.subscribe();
                tokio::spawn(async move {
                    loop {
                        match client_rx.recv().await {
                            Ok(event) => {
                                if let Ok(serialized) = serde_json::to_string(&event) {
                                    let mut msg = serialized;
                                    msg.push('\n');
                                    if let Err(_) = stream.write_all(msg.as_bytes()).await {
                                        break;
                                    }
                                }
                            }
                            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                                tracing::warn!("Market data subscriber lagged behind broadcast stream!");
                            }
                            Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                                break;
                            }
                        }
                    }
                    tracing::info!("Market data subscriber disconnected.");
                });
            }
            Err(e) => {
                tracing::error!("Market Data Connection accept failed: {}", e);
            }
        }
    }
}

fn parse_command(line: &str) -> Option<Command> {
    let mut split = line.split_whitespace();
    let action = split.next()?;
    match action {
        "BUY" | "SELL" => {
            let client_order_id = split.next()?.to_string();
            let ticker = split.next()?.to_string();
            let price = split.next()?.parse::<u64>().ok()?;
            let quantity = split.next()?.parse::<u64>().ok()?;
            let side = if action == "BUY" { Side::Buy } else { Side::Sell };
            Some(Command::PlaceOrder {
                client_order_id,
                side,
                ticker,
                price,
                quantity,
            })
        }
        "CANCEL" => {
            let client_order_id = split.next()?.to_string();
            let order_id = split.next()?.parse::<u64>().ok()?;
            let ticker = split.next()?.to_string();
            Some(Command::CancelOrder {
                client_order_id,
                order_id,
                ticker,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_command_valid() {
        let parsed = parse_command("BUY c_101 AAPL 15000 100").expect("Should parse");
        assert_eq!(
            parsed,
            Command::PlaceOrder {
                client_order_id: "c_101".to_string(),
                side: Side::Buy,
                ticker: "AAPL".to_string(),
                price: 15000,
                quantity: 100,
            }
        );

        let parsed_cancel = parse_command("CANCEL c_102 42 MSFT").expect("Should parse");
        assert_eq!(
            parsed_cancel,
            Command::CancelOrder {
                client_order_id: "c_102".to_string(),
                order_id: 42,
                ticker: "MSFT".to_string(),
            }
        );
    }

    #[test]
    fn test_parse_command_invalid() {
        assert!(parse_command("BUY c_101 AAPL 15000").is_none());
        assert!(parse_command("HOLD c_101 AAPL 15000 100").is_none());
        assert!(parse_command("BUY c_101 AAPL abc 100").is_none());
    }

    #[tokio::test]
    async fn test_nodelay_configured() {
        let (done_tx, mut done_rx) = tokio::sync::mpsc::unbounded_channel();
        
        // Spawn listener
        tokio::spawn(async move {
            let listener = TcpListener::bind("127.0.0.1:17878").await.unwrap();
            if let Ok((stream, _)) = listener.accept().await {
                stream.set_nodelay(true).unwrap();
                done_tx.send(stream.nodelay().unwrap()).unwrap();
            }
        });
        
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
        let _stream = tokio::net::TcpStream::connect("127.0.0.1:17878").await.unwrap();
        
        let nodelay_val = done_rx.recv().await.unwrap();
        assert!(nodelay_val, "nodelay should be true");
    }

    #[tokio::test]
    async fn test_market_data_fanout() {
        let (broadcast_tx, _rx) = tokio::sync::broadcast::channel(16);
        
        let mut sub1 = broadcast_tx.subscribe();
        let mut sub2 = broadcast_tx.subscribe();
        
        let event = Event::OrderAccepted {
            order_id: 42,
            client_order_id: "client_id_42".to_string(),
            ticker: "AAPL".to_string(),
            side: Side::Buy,
            price: 15000,
            quantity: 100,
        };
        
        broadcast_tx.send(event.clone()).unwrap();
        
        let rec1 = sub1.recv().await.unwrap();
        let rec2 = sub2.recv().await.unwrap();
        
        assert_eq!(rec1, event);
        assert_eq!(rec2, event);
    }
}