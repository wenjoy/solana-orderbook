import { useState } from "react";
import type { SettlementJob, SettlementStatus, Trade } from "../types";
import { formatPrice, formatQty } from "../lib/amount";
import { formatClock, formatDateTime } from "../lib/time";

interface Props {
  trades: Trade[];
  settlements: SettlementJob[];
  baseDecimals: number | null;
  quoteDecimals: number | null;
}

const statusColor: Record<SettlementStatus, string> = {
  pending: "text-yellow-400",
  simulated: "text-accent",
  submitted: "text-purple-400",
  confirmed: "text-bid",
  failed: "text-ask",
};

export function Trades({
  trades,
  settlements,
  baseDecimals,
  quoteDecimals,
}: Props) {
  const [expandedTradeId, setExpandedTradeId] = useState<string | null>(null);
  const list = [...trades].reverse().slice(0, 40);
  const settlementByTradeId = new Map(
    settlements.map((settlement) => [settlement.trade.id, settlement])
  );

  return (
    <div className="panel flex h-[320px] flex-col overflow-hidden lg:h-full lg:min-h-[320px]">
      <div className="panel-title">Recent Trades</div>
      <div className="grid grid-cols-5 gap-1 border-b border-surface-3 px-3 py-1 text-[10px] uppercase text-gray-500">
        <span>Time</span>
        <span className="text-right">Price</span>
        <span className="text-right">Qty</span>
        <span className="text-right">Side</span>
        <span className="text-right">Taker</span>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto font-mono text-xs">
        {list.length === 0 && (
          <p className="px-3 py-4 text-center text-gray-600">No trades yet</p>
        )}
        {list.map((trade) => {
          const buy = trade.side === "Bid";
          const expanded = expandedTradeId === trade.id;
          const settlement = settlementByTradeId.get(trade.id);
          const detailsId = `trade-settlement-${trade.id}`;

          return (
            <div key={trade.id}>
              <button
                type="button"
                aria-expanded={expanded}
                aria-controls={detailsId}
                onClick={() =>
                  setExpandedTradeId(expanded ? null : trade.id)
                }
                className="grid w-full grid-cols-5 gap-1 px-3 py-0.5 text-left hover:bg-surface-2"
              >
                <span
                  className="flex min-w-0 items-center gap-1 text-[10px] text-gray-500"
                  title={formatDateTime(trade.timestamp)}
                >
                  <span aria-hidden="true">{expanded ? "▾" : "▸"}</span>
                  <span className="truncate">{formatClock(trade.timestamp)}</span>
                </span>
                <span className={`text-right ${buy ? "text-bid" : "text-ask"}`}>
                  {formatPrice(trade.price, baseDecimals, quoteDecimals)}
                </span>
                <span className="truncate text-right text-gray-300">
                  {formatQty(trade.quantity, baseDecimals)}
                </span>
                <span className={`text-right ${buy ? "text-bid" : "text-ask"}`}>
                  {buy ? "buy" : "sell"}
                </span>
                <span className="truncate text-right text-gray-500">
                  {trade.taker_user}
                </span>
              </button>

              {expanded && (
                <div
                  id={detailsId}
                  className="border-y border-surface-3 bg-surface px-3 py-2"
                >
                  {settlement ? (
                    <div className="space-y-1">
                      <div className="flex items-center justify-between">
                        <span className="text-gray-400">
                          Settlement #{settlement.id}
                          <span
                            className="ml-2 text-[10px] text-gray-600"
                            title={formatDateTime(settlement.created_at_ms)}
                          >
                            {formatClock(settlement.created_at_ms)}
                          </span>
                        </span>
                        <span className={statusColor[settlement.status]}>
                          {settlement.status}
                        </span>
                      </div>
                      {settlement.signature && (
                        <div
                          className="truncate text-[10px] text-gray-600"
                          title={settlement.signature}
                        >
                          sig {settlement.signature}
                        </div>
                      )}
                      {settlement.error && (
                        <div className="break-words text-[10px] text-orange-400">
                          error: {settlement.error}
                        </div>
                      )}
                    </div>
                  ) : (
                    <p className="text-gray-600">
                      No settlement data for this trade
                    </p>
                  )}
                </div>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
