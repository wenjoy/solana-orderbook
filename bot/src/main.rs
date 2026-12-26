use std::{error::Error, thread::sleep, time::Duration};

use rand::Rng;
use reqwest::Client;
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize)]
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
    pub decimal: u32,
}

fn plan_tick(
    current_mid: u64,
    tick: u64,
    price_step: i64,
    taker_is_buy: bool,
    maker_open_order_ids: &[String],
    cfg: &BotConfig,
) -> (u64, Vec<BotAction>) {
    // get next_mid
    let min_allowd_price = cfg.tick_size.saturating_mul(10);
    let delta = price_step.saturating_mul(cfg.tick_size as i64);
    let next_mid = current_mid
        .saturating_add_signed(delta)
        .max(min_allowd_price);

    let mut actions = vec![];
    // eat open order
    for order_id in maker_open_order_ids {
        actions.push(BotAction::CancelOrder(order_id.clone()));
    }

    // order action
    for level in 1..cfg.depth_levels {
        let spread_offset = cfg.tick_size.saturating_mul(level);
        let level_quantity = cfg.base_qty.saturating_mul(level);

        let bid_price = next_mid.saturating_sub(spread_offset);
        let ask_price = next_mid.saturating_add(spread_offset);

        actions.push(BotAction::PlaceOrder {
            role: AccountRole::Maker,
            side: Side::Bid,
            price: bid_price,
            quantity: level_quantity,
        });
        actions.push(BotAction::PlaceOrder {
            role: AccountRole::Maker,
            side: Side::Ask,
            price: ask_price,
            quantity: level_quantity,
        });

        if cfg.taker_interval_ticks > 0 && tick.is_multiple_of(cfg.taker_interval_ticks) {
            let taker_qty = (cfg.base_qty / 2).max(1);

            if taker_is_buy {
                actions.push(BotAction::PlaceOrder {
                    role: AccountRole::Taker,
                    side: Side::Bid,
                    price: next_mid.saturating_add(cfg.tick_size),
                    quantity: taker_qty,
                });
            } else {
                actions.push(BotAction::PlaceOrder {
                    role: AccountRole::Taker,
                    side: Side::Ask,
                    price: next_mid.saturating_sub(cfg.tick_size),
                    quantity: taker_qty,
                });
            }
        }
    }

    (next_mid, actions)
}

#[derive(Debug, Serialize)]
struct PlaceOrderRequest<'a> {
    side: Side,
    price: u64,
    quantity: u64,
    user: &'a str,
    market: &'a str,
}
#[derive(Debug, Deserialize)]
struct OpenOrderResponse {
    id: String,
}
struct MarketMakerRunner {
    client: Client,
    cfg: BotConfig,
    current_mid_price: u64,
}
impl MarketMakerRunner {
    fn new(cfg: BotConfig) -> Self {
        let current_mid_price = cfg.initial_mid_price;
        Self {
            // 设置 5 秒 HTTP 超时，防止后端卡顿时 Bot 无限期挂起
            client: Client::builder()
                .timeout(Duration::from_secs(5))
                .build()
                .expect("failed to build reqwest client"),
            cfg,
            current_mid_price,
        }
    }
    async fn fetch_maker_open_orders(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let url = format!(
            "{}/orders?user={}",
            self.cfg.api_base_url, self.cfg.maker_user
        );
        let orders: Vec<OpenOrderResponse> = self.client.get(&url).send().await?.json().await?;
        Ok(orders.into_iter().map(|o| o.id).collect())
    }
    async fn execute_action(&self, action: BotAction) -> Result<(), Box<dyn Error>> {
        match action {
            BotAction::CancelOrder(order_id) => {
                let url = format!("{}/orders/{}", self.cfg.api_base_url, order_id);
                let resp = self.client.delete(&url).send().await?;

                if !resp.status().is_success() {
                    eprintln!("  [Warn] Cancel order {order_id} status: {}", resp.status());
                }
            }
            BotAction::PlaceOrder {
                role,
                side,
                price,
                quantity,
            } => {
                let user = match role {
                    AccountRole::Maker => &self.cfg.maker_user,
                    AccountRole::Taker => &self.cfg.taker_user,
                };
                let payload = PlaceOrderRequest {
                    user,
                    price: price * 10u64.pow(self.cfg.decimal),
                    side,
                    quantity,
                    market: &self.cfg.market,
                };
                let url = format!("{}/orders", self.cfg.api_base_url);
                let resp = self.client.post(&url).json(&payload).send().await?;

                if !resp.status().is_success() {
                    let status = resp.status();
                    let body = resp.text().await.unwrap_or_default();
                    eprintln!(
                        "  [Warn] Place {role:?} {side:?} @ {price} failed ({status}): {body}"
                    );
                }
            }
        }
        Ok(())
    }
    async fn run(&mut self) -> Result<(), Box<dyn Error>> {
        println!("Starting Stage-1 MM Bot on market: {}", self.cfg.market);
        println!("  Maker Pubkey: {}", self.cfg.maker_user);
        println!("  Taker Pubkey: {}", self.cfg.taker_user);

        let mut tick: u64 = 0;
        loop {
            tick += 1;

            let open_ids = match self.fetch_maker_open_orders().await {
                Ok(ids) => ids,
                Err(err) => {
                    eprintln!("[Tick {tick}] Error fetching open orders: {err:#}");
                    sleep(Duration::from_secs(self.cfg.loop_interval_secs));
                    continue;
                }
            };

            let (price_step, taker_is_buy) = {
                let mut rng = rand::rng();
                (rng.random_range(-2..=2), rng.random_bool(0.5))
            };

            let (next_mid, actions) = plan_tick(
                self.current_mid_price,
                tick,
                price_step,
                taker_is_buy,
                &open_ids,
                &self.cfg,
            );

            self.current_mid_price = next_mid;

            let actions_count = actions.len();
            for action in actions {
                if let Err(err) = self.execute_action(action).await {
                    eprintln!("[Tick {tick}] Action execution error: {err:#}");
                }
            }

            println!(
                "[Tick {tick}] Mid Price: {} | Canceled: {} | Executed Actions: {}",
                self.current_mid_price,
                open_ids.len(),
                actions_count
            );

            sleep(Duration::from_secs(self.cfg.loop_interval_secs));
        }
    }
}

