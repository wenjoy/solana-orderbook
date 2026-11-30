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

/** Simple deterministic PRNG for stable mock candles per market + interval. */
function mulberry32(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function hashString(input: string): number {
  let h = 2166136261;
  for (let i = 0; i < input.length; i += 1) {
    h ^= input.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

/**
 * Generate realistic mock OHLCV candles for local development before `/candles` is live.
 * Output units match `baseDecimals` / `quoteDecimals` when known, or human units when null.
 */
export function generateMockCandles(params: {
  interval: CandleInterval;
  count?: number;
  anchorHumanPrice?: number;
  baseDecimals: number | null;
  quoteDecimals: number | null;
  marketKey?: string;
}): Candle[] {
  const {
    interval,
    count = 120,
    anchorHumanPrice = 2.0,
    baseDecimals,
    quoteDecimals,
    marketKey = "default",
  } = params;

  const step = INTERVAL_SECONDS[interval];
  const nowSec = Math.floor(Date.now() / 1000);
  const endBucket = bucketTime(nowSec, interval);
  const startBucket = endBucket - (count - 1) * step;

  const rand = mulberry32(hashString(`${marketKey}:${interval}`));
  const decimalsKnown = baseDecimals != null && quoteDecimals != null;
  const priceDiff = decimalsKnown ? quoteDecimals - baseDecimals : 0;
  const priceScale = decimalsKnown ? 10 ** priceDiff : 1;
  const qtyScale = baseDecimals != null ? 10 ** baseDecimals : 1;

  // Ensure enough raw tick resolution so rounded integers still form varied candles
  const minHumanAnchor = !decimalsKnown
    ? 0
    : priceDiff >= 2
      ? 0
      : priceDiff === 1
        ? 20
        : 100 * 10 ** -priceDiff;
  const effectiveAnchor = Math.max(anchorHumanPrice, minHumanAnchor);

  const barsHuman: {
    time: number;
    open: number;
    high: number;
    low: number;
    close: number;
    volume: number;
  }[] = [];

  let price = Math.max(0.01, effectiveAnchor * (0.88 + rand() * 0.16));
  const volatility =
    interval === "1m"
      ? 0.006
      : interval === "5m"
        ? 0.01
        : interval === "15m"
          ? 0.015
          : interval === "1h"
            ? 0.022
            : interval === "4h"
              ? 0.035
              : 0.05;

  for (let i = 0; i < count; i += 1) {
    const time = startBucket + i * step;
    const open = price;
    // Mean-revert gently toward effectiveAnchor
    const pull = ((effectiveAnchor - open) / effectiveAnchor) * 0.08;
    const wave = Math.sin(i / 7) * (volatility * 0.35);
    const deltaPct = pull + wave + (rand() - 0.49) * volatility * 2;
    const close = Math.max(0.0001, open * (1 + deltaPct));

    const bodyHigh = Math.max(open, close);
    const bodyLow = Math.min(open, close);
    const upperWick = bodyHigh * rand() * volatility * 0.9;
    const lowerWick = bodyLow * rand() * volatility * 0.9;
    const high = bodyHigh + upperWick;
    const low = Math.max(0.0001, bodyLow - lowerWick);

    const moveFactor = Math.abs(close - open) / Math.max(open, 1e-6);
    const volume = Number(
      ((8 + rand() * 45) * (1 + moveFactor * 35)).toFixed(4)
    );

    barsHuman.push({ time, open, high, low, close, volume });
    price = close;
  }

  return barsHuman.map((b) => ({
    time: b.time,
    open: decimalsKnown ? Math.max(1, Math.round(b.open * priceScale)) : Number(b.open.toFixed(4)),
    high: decimalsKnown ? Math.max(1, Math.round(b.high * priceScale)) : Number(b.high.toFixed(4)),
    low: decimalsKnown ? Math.max(1, Math.round(b.low * priceScale)) : Number(b.low.toFixed(4)),
    close: decimalsKnown ? Math.max(1, Math.round(b.close * priceScale)) : Number(b.close.toFixed(4)),
    volume: baseDecimals != null ? Math.max(1, Math.round(b.volume * qtyScale)) : b.volume,
  }));
}
