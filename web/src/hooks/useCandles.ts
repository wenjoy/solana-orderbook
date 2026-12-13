import { useCallback, useEffect, useMemo, useState } from "react";
import { PublicKey } from "@solana/web3.js";
import { api } from "../api";
import type { MarketPair } from "../markets";
import type { Candle, CandleInterval, Trade } from "../types";
import { deriveMarket, programId } from "../lib/settlementIx";
import { applyTradeToCandles, upsertCandle } from "../lib/candles";
import { transformer } from "../lib/decimalTransformer";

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
}) {
  const { market, interval } = params;

  const marketAddress = useMemo(() => safeMarketAddress(market), [market]);
  const [candles, setCandles] = useState<Candle[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    if (!marketAddress) {
      setCandles([]);
      setError(null);
      return;
    }

    setLoading(true);
    setError(null);

    try {
      const rows = await api.candles({
        market: marketAddress,
        interval,
      });
      const sorted = [...rows].sort((a, b) => a.time - b.time);
      setCandles(transformer.candles(sorted));
    } catch (e) {
      setCandles([]);
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  }, [marketAddress, interval]);

  useEffect(() => {
    void load();
  }, [load]);

  const onTrade = useCallback(
    (trade: Trade) => {
      setCandles((prev) => applyTradeToCandles(prev, trade, interval));
    },
    [interval]
  );

  const onCandleUpdate = useCallback(
    (ev: { market: string; interval: CandleInterval; candle: Candle }) => {
      if (ev.interval !== interval) return;
      if (marketAddress && ev.market && ev.market !== marketAddress) return;
      setCandles((prev) => upsertCandle(prev, ev.candle));
    },
    [interval, marketAddress]
  );

  return {
    candles,
    loading,
    error,
    refresh: load,
    onTrade,
    onCandleUpdate,
  };
}
