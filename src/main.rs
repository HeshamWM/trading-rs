mod engine;
mod server;
mod event_log;

use engine::Engine;

#[tokio::main]
async fn main() {
    // Initialize tracing subscriber
    tracing_subscriber::fmt::init();

    let event_log = event_log::EventLog::new("htrader.log").expect("Failed to initialize event log");
    
    // Command entry channel
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    
    // Market data broadcast channel
    let (broadcast_tx, _broadcast_rx) = tokio::sync::broadcast::channel::<engine::Event>(1024);

    let broadcast_tx_clone = broadcast_tx.clone();

    // 1. Spawn the Engine Task
    tokio::spawn(async move {
        let mut engine = Engine::new();
        tracing::info!("🚀 Matching Engine started...");
        
        let mut next_order_id = 1;
        
        // Replay/recovery phase
        tracing::info!("Recovering state from event log...");
        if let Ok(recovered_events) = event_log.read_all() {
            let event_count = recovered_events.len();
            for event in &recovered_events {
                match event {
                    engine::Event::OrderAccepted { order_id, .. } => {
                        if *order_id >= next_order_id {
                            next_order_id = *order_id + 1;
                        }
                    }
                    _ => {}
                }
                engine.apply_event(event.clone());
            }
            tracing::info!("State recovered! Applied {} events. Next order ID will be: {}", event_count, next_order_id);
        }

        while let Some(cmd) = rx.recv().await {
            let is_place = matches!(cmd, engine::Command::PlaceOrder { .. });
            let cmd_order_id = next_order_id;

            let events = engine.process_command(cmd, cmd_order_id);
            for event in events {
                event_log.append(event.clone());
                let _ = broadcast_tx_clone.send(event);
            }

            if is_place {
                next_order_id += 1;
            }
        }
    });

    // 2. Start the Market Data Server in background
    let mkt_tx = broadcast_tx.clone();
    tokio::spawn(async move {
        server::start_market_data_server(mkt_tx).await;
    });

    // 3. Start the Order Entry Server (binds & loops asynchronously)
    server::start_server(tx).await;
}