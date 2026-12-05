import type { Candle, CandleInterval, Trade } from "../types";
import { formatPrice, formatQty } from "./amount";

export const CANDLE_INTERVALS: CandleInterval[] = [
  "1m",
  "5m",
  "15m",
  "1h",
  "4h",
  "1d",
];

export const INTERVAL_SECONDS: Record<CandleInterval, number> = {
  "1m": 60,
  "5m": 300,
  "15m": 900,
  "1h": 3600,
  "4h": 14400,
  "1d": 86400,
};

/** Align Unix seconds timestamp down to the start of its interval bucket. */
export function bucketTime(timestampSec: number, interval: CandleInterval): number {
  const step = INTERVAL_SECONDS[interval];
  return Math.floor(timestampSec / step) * step;
}

export function rawPriceToHuman(
  raw: number,
  baseDecimals: number | null,
  quoteDecimals: number | null
): number {
  if (baseDecimals == null || quoteDecimals == null) return raw;
  return Number(formatPrice(raw, baseDecimals, quoteDecimals));
}

export function rawQtyToHuman(raw: number, baseDecimals: number | null): number {
  if (baseDecimals == null) return raw;
  return Number(formatQty(raw, baseDecimals));
}

/**
 * Merge an incoming Trade into an ascending Candle[] series (all values in raw units).
 */
export function applyTradeToCandles(
  candles: Candle[],
  trade: Trade,
  interval: CandleInterval
): Candle[] {
  const ms = Date.parse(trade.timestamp);
  const sec = Number.isFinite(ms) && ms > 0 ? Math.floor(ms / 1000) : Math.floor(Date.now() / 1000);
  const t = bucketTime(sec, interval);

  if (candles.length === 0) {
    return [
      {
        time: t,
        open: trade.price,
        high: trade.price,
        low: trade.price,
        close: trade.price,
        volume: trade.quantity,
      },
    ];
  }

  const last = candles[candles.length - 1];
  if (t < last.time) {
    // Out-of-order historical tick: ignore or update matching bar if present
    const idx = candles.findIndex((c) => c.time === t);
    if (idx < 0) return candles;
    const target = candles[idx];
    const copy = [...candles];
    copy[idx] = {
      ...target,
      high: Math.max(target.high, trade.price),
      low: Math.min(target.low, trade.price),
      close: trade.price,
      volume: target.volume + trade.quantity,
    };
    return copy;
  }

  if (t === last.time) {
    const copy = candles.slice(0, -1);
    copy.push({
      ...last,
      high: Math.max(last.high, trade.price),
      low: Math.min(last.low, trade.price),
      close: trade.price,
      volume: last.volume + trade.quantity,
    });
    return copy;
  }

  return [
    ...candles,
    {
      time: t,
      open: last.close,
      high: Math.max(last.close, trade.price),
      low: Math.min(last.close, trade.price),
      close: trade.price,
      volume: trade.quantity,
    },
  ];
}

/**
 * Insert or replace a single candle bar (e.g. from WS CandleUpdate).
 */
export function upsertCandle(candles: Candle[], incoming: Candle): Candle[] {
  if (candles.length === 0) return [incoming];
  const last = candles[candles.length - 1];
  if (incoming.time > last.time) {
    return [...candles, incoming];
  }
  if (incoming.time === last.time) {
    return [...candles.slice(0, -1), incoming];
  }
  const idx = candles.findIndex((c) => c.time === incoming.time);
  if (idx >= 0) {
    const copy = [...candles];
    copy[idx] = incoming;
    return copy;
  }
  return [...candles, incoming].sort((a, b) => a.time - b.time);
}
