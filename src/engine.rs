use std::collections::BTreeMap;
use std::collections::VecDeque;
use std::collections::HashMap;
use std::collections::HashSet;
use serde::{Serialize, Deserialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side{
    Buy,
    Sell,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    PlaceOrder {
        client_order_id: String,
        side: Side,
        ticker: String,
        price: u64,
        quantity: u64,
    },
    CancelOrder {
        client_order_id: String,
        order_id: u64,
        ticker: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    OrderAccepted {
        order_id: u64,
        client_order_id: String,
        ticker: String,
        side: Side,
        price: u64,
        quantity: u64,
    },
    OrderMatched {
        maker_id: u64,
        taker_id: u64,
        ticker: String,
        price: u64,
        quantity: u64,
    },
    OrderCanceled {
        order_id: u64,
        client_order_id: String,
        ticker: String,
    },
    OrderRejected {
        client_order_id: String,
        ticker: String,
        reason: String,
    },
    CancelRejected {
        order_id: u64,
        client_order_id: String,
        reason: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderState {
    New,
    Resting,
    Partial,
    Filled,
    Canceled,
}
pub struct Order {
    id: u64,
    pub side: Side, 
    ticker: String,
    price: u64,
    quantity: u64,
    state: OrderState,
}

impl Order {
    // This public function can access private fields because it's inside engine.rs
    pub fn new(id: u64, side: Side, ticker: String, price: u64, quantity: u64) -> Self {
        Order { id, side, ticker, price, quantity, state: OrderState::New }
    }

    pub fn fill(&mut self, fill_qty: u64) -> Result<(), &'static str> {
        if fill_qty == 0 {
            return Err("Fill quantity must be greater than zero");
        }
        match self.state {
            OrderState::New | OrderState::Resting | OrderState::Partial => {
                if fill_qty > self.quantity {
                    return Err("Fill quantity exceeds remaining quantity");
                }
                self.quantity -= fill_qty;
                if self.quantity == 0 {
                    self.state = OrderState::Filled;
                } else {
                    self.state = OrderState::Partial;
                }
                Ok(())
            }
            OrderState::Filled => Err("Cannot fill a completely filled order"),
            OrderState::Canceled => Err("Cannot fill a canceled order"),
        }
    }

    pub fn rest(&mut self) -> Result<(), &'static str> {
        match self.state {
            OrderState::New => {
                self.state = OrderState::Resting;
                Ok(())
            }
            _ => Err("Only new orders can transition to resting"),
        }
    }

    pub fn cancel(&mut self) -> Result<(), &'static str> {
        match self.state {
            OrderState::New | OrderState::Resting | OrderState::Partial => {
                self.state = OrderState::Canceled;
                Ok(())
            }
            OrderState::Filled => Err("Cannot cancel a completely filled order"),
            OrderState::Canceled => Err("Order is already canceled"),
        }
    }

    // Public getter methods:
    pub fn id(&self) -> u64 { self.id }
    pub fn price(&self) -> u64 { self.price }
    pub fn quantity(&self) -> u64 { self.quantity }
    #[allow(dead_code)]
    pub fn state(&self) -> OrderState { self.state }
    pub fn ticker(&self) -> &str { &self.ticker }
}

struct OrderBook {
    bids: BTreeMap<u64, VecDeque<Order>>,
    asks: BTreeMap<u64, VecDeque<Order>>,
}

#[derive(Debug, Clone)]
pub struct RiskConfig {
    pub max_order_quantity: u64,
    pub min_price: u64,
    pub max_price: u64,
    pub whitelist_tickers: Vec<String>,
}

impl Default for RiskConfig {
    fn default() -> Self {
        RiskConfig {
            max_order_quantity: 1_000_000,
            min_price: 1,
            max_price: 1_000_000_000,
            whitelist_tickers: vec![
                "AAPL".to_string(),
                "GOOG".to_string(),
                "MSFT".to_string(),
                "TSLA".to_string(),
            ],
        }
    }
}

impl RiskConfig {
    pub fn validate(&self, order: &Order) -> Result<(), &'static str> {
        if order.quantity() == 0 {
            return Err("Order quantity must be greater than zero");
        }
        if order.quantity() > self.max_order_quantity {
            return Err("Order quantity exceeds maximum allowed limit");
        }
        if order.price() < self.min_price || order.price() > self.max_price {
            return Err("Order price is outside acceptable bounds");
        }
        if !self.whitelist_tickers.contains(&order.ticker().to_string()) {
            return Err("Ticker is not in the whitelist");
        }
        Ok(())
    }
}

