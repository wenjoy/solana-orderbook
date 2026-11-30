import { useEffect, useMemo, useRef, useState } from "react";
import {
  CandlestickSeries,
  ColorType,
  CrosshairMode,
  HistogramSeries,
  createChart,
  type CandlestickData,
  type HistogramData,
  type IChartApi,
  type ISeriesApi,
  type UTCTimestamp,
} from "lightweight-charts";
import type { MarketPair } from "../markets";
import type { Candle, CandleInterval } from "../types";
import type { CandleSource } from "../hooks/useCandles";
import {
  CANDLE_INTERVALS,
  rawPriceToHuman,
  rawQtyToHuman,
} from "../lib/candles";

type Props = {
  market: MarketPair | null;
  candles: Candle[];
  interval: CandleInterval;
  onIntervalChange: (iv: CandleInterval) => void;
  baseDecimals: number | null;
  quoteDecimals: number | null;
  loading: boolean;
  source: CandleSource;
  onRefresh: () => void;
};

type DisplayBar = {
  time: number;
  open: number;
  high: number;
  low: number;
  close: number;
  volume: number;
};

function fmtNum(v: number, precision: number): string {
  if (!Number.isFinite(v)) return "—";
  return v.toLocaleString("en-US", {
    minimumFractionDigits: Math.min(2, precision),
    maximumFractionDigits: precision,
  });
}