struct StoredChainConfig {
    market: String,
    maker_user: String,
    taker_user: String,
}

async fn load_chain_config(database_url: &str) -> Result<StoredChainConfig, Box<dyn Error>> {
    let (client, connection) = tokio_postgres::connect(database_url, tokio_postgres::NoTls).await?;
    tokio::spawn(async move {
        if let Err(error) = connection.await {
            eprintln!("database connection error: {error}");
        }
    });

    let row = client
        .query_opt(
            "select m.market_pda, w.maker_pubkey, w.taker_pubkey
             from markets m
             left join bot_wallets w
               on w.market_id = m.id and w.market_pda = m.market_pda
             order by m.id desc
             limit 1",
            &[],
        )
        .await?
        .ok_or("no market found in database; run programs/scripts/prepare.sh first")?;

    let market: Option<String> = row.try_get("market_pda")?;
    let maker_user: Option<String> = row.try_get("maker_pubkey")?;
    let taker_user: Option<String> = row.try_get("taker_pubkey")?;
    let market = market
        .filter(|value| !value.is_empty())
        .ok_or("latest market has no market_pda; rerun programs/scripts/prepare.sh")?;
    let maker_user = maker_user.ok_or("maker wallet missing; run accounts-helper first")?;
    let taker_user = taker_user.ok_or("taker wallet missing; run accounts-helper first")?;

    Ok(StoredChainConfig {
        market,
        maker_user,
        taker_user,
    })
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // Load `.env.local` from the current working directory.
    // dotenvy does not overwrite vars that are already set in the environment.
    dotenvy::from_filename(".env.local").ok();

    let database_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| {
        "postgres://orderbook:123@127.0.0.1:6432/orderbook_markets".to_string()
    });
    let chain = load_chain_config(&database_url).await?;

    let cfg = BotConfig {
        api_base_url: std::env::var("API_BASE_URL")
            .unwrap_or_else(|_| "http://127.0.0.1:8080".to_string()),
        market: chain.market,
        maker_user: chain.maker_user,
        taker_user: chain.taker_user,
        initial_mid_price: 150,
        tick_size: 1,
        base_qty: 100,
        depth_levels: 10,
        taker_interval_ticks: 2,
        loop_interval_secs: 2,
        decimal: 9,
    };

    let mut runner = MarketMakerRunner::new(cfg);
    runner.run().await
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
            decimal: 9,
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
