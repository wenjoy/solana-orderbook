import { useEffect, useState, type FormEvent } from "react";
import { PublicKey } from "@solana/web3.js";
import type { MarketPair } from "../markets";
import {
  fetchReadyReport,
  type ReadyReport,
  type TokenAccountStatus,
} from "../lib/chainStatus";
import { formatUnits } from "../lib/amount";

type Props = {
  market: MarketPair | null;
};

const WALLET_STORAGE_KEY = "orderbook.debug.wallet-inspector";

function readStoredWallets(): string[] {
  try {
    const stored = window.sessionStorage.getItem(WALLET_STORAGE_KEY);
    if (!stored) return [];
    const parsed: unknown = JSON.parse(stored);
    if (!Array.isArray(parsed)) return [];

    const addresses = parsed.flatMap((value) => {
      if (typeof value !== "string") return [];
      try {
        return [new PublicKey(value).toBase58()];
      } catch {
        return [];
      }
    });
    return [...new Set(addresses)];
  } catch {
    return [];
  }
}

function formatAmount(
  amount: bigint | null,
  decimals: number | null,
  symbol: string
): string {
  if (amount == null) return "—";
  return `${formatUnits(amount, decimals)} ${symbol}`;
}

function Detail({
  label,
  value,
  mono = true,
}: {
  label: string;
  value: React.ReactNode;
  mono?: boolean;
}) {
  return (
    <div className="flex items-start justify-between gap-4 border-b border-surface-3 py-2 text-xs last:border-b-0">
      <span className="shrink-0 text-gray-400">{label}</span>
      <span
        className={`text-right text-gray-200 ${mono ? "break-all font-mono text-[11px]" : ""}`}
      >
        {value}
      </span>
    </div>
  );
}

function MintBalance({
  title,
  symbol,
  mint,
  tokenAccount,
  decimals,
}: {
  title: string;
  symbol: string;
  mint: string;
  tokenAccount: TokenAccountStatus;
  decimals: number | null;
}) {
  return (
    <div className="rounded-lg border border-surface-3 bg-surface-0/40 p-3">
      <div className="flex items-center justify-between gap-2">
        <span className="text-xs font-semibold text-gray-300">
          {title} · {symbol}
        </span>
        <span className={tokenAccount.exists ? "text-xs text-bid" : "text-xs text-ask"}>
          {tokenAccount.exists ? "ATA found" : "ATA not created"}
        </span>
      </div>
      <div className="mt-3 break-all font-mono text-xl text-gray-100">
        {formatAmount(tokenAccount.amount, decimals, symbol)}
      </div>
      <div className="mt-3 space-y-2 text-[10px] text-gray-500">
        <div>
          <div className="text-gray-400">Wallet ATA</div>
          <div className="break-all font-mono">{tokenAccount.address}</div>
        </div>
        <div>
          <div className="text-gray-400">Mint</div>
          <div className="break-all font-mono">{mint}</div>
        </div>
        <div className="flex justify-between gap-3 font-mono">
          <span>Raw: {tokenAccount.amount?.toString() ?? "—"}</span>
          <span>Decimals: {decimals ?? "—"}</span>
        </div>
      </div>
    </div>
  );
}

