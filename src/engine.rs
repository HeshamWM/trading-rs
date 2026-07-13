use std::collections::BTreeMap;
use std::collections::VecDeque;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
enum Side{
    Buy,
    Sell,
}

struct Order {
    id: u64,
    side: Side,
    ticker: String,
    price: u64,
    quantity: u64
}

struct OrderBook {
    bids: BTreeMap<u64, VecDeque<Order>>,
    asks: BTreeMap<u64, VecDeque<Order>>,
}

struct Engine {
    books: HashMap<String, OrderBook>,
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
                // Find the queue at this price, or create a new one, then push the order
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
    fn new() -> Self {
        Engine {
            books: HashMap::new(),
        }
    }

    fn process_order(&mut self, mut order: Order) {
        let book = self.books
            .entry(order.ticker.clone())
            .or_insert(OrderBook::new());

        let mut order_filled = false;

        match order.side {
            Side::Buy => {
            // Keep looping until our order is filled OR there are no more sellers we can afford
                while order.quantity > 0 {
                    // Grab the lowest ask. If the book is empty, break out of the loop.
                    let mut remove_level = false;
                    let mut price_to_remove: Option<u64> = None;

                    if let Some((&lowest_ask_price, ask_queue)) = book.asks.iter_mut().next() {
                        // If the seller wants more money than we are willing to pay, stop looking.
                        if lowest_ask_price > order.price {
                            break;
                        }

                        // Get the first seller in line
                        if let Some(seller_order) = ask_queue.front_mut() {
                            // For now, let's assume they have exactly the amount we want (we will add partial fills later)
                            if seller_order.quantity > order.quantity {
                                println!("TRADE EXECUTED: Bought {} shares of {} at {}", 
                                    order.quantity, order.ticker, lowest_ask_price);
                                
                                // Deduct sold shares
                                seller_order.quantity -= order.quantity; 
                                order.quantity = 0; // Our order is filled!
                                order_filled = true;
                            } else if seller_order.quantity < order.quantity {
                                println!("TRADE PARTIALLY EXECUTED: Bought {} shares of {} at {}", 
                                    seller_order.quantity, seller_order.ticker, lowest_ask_price);
                                
                                order.quantity -= seller_order.quantity; // Our order is filled!
                                
                                // Remove the seller from the queue
                                ask_queue.pop_front();
                            }
                            else if seller_order.quantity == order.quantity {
                                println!("TRADE EXECUTED: Sold {} shares of {} at {}", 
                                    order.quantity, order.ticker, lowest_ask_price);
                                
                                order.quantity = 0; // Our order is filled!
                                order_filled = true;
                                
                                // Remove the seller from the queue
                                ask_queue.pop_front();
                            }
                        }

                        // If that was the last seller at this price, mark this level for deletion
                        if ask_queue.is_empty() {
                            price_to_remove = Some(lowest_ask_price);
                        }
                    } else {
                        // No more sellers in the entire book
                        break; 
                    }

                    // Clean up the dead wood so we never hit an empty queue next time!
                    if let Some(price) = price_to_remove {
                        book.asks.remove(&price);
                    }
                }
            }
            Side::Sell => {
            // TODO: Implement the Sell logic!
            // 1. Get the HIGHEST bid price from book.bids. 
            //    Hint: Use .iter_mut().next_back() to get the highest value in a BTreeMap!
            // 2. Check if the incoming order.price is <= the highest_bid_price.
            // 3. Print a trade execution and pop the buyer's order from the queue.
            // 4. Set order_filled = true.
                    // Keep looping until our order is filled OR there are no more sellers we can afford
                while order.quantity > 0 {
                    let mut price_to_remove: Option<u64> = None;

                    if let Some((&highest_bid_price, bid_queue)) = book.bids.iter_mut().next_back() {
                        if highest_bid_price < order.price {
                            break;
                        }

                        // Get the first buyer in line
                        if let Some(buyer_order) = bid_queue.front_mut() {
                            // For now, let's assume they have exactly the amount we want (we will add partial fills later)
                            if buyer_order.quantity > order.quantity {
                                println!("TRADE EXECUTED: Sold {} shares of {} at {}", 
                                    order.quantity, order.ticker, highest_bid_price);
                               
                                // Deduct sold shares
                                buyer_order.quantity -= order.quantity; 
                                order.quantity = 0; // Our order is filled!
                                order_filled = true;
                            }
                            else if buyer_order.quantity < order.quantity {
                                println!("TRADE PARTIALLY EXECUTED: Sold {} shares of {} at {}", 
                                    buyer_order.quantity, buyer_order.ticker, highest_bid_price);
                                
                                order.quantity -= buyer_order.quantity; // Our order is filled!
                                
                                // Remove the seller from the queue
                                bid_queue.pop_front();
                            }
                            else if buyer_order.quantity == order.quantity {
                                println!("TRADE EXECUTED: Sold {} shares of {} at {}", 
                                    order.quantity, order.ticker, highest_bid_price);
                                
                                order.quantity = 0; // Our order is filled!
                                order_filled = true;
                                
                                // Remove the seller from the queue
                                bid_queue.pop_front();
                            }
                        }

                        // If that was the last seller at this price, mark this level for deletion
                        if bid_queue.is_empty() {
                           price_to_remove = Some(highest_bid_price);
                        }
                    } else {
                        // No more sellers in the entire book
                        break; 
                    }

                    // Clean up the dead wood so we never hit an empty queue next time!
                    if let Some(price) = price_to_remove {
                        book.bids.remove(&price);
                    }
                }
            }
        }
        // If no trade happened, add the order to the book to wait.
        if !order_filled {
            book.add_order(order);
        }
    }
}

#[cfg(test)]
mod tests {
    // Import everything from the outer engine.rs file into the test module
    use super::*;

    #[test]
    fn test_partial_fill_buyer_absorbs_seller() {
        let mut engine = Engine::new();

        // 1. A Buyer places an order for 100 shares at $150
        let buy_order = Order {
            id: 1,
            ticker: "AAPL".to_string(),
            side: Side::Buy,
            price: 15000, // $150.00
            quantity: 100,
        };
        engine.process_order(buy_order);

        // 2. A Seller comes in to sell 40 shares at $149 (This should cross the spread and execute!)
        let sell_order = Order {
            id: 2,
            ticker: "AAPL".to_string(),
            side: Side::Sell,
            price: 14900, // $149.00
            quantity: 40,
        };
        engine.process_order(sell_order);

        // 3. Verify the state of the engine
        let book = engine.books.get("AAPL").unwrap();

        // The seller's book should be completely empty because their order was instantly filled
        assert!(book.asks.is_empty(), "Asks should be empty!");

        // The buyer's queue should still have 1 order in it
        let highest_bid_queue = book.bids.get(&15000).expect("Queue should exist");
        assert_eq!(highest_bid_queue.len(), 1, "There should be one buyer left");

        // The buyer should now only want 60 shares (100 - 40)
        let resting_buyer = highest_bid_queue.front().unwrap();
        assert_eq!(resting_buyer.quantity, 60, "Buyer should have 60 shares remaining");
    }
}