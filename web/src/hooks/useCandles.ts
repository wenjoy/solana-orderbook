import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { PublicKey } from "@solana/web3.js";
import { api } from "../api";
import type { MarketPair } from "../markets";
import type { Candle, CandleInterval, Trade } from "../types";
import { deriveMarket, programId } from "../lib/settlementIx";
import {
  applyTradeToCandles,
  generateMockCandles,
  upsertCandle,
} from "../lib/candles";

export type CandleSource = "api" | "mock";

const FORCE_MOCK =
  (import.meta.env.VITE_MOCK_CANDLES as string | undefined) === "true";

function safeMarketAddress(market: MarketPair | null): string | undefined {
  if (!market) return undefined;
  try {
    const [pda] = deriveMarket(
      programId(),
      new PublicKey(market.baseMint),
      new PublicKey(market.quoteMint)
    );
    return pda.toBase58();
  } catch {
    return market.symbol;
  }
}

export function useCandles(params: {
  market: MarketPair | null;
  interval: CandleInterval;
  baseDecimals: number | null;
  quoteDecimals: number | null;
  anchorHumanPrice?: number;
}) {
  const { market, interval, baseDecimals, quoteDecimals, anchorHumanPrice } =
    params;

  const marketAddress = useMemo(() => safeMarketAddress(market), [market]);
  const [candles, setCandles] = useState<Candle[]>([]);
  const [loading, setLoading] = useState(false);
  const [source, setSource] = useState<CandleSource>("mock");
  const [error, setError] = useState<string | null>(null);

  const decimalsRef = useRef({ baseDecimals, quoteDecimals });
  decimalsRef.current = { baseDecimals, quoteDecimals };

  const anchorRef = useRef(anchorHumanPrice);
  anchorRef.current = anchorHumanPrice;

  const buildMock = useCallback(() => {
    const dec = decimalsRef.current;
    return generateMockCandles({
      interval,
      baseDecimals: dec.baseDecimals,
      quoteDecimals: dec.quoteDecimals,
      anchorHumanPrice: anchorRef.current,
      marketKey: market?.id ?? "default",
    });
  }, [interval, market?.id]);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);

    if (FORCE_MOCK) {
      setCandles(buildMock());
      setSource("mock");
      setLoading(false);
      return;
    }

    try {
      const rows = await api.candles({
        market: marketAddress,
        interval,
        limit: 200,
      });
      const sorted = [...rows].sort((a, b) => a.time - b.time);
      setCandles(sorted);
      setSource("api");
    } catch (e) {
      // Backend /candles not ready yet → fall back to deterministic mock data
      setCandles(buildMock());
      setSource("mock");
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  }, [marketAddress, interval, buildMock]);

  useEffect(() => {
    void load();
  }, [load]);

  // Re-scale mock candles once mint decimals resolve so display matches real precision
  useEffect(() => {
    if (source !== "mock") return;
    setCandles(buildMock());
  }, [source, baseDecimals, quoteDecimals, buildMock]);

  const onTrade = useCallback(
    (trade: Trade) => {
      setCandles((prev) => {
        if (source !== "api") return prev;
        return applyTradeToCandles(prev, trade, interval);
      });
    },
    [source, interval]
  );

  const onCandleUpdate = useCallback(
    (ev: { market: string; interval: CandleInterval; candle: Candle }) => {
      if (ev.interval !== interval) return;
      if (marketAddress && ev.market && ev.market !== marketAddress) return;
      setSource("api");
      setCandles((prev) => upsertCandle(prev, ev.candle));
    },
    [interval, marketAddress]
  );

  return {
    candles,
    loading,
    source,
    error,
    refresh: load,
    onTrade,
    onCandleUpdate,
  };
}
