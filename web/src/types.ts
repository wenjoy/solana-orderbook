/**
 * 后端与链上的 `price` / `quantity` 都是 **u64**：
 * - `price`    = 人类价格 × 10^baseDecimals（显示时按 baseDecimals 缩放）
 * - `quantity` = 用户输入的数量，原样提交
 *
 * 链上结算按 quote = price × quantity 计算。
 */
export type Side = "Bid" | "Ask";

export interface DepthLevel {
  price: number;
  quantity: number;
  order_count: number;
}

export interface Trade {
  id: string;
  /** UUID 字符串 */
  taker_order_id: string;
  maker_order_id: string;
  price: number;
  quantity: number;
  /** ISO 时间戳（后端 chrono DateTime<Utc>） */
  timestamp: string;
  /** taker 的方向 */
  side: Side;
  taker_user: string;
  maker_user: string;
}

export interface Orderbook {
  bids: DepthLevel[];
  asks: DepthLevel[];
}

export interface LocalOrder {
  id: number;
  side: Side;
  price: number;
  remaining: number;
  user: string;
}

export type SettlementStatus =
  | "pending"
  | "simulated"
  | "submitted"
  | "confirmed"
  | "failed";

export interface SettlementJob {
  id: number;
  status: SettlementStatus;
  trade: Trade;
  ix_data_hex: string;
  accounts: {
    authority: string;
    market: string;
    maker_vault: string;
    taker_vault: string;
  };
  signature: string | null;
  error: string | null;
  created_at_ms: number;
  updated_at_ms: number;
}

export interface PlaceOrderResponse {
  order_id: number | null;
  trades: Trade[];
  remaining: number | null;
  settlements: SettlementJob[];
}

export type CandleInterval = "1m" | "5m" | "15m" | "1h" | "4h" | "1d";

export interface Candle {
  /** Unix timestamp in seconds (UTC bucket start) */
  time: number;
  /** Raw u64 integer price units (same scale as Trade.price) */
  open: number;
  high: number;
  low: number;
  close: number;
  /** Raw u64 base quantity units (same scale as Trade.quantity) */
  volume: number;
}

export type WsEvent =
  | { type: "OrderbookUpdate"; data: Orderbook }
  | { type: "Trade"; data: Trade }
  | {
      type: "CandleUpdate";
      data: {
        market: string;
        interval: CandleInterval;
        candle: Candle;
      };
    }
  | {
      type: "OrderPlaced";
      data: {
        order_id: number;
        side: Side;
        price: number;
        remaining: number;
        user: string;
      };
    }
  | { type: "OrderCancelled"; data: { order_id: number } }
  | {
      type: "SettlementUpdate";
      data: {
        settlement_id: number;
        status: SettlementStatus;
        signature: string | null;
        trade_price: number;
        trade_quantity: number;
      };
    };
