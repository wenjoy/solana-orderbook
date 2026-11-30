import { useEffect, useState } from "react";
import type { Balances } from "../hooks/useBalances";
import type {
  AccountAction,
  AccountState,
  SetupRun,
  VaultData,
} from "../hooks/useTradingAccount";
import type { AccountSetup as Setup } from "../lib/chainStatus";
import type { MarketPair } from "../markets";
import type { Side } from "../types";
import { formatUnits, parseUnits } from "../lib/amount";
import { executeVaultTransfer } from "../lib/vaultTransfer";
import { AccountSetup } from "./AccountSetup";

type Props = {
  open: boolean;
  onClose: () => void;
  side: Side;
  market: MarketPair | null;
  marketsCount: number;
  onReloadMarkets: () => void;
  wallet: {
    pubkey: string | null;
    connected: boolean;
    connecting: boolean;
    restoring: boolean;
    hasPhantom: boolean;
    error: string | null;
    connect: () => Promise<void>;
  };
  account: {
    state: AccountState;
    setup: Setup | null;
    error: string | null;
    action: AccountAction;
    run: SetupRun;
    busy: boolean;
    vault: VaultData;
    check: (opts?: { silent?: boolean }) => Promise<void>;
  };
  balances: Balances & { refresh: () => void };
  onSetupAll: () => Promise<void>;
  onDeposited: () => void;
  showToast: (msg: string) => void;
};

/**
 * Guided onboarding modal shown when a user tries to trade without a connected
 * wallet or an initialized trading account.
 */