pub struct Engine {
    books: HashMap<String, OrderBook>,
    pub risk_config: RiskConfig,
    id_to_order_info: HashMap<u64, (String, Side, u64)>,
    pub idempotency_cache: HashSet<String>,
}

impl OrderBook {
    fn new() -> Self {
        OrderBook {
            bids: BTreeMap::new(),
            asks: BTreeMap::new(),
        }
    }

    fn add_order(&mut self, order: Order) {
        match order.side {
            Side::Buy => {
                let queue = self.bids.entry(order.price).or_insert(VecDeque::new());
                queue.push_back(order);
            }
            Side::Sell => {
                let queue = self.asks.entry(order.price).or_insert(VecDeque::new());
                queue.push_back(order);
            }
        }
    }
}

impl Engine {
    pub fn new() -> Self {
        Engine {
            books: HashMap::new(),
            risk_config: RiskConfig::default(),
            id_to_order_info: HashMap::new(),
            idempotency_cache: HashSet::new(),
        }
    }

    #[allow(dead_code)]
    pub fn process_order(&mut self, order: Order) -> Result<(), &'static str> {
        let side = order.side;
        let ticker = order.ticker().to_string();
        let price = order.price();
        let quantity = order.quantity();
        let id = order.id();
        
        let cmd = Command::PlaceOrder {
            client_order_id: format!("legacy_{}", id),
            side,
            ticker,
            price,
            quantity,
        };
        let _events = self.process_command(cmd, id);
        Ok(())
    }

    pub fn process_command(&mut self, cmd: Command, next_id: u64) -> Vec<Event> {
        let mut events = Vec::new();
        match cmd {
            Command::PlaceOrder { client_order_id, side, ticker, price, quantity } => {
                // Idempotency check
                if self.idempotency_cache.contains(&client_order_id) {
                    events.push(Event::OrderRejected {
                        client_order_id: client_order_id.clone(),
                        ticker,
                        reason: "Duplicate client_order_id (idempotency violation)".to_string(),
                    });
                    return events;
                }
                self.idempotency_cache.insert(client_order_id.clone());

                let temp_order = Order::new(next_id, side, ticker.clone(), price, quantity);
                if let Err(e) = self.risk_config.validate(&temp_order) {
                    events.push(Event::OrderRejected {
                        client_order_id,
                        ticker,
                        reason: e.to_string(),
                    });
                    return events;
                }
                
                let accept_event = Event::OrderAccepted {
                    order_id: next_id,
                    client_order_id: client_order_id.clone(),
                    ticker: ticker.clone(),
                    side,
                    price,
                    quantity,
                };
                events.push(accept_event.clone());
                self.apply_event(accept_event);
                
                // Perform matching using split-borrowing to satisfy borrow checker
                let books = &mut self.books;
                let id_to_order_info = &mut self.id_to_order_info;
                
                if let Some(book) = books.get_mut(&ticker) {
                    match side {
                        Side::Buy => {
                            while let Some((&lowest_ask_price, ask_queue)) = book.asks.iter_mut().next() {
                                if lowest_ask_price > price {
                                    break;
                                }
                                
                                if let Some(seller_order) = ask_queue.front_mut() {
                                    let maker_id = seller_order.id();
                                    
                                    if let Some(taker_queue) = book.bids.get_mut(&price) {
                                        if let Some(taker_pos) = taker_queue.iter().position(|o| o.id() == next_id) {
                                            let taker_order = &mut taker_queue[taker_pos];
                                            if taker_order.quantity() == 0 {
                                                break;
                                            }
                                            
                                            let match_qty = std::cmp::min(taker_order.quantity(), seller_order.quantity());
                                            let _ = taker_order.fill(match_qty);
                                            let _ = seller_order.fill(match_qty);
                                            
                                            events.push(Event::OrderMatched {
                                                maker_id,
                                                taker_id: next_id,
                                                ticker: ticker.clone(),
                                                price: lowest_ask_price,
                                                quantity: match_qty,
                                            });
                                            
                                            if taker_order.quantity() == 0 {
                                                taker_queue.remove(taker_pos);
                                                id_to_order_info.remove(&next_id);
                                                if taker_queue.is_empty() {
                                                    book.bids.remove(&price);
                                                }
                                            }
                                        }
                                    }
                                    
                                    if seller_order.quantity() == 0 {
                                        ask_queue.pop_front();
                                        id_to_order_info.remove(&maker_id);
                                    }
                                }
                                
                                if ask_queue.is_empty() {
                                    book.asks.remove(&lowest_ask_price);
                                }
                                
                                if !id_to_order_info.contains_key(&next_id) {
                                    break;
                                }
                            }
                        }
                        Side::Sell => {
                            while let Some((&highest_bid_price, bid_queue)) = book.bids.iter_mut().next_back() {
                                if highest_bid_price < price {
                                    break;
                                }
                                
                                if let Some(buyer_order) = bid_queue.front_mut() {
                                    let maker_id = buyer_order.id();
                                    
                                    if let Some(taker_queue) = book.asks.get_mut(&price) {
                                        if let Some(taker_pos) = taker_queue.iter().position(|o| o.id() == next_id) {
                                            let taker_order = &mut taker_queue[taker_pos];
                                            if taker_order.quantity() == 0 {
                                                break;
                                            }
                                            
                                            let match_qty = std::cmp::min(taker_order.quantity(), buyer_order.quantity());
                                            let _ = taker_order.fill(match_qty);
                                            let _ = buyer_order.fill(match_qty);
                                            
                                            events.push(Event::OrderMatched {
                                                maker_id,
                                                taker_id: next_id,
                                                ticker: ticker.clone(),
                                                price: highest_bid_price,
                                                quantity: match_qty,
                                            });
                                            
                                            if taker_order.quantity() == 0 {
                                                taker_queue.remove(taker_pos);
                                                id_to_order_info.remove(&next_id);
                                                if taker_queue.is_empty() {
                                                    book.asks.remove(&price);
                                                }
                                            }
                                        }
                                    }
                                    
                                    if buyer_order.quantity() == 0 {
                                        bid_queue.pop_front();
                                        id_to_order_info.remove(&maker_id);
                                    }
                                }
                                
                                if bid_queue.is_empty() {
                                    book.bids.remove(&highest_bid_price);
                                }
                                
                                if !id_to_order_info.contains_key(&next_id) {
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            Command::CancelOrder { client_order_id, order_id, ticker } => {
                // Idempotency check
                if self.idempotency_cache.contains(&client_order_id) {
                    events.push(Event::CancelRejected {
                        order_id,
                        client_order_id,
                        reason: "Duplicate client_order_id (idempotency violation)".to_string(),
                    });
                    return events;
                }
                self.idempotency_cache.insert(client_order_id.clone());

                if self.id_to_order_info.contains_key(&order_id) {
                    let cancel_event = Event::OrderCanceled { order_id, client_order_id, ticker };
                    events.push(cancel_event.clone());
                    self.apply_event(cancel_event);
                } else {
                    events.push(Event::CancelRejected {
                        order_id,
                        client_order_id,
                        reason: "Order not found".to_string(),
                    });
                }
            }
        }
        events
    }

    pub fn apply_event(&mut self, event: Event) {
        match event {
            Event::OrderAccepted { order_id, client_order_id: _, ticker, side, price, quantity } => {
                let mut order = Order::new(order_id, side, ticker.clone(), price, quantity);
                let _ = order.rest();
                
                let book = self.books.entry(ticker.clone()).or_insert(OrderBook::new());
                self.id_to_order_info.insert(order_id, (ticker, side, price));
                book.add_order(order);
            }
            Event::OrderMatched { maker_id, taker_id, ticker, price: _, quantity } => {
                // 1. Update Maker Order
                if let Some((_, maker_side, maker_price)) = self.id_to_order_info.get(&maker_id).cloned() {
                    if let Some(book) = self.books.get_mut(&ticker) {
                        let should_remove_price = {
                            let queue = match maker_side {
                                Side::Buy => book.bids.get_mut(&maker_price),
                                Side::Sell => book.asks.get_mut(&maker_price),
                            };
                            if let Some(queue) = queue {
                                if let Some(pos) = queue.iter().position(|o| o.id() == maker_id) {
                                    let order = &mut queue[pos];
                                    let _ = order.fill(quantity);
                                    if order.quantity() == 0 {
                                        queue.remove(pos);
                                        self.id_to_order_info.remove(&maker_id);
                                    }
                                }
                                queue.is_empty()
                            } else {
                                false
                            }
                        };
                        if should_remove_price {
                            match maker_side {
                                Side::Buy => { book.bids.remove(&maker_price); }
                                Side::Sell => { book.asks.remove(&maker_price); }
                            };
                        }
                    }
                }
                
                // 2. Update Taker Order
                if let Some((_, taker_side, taker_price)) = self.id_to_order_info.get(&taker_id).cloned() {
                    if let Some(book) = self.books.get_mut(&ticker) {
                        let should_remove_price = {
                            let queue = match taker_side {
                                Side::Buy => book.bids.get_mut(&taker_price),
                                Side::Sell => book.asks.get_mut(&taker_price),
                            };
                            if let Some(queue) = queue {
                                if let Some(pos) = queue.iter().position(|o| o.id() == taker_id) {
                                    let order = &mut queue[pos];
                                    let _ = order.fill(quantity);
                                    if order.quantity() == 0 {
                                        queue.remove(pos);
                                        self.id_to_order_info.remove(&taker_id);
                                    }
                                }
                                queue.is_empty()
                            } else {
                                false
                            }
                        };
                        if should_remove_price {
                            match taker_side {
                                Side::Buy => { book.bids.remove(&taker_price); }
                                Side::Sell => { book.asks.remove(&taker_price); }
                            };
                        }
                    }
                }
            }
            Event::OrderCanceled { order_id, client_order_id: _, ticker } => {
                if let Some((_, side, order_price)) = self.id_to_order_info.get(&order_id).cloned() {
                    if let Some(book) = self.books.get_mut(&ticker) {
                        let should_remove_price = {
                            let queue = match side {
                                Side::Buy => book.bids.get_mut(&order_price),
                                Side::Sell => book.asks.get_mut(&order_price),
                            };
                            if let Some(queue) = queue {
                                if let Some(pos) = queue.iter().position(|o| o.id() == order_id) {
                                    let order = &mut queue[pos];
                                    let _ = order.cancel();
                                    queue.remove(pos);
                                    self.id_to_order_info.remove(&order_id);
                                }
                                queue.is_empty()
                            } else {
                                false
                            }
                        };
                        if should_remove_price {
                            match side {
                                Side::Buy => { book.bids.remove(&order_price); }
                                Side::Sell => { book.asks.remove(&order_price); }
                            };
                        }
                    }
                }
            }
            Event::OrderRejected { .. } | Event::CancelRejected { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_partial_fill_buyer_absorbs_seller() {
        let mut engine = Engine::new();
        let buy_order = Order::new(1, Side::Buy, "AAPL".to_string(), 15000, 100);
        let cmd = Command::PlaceOrder { client_order_id: "c1".to_string(), side: buy_order.side, ticker: buy_order.ticker.clone(), price: buy_order.price, quantity: buy_order.quantity };
        let _ = engine.process_command(cmd, buy_order.id());

        let sell_order = Order::new(2, Side::Sell, "AAPL".to_string(), 14900, 40);
        let cmd2 = Command::PlaceOrder { client_order_id: "c2".to_string(), side: sell_order.side, ticker: sell_order.ticker.clone(), price: sell_order.price, quantity: sell_order.quantity };
        let _ = engine.process_command(cmd2, sell_order.id());

        let book = engine.books.get("AAPL").unwrap();
        assert!(book.asks.is_empty(), "Asks should be empty!");
        let highest_bid_queue = book.bids.get(&15000).expect("Queue should exist");
        assert_eq!(highest_bid_queue.len(), 1, "There should be one buyer left");
        let resting_buyer = highest_bid_queue.front().unwrap();
        assert_eq!(resting_buyer.quantity(), 60, "Buyer should have 60 shares remaining");
        assert_eq!(resting_buyer.state(), OrderState::Partial, "Resting buyer state should be Partial");
    }

    #[test]
    fn test_order_state_transitions() {
        let mut order = Order::new(1, Side::Buy, "AAPL".to_string(), 15000, 100);
        assert_eq!(order.state(), OrderState::New);
        assert!(order.rest().is_ok());
        assert_eq!(order.state(), OrderState::Resting);

        assert!(order.fill(40).is_ok());
        assert_eq!(order.state(), OrderState::Partial);
        assert_eq!(order.quantity(), 60);

        assert!(order.fill(60).is_ok());
        assert_eq!(order.state(), OrderState::Filled);
        assert_eq!(order.quantity(), 0);

        assert!(order.cancel().is_err());

        let mut order2 = Order::new(2, Side::Sell, "AAPL".to_string(), 15000, 100);
        assert!(order2.cancel().is_ok());
        assert_eq!(order2.state(), OrderState::Canceled);
        assert!(order2.fill(10).is_err());
    }

    #[test]
    fn test_fill_validation_math() {
        let mut order = Order::new(1, Side::Buy, "AAPL".to_string(), 15000, 100);
        assert!(order.fill(0).is_err());
        assert!(order.fill(101).is_err());
        assert_eq!(order.quantity(), 100);
    }

    #[test]
    fn test_risk_config_validation() {
        let engine = Engine::new();
        let bad_ticker_order = Order::new(1, Side::Buy, "BTC".to_string(), 15000, 100);
        assert!(engine.risk_config.validate(&bad_ticker_order).is_err());

        let high_qty_order = Order::new(2, Side::Buy, "AAPL".to_string(), 15000, 1_000_001);
        assert!(engine.risk_config.validate(&high_qty_order).is_err());

        let zero_price_order = Order::new(3, Side::Buy, "AAPL".to_string(), 0, 100);
        assert!(engine.risk_config.validate(&zero_price_order).is_err());

        let high_price_order = Order::new(4, Side::Buy, "AAPL".to_string(), 1_000_000_001, 100);
        assert!(engine.risk_config.validate(&high_price_order).is_err());

        let valid_order = Order::new(5, Side::Buy, "AAPL".to_string(), 15000, 100);
        assert!(engine.risk_config.validate(&valid_order).is_ok());
    }

    #[test]
    fn test_process_command_events() {
        let mut engine = Engine::new();
        let cmd = Command::PlaceOrder {
            client_order_id: "client_1".to_string(),
            side: Side::Buy,
            ticker: "AAPL".to_string(),
            price: 15000,
            quantity: 100,
        };
        let events = engine.process_command(cmd, 1);
        assert_eq!(events.len(), 1);
        assert_eq!(
            events[0],
            Event::OrderAccepted {
                order_id: 1,
                client_order_id: "client_1".to_string(),
                ticker: "AAPL".to_string(),
                side: Side::Buy,
                price: 15000,
                quantity: 100,
            }
        );

        let cmd2 = Command::PlaceOrder {
            client_order_id: "client_2".to_string(),
            side: Side::Sell,
            ticker: "AAPL".to_string(),
            price: 14900,
            quantity: 40,
        };
        let events2 = engine.process_command(cmd2, 2);
        assert_eq!(events2.len(), 2);
        assert_eq!(
            events2[0],
            Event::OrderAccepted {
                order_id: 2,
                client_order_id: "client_2".to_string(),
                ticker: "AAPL".to_string(),
                side: Side::Sell,
                price: 14900,
                quantity: 40,
            }
        );
        assert_eq!(
            events2[1],
            Event::OrderMatched {
                maker_id: 1,
                taker_id: 2,
                ticker: "AAPL".to_string(),
                price: 15000,
                quantity: 40,
            }
        );

        let cmd_cancel = Command::CancelOrder {
            client_order_id: "client_3".to_string(),
            order_id: 1,
            ticker: "AAPL".to_string(),
        };
        let events3 = engine.process_command(cmd_cancel, 3);
        assert_eq!(events3.len(), 1);
        assert_eq!(
            events3[0],
            Event::OrderCanceled {
                order_id: 1,
                client_order_id: "client_3".to_string(),
                ticker: "AAPL".to_string(),
            }
        );

        let cmd_rejected = Command::PlaceOrder {
            client_order_id: "client_4".to_string(),
            side: Side::Buy,
            ticker: "AAPL".to_string(),
            price: 0,
            quantity: 100,
        };
        let events4 = engine.process_command(cmd_rejected, 4);
        assert_eq!(events4.len(), 1);
        assert!(matches!(events4[0], Event::OrderRejected { .. }));
    }

    #[test]
    fn test_event_replay_recovery() {
        let mut engine_a = Engine::new();
        let cmd1 = Command::PlaceOrder { client_order_id: "c1".to_string(), side: Side::Buy, ticker: "AAPL".to_string(), price: 15000, quantity: 100 };
        let cmd2 = Command::PlaceOrder { client_order_id: "c2".to_string(), side: Side::Sell, ticker: "AAPL".to_string(), price: 14900, quantity: 40 };
        let cmd3 = Command::CancelOrder { client_order_id: "c3".to_string(), order_id: 1, ticker: "AAPL".to_string() };

        let mut all_events = Vec::new();
        all_events.extend(engine_a.process_command(cmd1, 1));
        all_events.extend(engine_a.process_command(cmd2, 2));
        all_events.extend(engine_a.process_command(cmd3, 3));

        let mut engine_b = Engine::new();
        for event in all_events {
            engine_b.apply_event(event);
        }

        assert_eq!(engine_a.id_to_order_info, engine_b.id_to_order_info);
        let book_a = engine_a.books.get("AAPL").unwrap();
        let book_b = engine_b.books.get("AAPL").unwrap();
        assert_eq!(book_a.bids.len(), book_b.bids.len());
        assert_eq!(book_a.asks.len(), book_b.asks.len());
    }

    #[test]
    fn test_idempotency_deduplication() {
        let mut engine = Engine::new();
        let cmd = Command::PlaceOrder {
            client_order_id: "dup_123".to_string(),
            side: Side::Buy,
            ticker: "AAPL".to_string(),
            price: 15000,
            quantity: 100,
        };
        
        let events1 = engine.process_command(cmd.clone(), 1);
        assert_eq!(events1.len(), 1);
        assert!(matches!(events1[0], Event::OrderAccepted { .. }));

        // Repeat with identical client_order_id
        let events2 = engine.process_command(cmd, 2);
        assert_eq!(events2.len(), 1);
        assert!(matches!(events2[0], Event::OrderRejected { reason: ref r, .. } if r.contains("Duplicate")));
    }
}