function WalletCard({
  address,
  market,
  onRemove,
}: {
  address: string;
  market: MarketPair;
  onRemove: () => void;
}) {
  const [report, setReport] = useState<ReadyReport | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [refreshKey, setRefreshKey] = useState(0);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);

    fetchReadyReport({ pair: market, wallet: address })
      .then((nextReport) => {
        if (!cancelled) setReport(nextReport);
      })
      .catch((e) => {
        if (!cancelled) {
          setReport(null);
          setError(e instanceof Error ? e.message : String(e));
        }
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });

    return () => {
      cancelled = true;
    };
  }, [address, market, refreshKey]);

  const baseSymbol = market.baseSymbol;
  const quoteSymbol = market.quoteSymbol;
  const vault = report?.userVault.decoded;

  return (
    <section className="panel">
      <div className="panel-title flex items-start justify-between gap-3 normal-case tracking-normal">
        <div className="min-w-0">
          <div className="text-gray-200">Wallet</div>
          <div className="mt-1 break-all font-mono text-[11px] font-normal text-gray-400">
            {address}
          </div>
        </div>
        <div className="flex shrink-0 gap-2">
          <button
            type="button"
            className="btn-ghost px-2 py-1 text-[10px]"
            disabled={loading}
            onClick={() => setRefreshKey((key) => key + 1)}
          >
            {loading ? "Loading…" : "Refresh"}
          </button>
          <button
            type="button"
            className="btn-ghost px-2 py-1 text-[10px] text-ask"
            onClick={onRemove}
          >
            Remove
          </button>
        </div>
      </div>

      <div className="space-y-4 p-3">
        {error && (
          <div className="rounded-md border border-ask/40 bg-ask/10 p-3 text-xs text-ask">
            Failed to load wallet: {error}
          </div>
        )}

        {loading && !report && (
          <div className="py-8 text-center text-xs text-gray-400">
            Loading wallet balances and vault…
          </div>
        )}

        {report && (
          <>
            <div className="grid gap-3 md:grid-cols-2">
              <MintBalance
                title="Base balance"
                symbol={baseSymbol}
                mint={report.baseMint.address}
                tokenAccount={report.walletBaseAta}
                decimals={report.baseMint.decimals}
              />
              <MintBalance
                title="Quote balance"
                symbol={quoteSymbol}
                mint={report.quoteMint.address}
                tokenAccount={report.walletQuoteAta}
                decimals={report.quoteMint.decimals}
              />
            </div>

            <div className="rounded-lg border border-surface-3 bg-surface-0/40 px-3">
              <div className="flex items-center justify-between border-b border-surface-3 py-2">
                <span className="text-xs font-semibold text-gray-300">UserVault</span>
                <span
                  className={
                    report.userVault.decoded?.is_initialized
                      ? "text-xs text-bid"
                      : "text-xs text-ask"
                  }
                >
                  {report.userVault.decoded?.is_initialized
                    ? "Initialized"
                    : report.userVault.exists
                      ? "Not initialized"
                      : "Not created"}
                </span>
              </div>
              <Detail label="Vault PDA" value={report.userVault.address} />
              <Detail
                label="Base vault balance"
                value={formatAmount(
                  vault?.base_balance ?? null,
                  report.baseMint.decimals,
                  baseSymbol
                )}
              />
              <Detail
                label="Quote vault balance"
                value={formatAmount(
                  vault?.quote_balance ?? null,
                  report.quoteMint.decimals,
                  quoteSymbol
                )}
              />
              <Detail label="Owner" value={vault?.owner ?? "—"} />
              <Detail label="Market" value={vault?.market ?? report.marketPda.address} />
              <Detail label="Bump" value={vault?.bump ?? "—"} />
              <Detail
                label="Lamports"
                value={report.userVault.lamports?.toLocaleString("en-US") ?? "—"}
              />
              <Detail label="Account owner" value={report.userVault.owner ?? "—"} />
              <Detail
                label="Data length"
                value={report.userVault.dataLen != null ? `${report.userVault.dataLen} bytes` : "—"}
              />
            </div>
          </>
        )}
      </div>
    </section>
  );
}

export function WalletInspector({ market }: Props) {
  const [input, setInput] = useState("");
  const [wallets, setWallets] = useState<string[]>(readStoredWallets);
  const [formError, setFormError] = useState<string | null>(null);

  useEffect(() => {
    try {
      window.sessionStorage.setItem(WALLET_STORAGE_KEY, JSON.stringify(wallets));
    } catch {
      // Storage may be unavailable in privacy-restricted browser contexts.
    }
  }, [wallets]);

  const addWallet = (event: FormEvent) => {
    event.preventDefault();
    setFormError(null);

    if (!market) {
      setFormError("Select a market before adding a wallet.");
      return;
    }

    let address: string;
    try {
      address = new PublicKey(input.trim()).toBase58();
    } catch {
      setFormError("Enter a valid Solana public address.");
      return;
    }

    if (wallets.includes(address)) {
      setFormError("This wallet already has a card.");
      return;
    }

    setWallets((current) => [address, ...current]);
    setInput("");
  };

  return (
    <div className="space-y-4">
      <div className="panel">
        <div className="panel-title">Wallet inspector</div>
        <form className="space-y-2 p-3" onSubmit={addWallet}>
          <label className="label" htmlFor="debug-wallet-address">
            Wallet public address
          </label>
          <div className="flex flex-col gap-2 sm:flex-row">
            <input
              id="debug-wallet-address"
              className="input flex-1"
              value={input}
              onChange={(event) => {
                setInput(event.target.value);
                setFormError(null);
              }}
              placeholder="Enter a Solana wallet public address"
              autoComplete="off"
              spellCheck={false}
            />
            <button
              type="submit"
              className="btn-primary shrink-0 text-xs"
              disabled={!market || !input.trim()}
            >
              Add card
            </button>
          </div>
          {formError && <p className="text-xs text-ask">{formError}</p>}
          <p className="text-[11px] text-gray-500">
            Shows the current market&apos;s base/quote wallet balances and UserVault data.
            No wallet connection is required.
          </p>
        </form>
      </div>

      {market && wallets.length > 0 && (
        <div className="grid items-start gap-4 lg:grid-cols-2">
          {wallets.map((address) => (
            <WalletCard
              key={address}
              address={address}
              market={market}
              onRemove={() =>
                setWallets((current) => current.filter((item) => item !== address))
              }
            />
          ))}
        </div>
      )}
    </div>
  );
}