function fmtTime(sec: number): string {
  if (!Number.isFinite(sec) || sec <= 0) return "";
  return new Date(sec * 1000).toLocaleString(undefined, {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function CandlestickChart({
  market,
  candles,
  interval,
  onIntervalChange,
  baseDecimals,
  quoteDecimals,
  loading,
  source,
  onRefresh,
}: Props) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const chartRef = useRef<IChartApi | null>(null);
  const candleSeriesRef = useRef<ISeriesApi<"Candlestick"> | null>(null);
  const volumeSeriesRef = useRef<ISeriesApi<"Histogram"> | null>(null);
  const fittedContextRef = useRef<string>("");

  const [hovered, setHovered] = useState<DisplayBar | null>(null);

  const precision = useMemo(() => {
    if (baseDecimals == null || quoteDecimals == null) return 2;
    const diff = quoteDecimals - baseDecimals;
    return Math.min(6, Math.max(2, diff));
  }, [baseDecimals, quoteDecimals]);

  const bars = useMemo<DisplayBar[]>(() => {
    return candles.map((c) => ({
      time: c.time,
      open: rawPriceToHuman(c.open, baseDecimals, quoteDecimals),
      high: rawPriceToHuman(c.high, baseDecimals, quoteDecimals),
      low: rawPriceToHuman(c.low, baseDecimals, quoteDecimals),
      close: rawPriceToHuman(c.close, baseDecimals, quoteDecimals),
      volume: rawQtyToHuman(c.volume, baseDecimals),
    }));
  }, [candles, baseDecimals, quoteDecimals]);

  // Create chart instance once
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    const chart = createChart(el, {
      width: el.clientWidth,
      height: el.clientHeight || 360,
      layout: {
        background: { type: ColorType.Solid, color: "#161b22" },
        textColor: "#8b949e",
        fontFamily: "JetBrains Mono, ui-monospace, SFMono-Regular, monospace",
        fontSize: 11,
      },
      grid: {
        vertLines: { color: "#21262d" },
        horzLines: { color: "#21262d" },
      },
      crosshair: {
        mode: CrosshairMode.Normal,
        vertLine: { color: "#30363d", labelBackgroundColor: "#21262d" },
        horzLine: { color: "#30363d", labelBackgroundColor: "#21262d" },
      },
      rightPriceScale: {
        borderColor: "#30363d",
      },
      timeScale: {
        borderColor: "#30363d",
        timeVisible: true,
        secondsVisible: false,
      },
    });

    const candleSeries = chart.addSeries(CandlestickSeries, {
      upColor: "#3fb950",
      downColor: "#f85149",
      borderUpColor: "#3fb950",
      borderDownColor: "#f85149",
      wickUpColor: "#3fb950",
      wickDownColor: "#f85149",
      priceScaleId: "right",
    });

    const volumeSeries = chart.addSeries(HistogramSeries, {
      priceFormat: { type: "volume" },
      priceScaleId: "volume",
    });

    chart.priceScale("right").applyOptions({
      scaleMargins: { top: 0.08, bottom: 0.25 },
    });
    chart.priceScale("volume").applyOptions({
      scaleMargins: { top: 0.8, bottom: 0 },
    });

    chart.subscribeCrosshairMove((param) => {
      if (!param.time || !param.seriesData) {
        setHovered(null);
        return;
      }
      const c = param.seriesData.get(candleSeries) as
        | CandlestickData<UTCTimestamp>
        | undefined;
      const v = param.seriesData.get(volumeSeries) as
        | HistogramData<UTCTimestamp>
        | undefined;
      if (!c) {
        setHovered(null);
        return;
      }
      setHovered({
        time: Number(c.time),
        open: c.open,
        high: c.high,
        low: c.low,
        close: c.close,
        volume: v?.value ?? 0,
      });
    });

    chartRef.current = chart;
    candleSeriesRef.current = candleSeries;
    volumeSeriesRef.current = volumeSeries;

    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        const { width, height } = entry.contentRect;
        if (width > 0 && height > 0) {
          chart.applyOptions({ width, height });
        }
      }
    });
    ro.observe(el);

    return () => {
      ro.disconnect();
      chart.remove();
      chartRef.current = null;
      candleSeriesRef.current = null;
      volumeSeriesRef.current = null;
    };
  }, []);

  // Update price precision & seconds visibility when decimals or interval change
  useEffect(() => {
    const candleSeries = candleSeriesRef.current;
    const chart = chartRef.current;
    if (!candleSeries || !chart) return;

    candleSeries.applyOptions({
      priceFormat: {
        type: "price",
        precision,
        minMove: 10 ** -precision,
      },
    });
    chart.timeScale().applyOptions({
      timeVisible: interval !== "1d",
      secondsVisible: false,
    });
  }, [precision, interval]);

  // Push candle & volume data to chart
  useEffect(() => {
    const candleSeries = candleSeriesRef.current;
    const volumeSeries = volumeSeriesRef.current;
    const chart = chartRef.current;
    if (!candleSeries || !volumeSeries || !chart) return;

    const candleData: CandlestickData<UTCTimestamp>[] = bars.map((b) => ({
      time: b.time as UTCTimestamp,
      open: b.open,
      high: b.high,
      low: b.low,
      close: b.close,
    }));

    const volumeData: HistogramData<UTCTimestamp>[] = bars.map((b) => ({
      time: b.time as UTCTimestamp,
      value: b.volume,
      color:
        b.close >= b.open
          ? "rgba(63, 185, 80, 0.35)"
          : "rgba(248, 81, 73, 0.35)",
    }));

    candleSeries.setData(candleData);
    volumeSeries.setData(volumeData);

    const contextKey = `${market?.id ?? "none"}:${interval}:${source}`;
    if (bars.length > 0 && fittedContextRef.current !== contextKey) {
      fittedContextRef.current = contextKey;
      chart.timeScale().fitContent();
    }
  }, [bars, market?.id, interval, source]);

  const activeBar = hovered ?? bars[bars.length - 1] ?? null;
  const isUp = activeBar ? activeBar.close >= activeBar.open : true;
  const changePct =
    activeBar && activeBar.open > 0
      ? ((activeBar.close - activeBar.open) / activeBar.open) * 100
      : null;

  return (
    <div className="panel flex flex-col overflow-hidden">
      {/* Header toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-surface-3 px-3 py-2">
        <div className="flex flex-wrap items-center gap-3">
          <div className="flex items-center gap-2">
            <span className="text-xs font-semibold uppercase tracking-wider text-gray-300">
              {market ? `${market.baseSymbol} / ${market.quoteSymbol}` : "Chart"}
            </span>
            {source === "mock" && (
              <span
                className="rounded border border-amber-500/30 bg-amber-500/10 px-1.5 py-0.5 text-[10px] font-medium text-amber-300"
                title="Showing mock OHLCV data until backend GET /candles is available"
              >
                Mock
              </span>
            )}
          </div>

          {activeBar && (
            <div className="flex flex-wrap items-center gap-x-3 gap-y-0.5 font-mono text-[11px]">
              <span className="text-gray-500">
                O{" "}
                <span className={isUp ? "text-bid" : "text-ask"}>
                  {fmtNum(activeBar.open, precision)}
                </span>
              </span>
              <span className="text-gray-500">
                H{" "}
                <span className={isUp ? "text-bid" : "text-ask"}>
                  {fmtNum(activeBar.high, precision)}
                </span>
              </span>
              <span className="text-gray-500">
                L{" "}
                <span className={isUp ? "text-bid" : "text-ask"}>
                  {fmtNum(activeBar.low, precision)}
                </span>
              </span>
              <span className="text-gray-500">
                C{" "}
                <span className={isUp ? "text-bid" : "text-ask"}>
                  {fmtNum(activeBar.close, precision)}
                </span>
              </span>
              {changePct != null && (
                <span className={isUp ? "text-bid" : "text-ask"}>
                  {changePct >= 0 ? "+" : ""}
                  {changePct.toFixed(2)}%
                </span>
              )}
              <span className="text-gray-500">
                Vol{" "}
                <span className="text-gray-300">
                  {fmtNum(activeBar.volume, 2)}
                </span>
              </span>
              {hovered && (
                <span className="text-[10px] text-gray-500">
                  {fmtTime(hovered.time)}
                </span>
              )}
            </div>
          )}
        </div>

        {/* Interval selector & actions */}
        <div className="flex items-center gap-1.5">
          <div className="flex rounded-md bg-surface-2 p-0.5">
            {CANDLE_INTERVALS.map((iv) => (
              <button
                key={iv}
                type="button"
                onClick={() => onIntervalChange(iv)}
                className={`rounded px-2 py-0.5 font-mono text-[11px] transition ${
                  interval === iv
                    ? "bg-surface-3 font-semibold text-white"
                    : "text-gray-400 hover:text-gray-200"
                }`}
              >
                {iv}
              </button>
            ))}
          </div>
          <button
            type="button"
            className="btn-ghost px-2 py-0.5 text-[10px]"
            onClick={() => chartRef.current?.timeScale().fitContent()}
            title="Fit chart"
          >
            Fit
          </button>
          <button
            type="button"
            className="btn-ghost px-2 py-0.5 text-[10px]"
            disabled={loading}
            onClick={onRefresh}
            title="Refresh candles"
          >
            {loading ? "…" : "↻"}
          </button>
        </div>
      </div>

      {/* Chart canvas */}
      <div className="relative h-[360px] w-full bg-surface-1">
        <div ref={containerRef} className="h-full w-full" />
        {!loading && bars.length === 0 && (
          <div className="pointer-events-none absolute inset-0 flex items-center justify-center">
            <p className="text-xs text-gray-500">
              No candle data for {interval} yet
            </p>
          </div>
        )}
      </div>
    </div>
  );
}
