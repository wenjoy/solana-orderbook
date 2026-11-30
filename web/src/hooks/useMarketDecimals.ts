import { useEffect, useState } from "react";
import type { MarketPair } from "../markets";
import { fetchMarketDecimals, type MarketDecimals } from "../lib/chainStatus";

const EMPTY: MarketDecimals = { baseDecimals: null, quoteDecimals: null };

/**
 * Fetch base/quote mint decimals for the active market regardless of wallet state.
 */
export function useMarketDecimals(market: MarketPair | null): MarketDecimals {
  const [decimals, setDecimals] = useState<MarketDecimals>(EMPTY);

  useEffect(() => {
    if (!market) {
      setDecimals(EMPTY);
      return;
    }
    let cancelled = false;
    setDecimals(EMPTY);
    fetchMarketDecimals(market)
      .then((next) => {
        if (!cancelled) setDecimals(next);
      })
      .catch(() => {
        if (!cancelled) setDecimals(EMPTY);
      });
    return () => {
      cancelled = true;
    };
  }, [market]);

  return decimals;
}