export function TradeSetupModal({
  open,
  onClose,
  side,
  market,
  marketsCount,
  onReloadMarkets,
  wallet,
  account,
  balances,
  onSetupAll,
  onDeposited,
  showToast,
}: Props) {
  const [asset, setAsset] = useState<"base" | "quote">(
    side === "Bid" ? "quote" : "base"
  );
  const [amount, setAmount] = useState("");
  const [depositBusy, setDepositBusy] = useState(false);
  const [depositError, setDepositError] = useState<string | null>(null);

  useEffect(() => {
    if (open) {
      setAsset(side === "Bid" ? "quote" : "base");
      setDepositError(null);
      setAmount("");
    }
  }, [open, side]);

  const isBusy =
    wallet.connecting || wallet.restoring || account.busy || depositBusy;

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !isBusy) onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, isBusy, onClose]);

  if (!open) return null;

  const phase: 1 | 2 | 3 = !wallet.connected
    ? 1
    : account.state !== "ready"
      ? 2
      : 3;

  const walletTokensFor = (mint: string) =>
    balances.tokens
      .filter((t) => t.mint === mint)
      .reduce((acc, t) => {
        try {
          return acc + BigInt(t.amount);
        } catch {
          return acc;
        }
      }, 0n);

  const renderPhase3 = () => {
    if (!market || !wallet.pubkey) return null;
    const isBase = asset === "base";
    const symbol = isBase ? market.baseSymbol : market.quoteSymbol;
    const mint = isBase ? market.baseMint : market.quoteMint;
    const decimals = isBase
      ? account.vault.baseDecimals
      : account.vault.quoteDecimals;
    const walletRaw = walletTokensFor(mint);
    const vaultRaw = isBase
      ? account.vault.baseBalance
      : account.vault.quoteBalance;
    const neededRaw =
      side === "Bid" ? account.vault.quoteBalance : account.vault.baseBalance;
    const neededSymbol =
      side === "Bid" ? market.quoteSymbol : market.baseSymbol;

    const handleDeposit = async () => {
      setDepositError(null);
      if (decimals == null) {
        setDepositError(`Unknown decimals for ${symbol}`);
        return;
      }
      const raw = parseUnits(amount, decimals);
      if (raw == null || raw <= 0n) {
        setDepositError("Enter a valid positive amount");
        return;
      }
      if (raw > walletRaw) {
        setDepositError(
          `Exceeds wallet balance (${formatUnits(walletRaw, decimals)} ${symbol})`
        );
        return;
      }
      setDepositBusy(true);
      try {
        const { signature } = await executeVaultTransfer({
          kind: "deposit",
          wallet: wallet.pubkey!,
          market,
          amountRaw: raw,
          isBase,
        });
        showToast(
          `Deposited ${formatUnits(raw, decimals)} ${symbol} · ${signature.slice(0, 12)}…`
        );
        onDeposited();
        onClose();
      } catch (e) {
        const msg = e instanceof Error ? e.message : String(e);
        setDepositError(msg);
      } finally {
        setDepositBusy(false);
      }
    };

    return (
      <div className="space-y-4">
        <div className="rounded-lg border border-bid/40 bg-bid/5 p-4">
          <div className="flex items-center gap-2 text-sm font-medium text-bid">
            <span>✓</span>
            <span>Trading account ready</span>
          </div>
          <p className="mt-1 text-xs text-gray-300">
            Your wallet and {market.baseSymbol}/{market.quoteSymbol} trading
            account are initialized.
            {neededRaw === 0n && (
              <>
                {" "}
                Deposit <span className="font-medium">{neededSymbol}</span> into
                your trading account to place your{" "}
                <span className="font-medium">{side}</span> order.
              </>
            )}
          </p>
        </div>

        <div className="rounded-lg border border-surface-3 bg-surface-2/50 p-3 text-xs space-y-1.5">
          <div className="flex justify-between">
            <span className="text-gray-400">
              Wallet {symbol} balance
            </span>
            <span className="font-mono text-gray-200">
              {formatUnits(walletRaw, decimals)} {symbol}
            </span>
          </div>
          <div className="flex justify-between">
            <span className="text-gray-400">
              Trading account {symbol}
            </span>
            <span className="font-mono text-gray-200">
              {formatUnits(vaultRaw, decimals)} {symbol}
            </span>
          </div>
        </div>

        <div className="space-y-2 rounded-lg border border-surface-3 p-3">
          <p className="text-xs font-medium text-gray-200">
            Quick deposit to trading account
          </p>
          <div className="flex gap-2">
            <input
              className="input flex-1 text-xs"
              placeholder="Amount"
              value={amount}
              inputMode="decimal"
              onChange={(e) => setAmount(e.target.value)}
            />
            <button
              type="button"
              className="btn-ghost text-xs"
              disabled={walletRaw === 0n || decimals == null}
              onClick={() => setAmount(formatUnits(walletRaw, decimals))}
            >
              Max
            </button>
            <select
              className="input w-28 shrink-0 text-xs"
              aria-label="Asset"
              value={asset}
              onChange={(e) =>
                setAsset(e.target.value === "base" ? "base" : "quote")
              }
            >
              <option value="base">{market.baseSymbol}</option>
              <option value="quote">{market.quoteSymbol}</option>
            </select>
          </div>
          {depositError && (
            <p className="text-xs text-ask break-all">{depositError}</p>
          )}
          <div className="flex gap-2 pt-1">
            <button
              type="button"
              className="btn-primary flex-1 text-xs"
              disabled={depositBusy || !amount.trim() || walletRaw === 0n}
              onClick={() => void handleDeposit()}
            >
              {depositBusy ? "Depositing…" : `Deposit ${symbol} & trade`}
            </button>
            <button
              type="button"
              className="btn-ghost text-xs"
              disabled={depositBusy}
              onClick={onClose}
            >
              Go to trade
            </button>
          </div>
        </div>
      </div>
    );
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-labelledby="trade-setup-modal-title"
      onClick={() => {
        if (!isBusy) onClose();
      }}
    >
      <div
        className="flex max-h-[88vh] w-full max-w-xl flex-col overflow-hidden rounded-xl border border-surface-3 bg-surface-1 shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Modal Header */}
        <div className="flex items-center justify-between border-b border-surface-3 px-5 py-3.5">
          <div className="flex items-center gap-2.5">
            <h2
              id="trade-setup-modal-title"
              className="text-sm font-semibold text-gray-100"
            >
              Get ready to trade
            </h2>
            {market && (
              <span className="rounded bg-surface-2 px-2 py-0.5 font-mono text-[11px] text-gray-400">
                {market.baseSymbol} / {market.quoteSymbol}
              </span>
            )}
          </div>
          <button
            type="button"
            className="rounded-md px-2 py-1 text-xs text-gray-400 hover:bg-surface-2 hover:text-gray-200 disabled:opacity-40"
            disabled={isBusy}
            onClick={onClose}
            aria-label="Close setup guide"
          >
            ✕
          </button>
        </div>

        {/* Stepper */}
        <div className="grid grid-cols-3 gap-2 border-b border-surface-3 bg-surface-0/40 px-5 py-2.5 text-[11px]">
          <StepPill
            num={1}
            label="Connect wallet"
            done={wallet.connected}
            active={phase === 1}
          />
          <StepPill
            num={2}
            label="Initialize account"
            done={wallet.connected && account.state === "ready"}
            active={phase === 2}
          />
          <StepPill
            num={3}
            label="Deposit & trade"
            done={false}
            active={phase === 3}
          />
        </div>

        {/* Body */}
        <div className="flex-1 overflow-y-auto p-5">
          {phase === 1 ? (
            <div className="space-y-4">
              <div className="space-y-1.5 text-center">
                <h3 className="text-base font-semibold text-gray-100">
                  Connect your wallet
                </h3>
                <p className="mx-auto max-w-md text-xs text-gray-400">
                  Connect your Phantom wallet to initialize your on-chain
                  trading account and place orders. This program runs on Solana
                  Devnet — please make sure your wallet is switched to Devnet.
                </p>
              </div>

              {wallet.error && (
                <p className="rounded-md bg-ask/10 px-3 py-2 text-center text-xs text-ask">
                  {wallet.error}
                </p>
              )}

              <div className="flex flex-col items-center gap-2">
                {wallet.hasPhantom ? (
                  <button
                    type="button"
                    className="btn-primary w-full max-w-xs"
                    disabled={wallet.connecting || wallet.restoring}
                    onClick={() => void wallet.connect()}
                  >
                    {wallet.connecting || wallet.restoring
                      ? "Connecting Phantom…"
                      : "Connect Phantom"}
                  </button>
                ) : (
                  <div className="flex w-full max-w-xs flex-col items-center gap-2">
                    <button type="button" className="btn-primary w-full" disabled>
                      Phantom wallet not detected
                    </button>
                    <a
                      href="https://phantom.app/"
                      target="_blank"
                      rel="noreferrer"
                      className="text-xs text-accent hover:underline"
                    >
                      Install Phantom wallet →
                    </a>
                  </div>
                )}
              </div>

              <div className="rounded-lg border border-surface-3 bg-surface-2/40 p-3.5 text-xs text-gray-400">
                <p className="font-medium text-gray-300">
                  What happens next after connecting:
                </p>
                <ol className="mt-2 list-inside list-decimal space-y-1 text-[11px] text-gray-400">
                  <li>Check & top up SOL for rent and transaction fees</li>
                  <li>Create Base & Quote token accounts (ATAs)</li>
                  <li>Claim test tokens from the faucet</li>
                  <li>Open your on-chain User Vault for this market</li>
                </ol>
              </div>
            </div>
          ) : !market ? (
            <div className="flex flex-col items-center justify-center gap-3 py-10 text-center">
              <p className="text-sm font-medium text-gray-200">
                {marketsCount === 0
                  ? "Loading markets…"
                  : "Select a trading pair"}
              </p>
              <p className="max-w-sm text-xs text-gray-500">
                A market pair is required to check and initialize your on-chain
                trading account.
              </p>
              <button
                type="button"
                className="btn-ghost text-xs"
                onClick={onReloadMarkets}
              >
                Reload markets
              </button>
            </div>
          ) : phase === 2 ? (
            <AccountSetup
              state={account.state}
              setup={account.setup}
              error={account.error}
              action={account.action}
              run={account.run}
              market={market}
              onRefresh={() =>
                void account.check({ silent: account.state === "missing" })
              }
              onSetupAll={() => void onSetupAll()}
            />
          ) : (
            renderPhase3()
          )}
        </div>
      </div>
    </div>
  );
}

function StepPill({
  num,
  label,
  done,
  active,
}: {
  num: number;
  label: string;
  done: boolean;
  active: boolean;
}) {
  return (
    <div
      className={`flex items-center gap-1.5 rounded-md px-2 py-1 ${
        done
          ? "text-bid"
          : active
            ? "bg-accent/10 font-medium text-accent"
            : "text-gray-500"
      }`}
    >
      <span
        className={`flex h-4 w-4 shrink-0 items-center justify-center rounded-full text-[10px] font-semibold ${
          done
            ? "bg-bid/20 text-bid"
            : active
              ? "bg-accent/20 text-accent"
              : "bg-surface-2 text-gray-500"
        }`}
      >
        {done ? "✓" : num}
      </span>
      <span className="truncate">{label}</span>
    </div>
  );
}
