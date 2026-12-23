use chrono::Utc;
use orderbook_engine::engine::MatchingEngine;
use orderbook_engine::engine::order::*;
use uuid::Uuid;

const MAKER: &str = "alice";
const TAKER: &str = "bob";

fn make_limit_order_by(user: &str, side: Side, price: u64, qty: u64) -> Order {
    Order {
        market: "market".into(),
        id: Uuid::new_v4(),
        side,
        user: user.into(),
        price: Some(price),
        quantity: qty,
        filled_quantity: 0,
        status: OrderStatus::Open,
        timestamp: Utc::now(),
    }
}

fn make_limit_order(side: Side, price: u64, qty: u64) -> Order {
    make_limit_order_by(MAKER, side, price, qty)
}

fn make_taker_order(side: Side, price: u64, qty: u64) -> Order {
    make_limit_order_by(TAKER, side, price, qty)
}

fn make_market_order(side: Side, qty: u64) -> Order {
    Order {
        market: "market".into(),
        id: Uuid::new_v4(),
        side,
        user: TAKER.into(),
        price: None,
        quantity: qty,
        filled_quantity: 0,
        status: OrderStatus::Open,
        timestamp: Utc::now(),
    }
}

#[test]
fn test_simple_full_fill() {
    let mut engine = MatchingEngine::new();

    let sell = make_limit_order(Side::Ask, 100, 10);
    let (sell_order, trades) = engine.place_order(sell).unwrap();
    assert!(trades.is_empty());
    assert_eq!(sell_order.status, OrderStatus::Open);

    let buy = make_taker_order(Side::Bid, 100, 10);
    let (buy_order, trades) = engine.place_order(buy).unwrap();

    assert_eq!(trades.len(), 1);
    assert_eq!(trades[0].price, 100);
    assert_eq!(trades[0].quantity, 10);
    assert_eq!(buy_order.status, OrderStatus::Filled);
    assert_eq!(buy_order.filled_quantity, 10);

    let snap = engine.get_snapshot(10);
    assert!(snap.bids.is_empty());
    assert!(snap.bids.is_empty());
}

#[test]
fn test_partial_fill() {
    let mut engine = MatchingEngine::new();

    let sell = make_limit_order(Side::Ask, 100, 10);
    engine.place_order(sell).unwrap();
    let buy = make_taker_order(Side::Bid, 100, 6);
    let (buy_order, trades) = engine.place_order(buy).unwrap();

    assert_eq!(trades[0].price, 100);
    assert_eq!(trades[0].quantity, 6);
    assert_eq!(buy_order.filled_quantity, 6);
    assert_eq!(buy_order.status, OrderStatus::Filled);

    let snap = engine.get_snapshot(2);
    assert_eq!(snap.asks.len(), 1);
    assert_eq!(snap.asks[0].quantity, 4);
    assert_eq!(snap.bids.len(), 0);
}

#[test]
fn test_multi_level_match() {
    let mut engine = MatchingEngine::new();

    engine
        .place_order(make_limit_order(Side::Ask, 100, 10))
        .unwrap();
    engine
        .place_order(make_limit_order(Side::Ask, 101, 10))
        .unwrap();
    engine
        .place_order(make_limit_order(Side::Ask, 102, 10))
        .unwrap();

    let buy = make_taker_order(Side::Bid, 102, 22);
    let (buy_order, trades) = engine.place_order(buy).unwrap();

    assert_eq!(buy_order.price, Some(102));
    assert_eq!(buy_order.filled_quantity, 22);
    assert_eq!(buy_order.status, OrderStatus::Filled);

    assert_eq!(trades.len(), 3);
    assert_eq!(trades[0].price, 100);
    assert_eq!(trades[0].quantity, 10);
    assert_eq!(trades[1].price, 101);
    assert_eq!(trades[1].quantity, 10);
    assert_eq!(trades[2].price, 102);
    assert_eq!(trades[2].quantity, 2);

    let snap = engine.get_snapshot(1);
    assert_eq!(snap.asks[0].price, 102);
    assert_eq!(snap.asks[0].quantity, 8);
}

#[test]
fn test_cancel_order() {
    let mut engine = MatchingEngine::new();

    let order = make_limit_order(Side::Bid, 100, 10);
    let order_id = order.id;
    engine.place_order(order).unwrap();

    let cancelled = engine.cancel_order(order_id).unwrap();
    assert_eq!(cancelled.status, OrderStatus::Cancelled);

    let snap = engine.get_snapshot(2);
    assert!(snap.bids.is_empty());

    assert!(engine.cancel_order(order_id).is_err());
}

