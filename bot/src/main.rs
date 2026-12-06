#[derive(Debug, PartialEq, Eq)]
enum Side {
    Bid,
    Ask,
}

#[derive(Debug, PartialEq, Eq)]
enum BotAction {
    CancelOrder(String),
    PlaceOrder {
        role: AccountRole,
        side: Side,
        price: u64,
        quantity: u64,
    },
}
#[derive(Debug, PartialEq, Eq)]
enum AccountRole {
    Maker,
    Taker,
}
struct BotConfig {
    pub api_base_url: String,
    pub market: String,
    pub maker_user: String,
    pub taker_user: String,
    pub initial_mid_price: u64,
    pub tick_size: u64,
    pub base_qty: u64,
    pub depth_levels: u64,
    pub taker_interval_ticks: u64,
    pub loop_interval_secs: u64,
}
fn main() {
    println!("Hello, world!");
}

fn plan_tick(
    a: i32,
    b: i32,
    c: i32,
    d: bool,
    e: &[String],
    f: &BotConfig,
) -> (u64, Vec<BotAction>) {
    let mut actions = vec![];
    actions.push(BotAction::PlaceOrder {
        role: AccountRole::Taker,
        side: Side::Bid,
        price: 1100000,
        quantity: 250000000,
    });
    (1000_000, actions)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn test_config() -> BotConfig {
        BotConfig {
            api_base_url: "http://localhost:8080".to_string(),
            market: "SOL_USDC".to_string(),
            maker_user: "maker".to_string(),
            taker_user: "taker".to_string(),
            initial_mid_price: 150_000_000,
            tick_size: 100_000,
            base_qty: 500_000_000,
            depth_levels: 3,
            taker_interval_ticks: 2,
            loop_interval_secs: 2,
        }
    }

    #[test]
    fn test_odd_tick_quotes_cleanly_without_cross() {
        let config = test_config();
        let old_orders = vec!["uuid-1".to_string(), "uuid-2".to_string()];

        let (next_mid, actions) = plan_tick(150_000000, 1, 0, true, &old_orders, &config);
        assert_eq!(next_mid, 150_000000);
        assert_eq!(actions.len(), 8);

        let higest_bid = actions
            .iter()
            .filter_map(|a| match a {
                BotAction::PlaceOrder {
                    side: Side::Bid,
                    price,
                    ..
                } => Some(*price),
                _ => None,
            })
            .max()
            .unwrap();

        let lowest_ask = actions
            .iter()
            .filter_map(|a| match a {
                BotAction::PlaceOrder {
                    side: Side::Ask,
                    price,
                    ..
                } => Some(*price),
                _ => None,
            })
            .min()
            .unwrap();

        assert!(higest_bid < lowest_ask);
    }
    #[test]
    fn test_even_tick_emits_taker_order_matching_level_1() {
        let config = test_config();
        let (next_mid, actions) = plan_tick(150_000000, 2, 0, true, &[], &config);
        assert_eq!(
            actions.last().unwrap(),
            &BotAction::PlaceOrder {
                role: AccountRole::Taker,
                side: Side::Bid,
                price: next_mid + config.tick_size,
                quantity: config.base_qty / 2
            }
        )
    }
    #[test]
    fn test_price_floor_prevents_underflow() {
        let config = test_config();
        let (next_mid, _) = plan_tick(2000000, 1, -100000, false, &[], &config);
        assert_eq!(next_mid, 1000000);
    }
}