#[test]
fn test_market_order_insufficient_liquidity() {
    let mut engine = MatchingEngine::new();

    engine
        .place_order(make_limit_order(Side::Ask, 100, 5))
        .unwrap();

    let buy = make_market_order(Side::Bid, 10);
    let (buy_order, trades) = engine.place_order(buy).unwrap();

    assert_eq!(trades.len(), 1);
    assert_eq!(trades[0].quantity, 5);
    assert_eq!(buy_order.status, OrderStatus::PartiallyFilled);
    assert_eq!(buy_order.filled_quantity, 5);

    // The unfilled remainder must not rest on the book.
    let snap = engine.get_snapshot(10);
    assert!(snap.bids.is_empty());
    assert!(snap.asks.is_empty());
}

#[test]
fn test_market_order_without_liquidity_does_not_rest() {
    let mut engine = MatchingEngine::new();

    let buy = make_market_order(Side::Bid, 10);
    let (buy_order, trades) = engine.place_order(buy).unwrap();

    assert!(trades.is_empty());
    assert_eq!(buy_order.filled_quantity, 0);
    assert_eq!(buy_order.status, OrderStatus::Cancelled);

    let snap = engine.get_snapshot(10);
    assert!(snap.asks.is_empty());
    assert!(snap.bids.is_empty());
}

#[test]
fn test_price_time_priority() {
    let mut engine = MatchingEngine::new();

    let sell1 = make_limit_order(Side::Ask, 100, 5);
    let sell_id = sell1.id;
    engine.place_order(sell1).unwrap();

    let sell2 = make_limit_order(Side::Ask, 100, 5);
    engine.place_order(sell2).unwrap();

    let buy = make_taker_order(Side::Bid, 100, 5);
    let (_, trades) = engine.place_order(buy).unwrap();

    assert_eq!(trades.len(), 1);
    assert_eq!(trades[0].maker_order_id, sell_id);
}

// --- self-trade prevention ---

#[test]
fn test_self_trade_not_matched_on_bid() {
    let mut engine = MatchingEngine::new();

    // alice rests an ask, then alice bids against it: must not self-match.
    let sell = make_limit_order_by(MAKER, Side::Ask, 100, 10);
    engine.place_order(sell).unwrap();

    let buy = make_limit_order_by(MAKER, Side::Bid, 100, 5);
    let (buy_order, trades) = engine.place_order(buy).unwrap();

    assert!(trades.is_empty());
    assert_eq!(buy_order.filled_quantity, 0);
    // limit order rests instead of being dropped
    assert_eq!(buy_order.status, OrderStatus::Open);

    let snap = engine.get_snapshot(10);
    assert_eq!(snap.asks[0].quantity, 10);
    assert!(snap.bids.iter().all(|b| b.quantity == 5));
}

#[test]
fn test_self_trade_not_matched_on_ask() {
    let mut engine = MatchingEngine::new();

    let buy = make_limit_order_by(MAKER, Side::Bid, 100, 10);
    engine.place_order(buy).unwrap();

    let sell = make_limit_order_by(MAKER, Side::Ask, 100, 4);
    let (sell_order, trades) = engine.place_order(sell).unwrap();

    assert!(trades.is_empty());
    assert_eq!(sell_order.filled_quantity, 0);
    assert_eq!(sell_order.status, OrderStatus::Open);
}

#[test]
fn test_self_order_skipped_but_other_maker_still_matches() {
    let mut engine = MatchingEngine::new();

    // alice is first in the queue, bob second at the same price.
    engine
        .place_order(make_limit_order_by("alice", Side::Ask, 100, 5))
        .unwrap();
    engine
        .place_order(make_limit_order_by("bob", Side::Ask, 100, 5))
        .unwrap();

    let buy = make_limit_order_by("alice", Side::Bid, 100, 10);
    let (buy_order, trades) = engine.place_order(buy).unwrap();

    assert_eq!(trades.len(), 1);
    assert_eq!(trades[0].quantity, 5);
    assert_eq!(trades[0].maker_user, "bob");
    assert_eq!(trades[0].taker_user, "alice");
    assert_eq!(buy_order.filled_quantity, 5);
    assert_eq!(buy_order.status, OrderStatus::PartiallyFilled);

    let snap = engine.get_snapshot(10);
    assert_eq!(snap.asks.len(), 1);
    assert_eq!(snap.asks[0].quantity, 5);
}

#[test]
fn test_self_order_at_best_level_stops_walk() {
    let mut engine = MatchingEngine::new();

    engine
        .place_order(make_limit_order_by("alice", Side::Ask, 100, 5))
        .unwrap();
    engine
        .place_order(make_limit_order_by("bob", Side::Ask, 101, 5))
        .unwrap();

    // best ask (100) only has alice's own order -> the engine stops, it does not
    // skip ahead to a worse price level.
    let buy = make_limit_order_by("alice", Side::Bid, 102, 10);
    let (buy_order, trades) = engine.place_order(buy).unwrap();

    assert!(trades.is_empty());
    assert_eq!(buy_order.filled_quantity, 0);
    assert_eq!(buy_order.status, OrderStatus::Open);
}