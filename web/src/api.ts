import { toMarketPair, type ApiMarket, type MarketPair } from "./markets";
import type {
  Candle,
  CandleInterval,
  Orderbook,
  PlaceOrderResponse,
  SettlementJob,
  Side,
  Trade,
} from "./types";

const BASE = import.meta.env.VITE_API_URL ?? "/api";

export type OnchainResult = {
  built: {
    name: string;
    program_id: string;
    ix_data_hex: string;
    accounts: { pubkey: string; is_signer: boolean; is_writable: boolean }[];
    pdas: Record<string, unknown>;
    required_signer: string;
  };
  submitted: boolean;
  signature: string | null;
  error: string | null;
};

async function json<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`${BASE}${path}`, {
    ...init,
    headers: {
      "Content-Type": "application/json",
      ...(init?.headers ?? {}),
    },
  });
  if (!res.ok) {
    let msg = res.statusText;
    try {
      const body = await res.json();
      msg = body.error ?? msg;
    } catch {
      /* ignore */
    }
    throw new Error(msg);
  }
  return res.json() as Promise<T>;
}

/** 水龙头每次领取的数量（人类单位） */
export const FAUCET_AMOUNTS = { base: 100, quote: 1000 } as const;

/**
 * 水龙头地址：默认走后端 /onchain/request_token_airdrop，
 * 需要指向别的服务时用 VITE_FAUCET_URL 覆盖。
 */
export function faucetUrl(): string {
  const override = (import.meta.env.VITE_FAUCET_URL as string | undefined)?.trim();
  return override || `${BASE}/onchain/request_token_airdrop`;
}

export type FaucetResult = {
  signature?: string | null;
};

/**
 * 请求水龙头发一次代币。
 * 后端契约（orderbook-engine::TokenAirdropRequest）：
 *   POST { destination: 钱包地址, amount: u64 最小单位, mint }
 * 每次只发一个 mint，base / quote 需要调用两次。
 */
export async function requestTokenAirdrop(body: {
  destination: string;
  amount: number;
  mint: string;
}): Promise<FaucetResult> {
  if (!Number.isSafeInteger(body.amount) || body.amount <= 0) {
    throw new Error(`Invalid airdrop amount: ${body.amount}`);
  }

  const res = await fetch(faucetUrl(), {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });

  const text = await res.text();
  let parsed: unknown = null;
  try {
    parsed = text ? JSON.parse(text) : null;
  } catch {
    /* 有些实现直接返回纯文本签名 */
  }

  if (!res.ok) {
    const msg =
      parsed && typeof parsed === "object" && "error" in parsed
        ? String((parsed as { error: unknown }).error)
        : text.trim() || res.statusText;
    throw new Error(msg || `Airdrop failed (${res.status})`);
  }

  if (parsed && typeof parsed === "object") {
    const out = parsed as Record<string, unknown>;
    const sig = out.signature ?? out.tx ?? out.transaction;
    return { signature: typeof sig === "string" ? sig : null };
  }
  return { signature: text.trim() || null };
}

export const api = {
  health: () => json<string>("/health").catch(() => "error"),

  orderbook: () => json<Orderbook>("/orderbook"),

  trades: () => json<{ trades: Trade[] }>("/trades").then((r) => r.trades),

  candles: (params: {
    market?: string;
    interval: CandleInterval;
    from?: number;
    to?: number;
    limit?: number;
  }) => {
    const sp = new URLSearchParams({ interval: params.interval });
    if (params.market) sp.set("market", params.market);
    if (params.from != null) sp.set("from", String(params.from));
    if (params.to != null) sp.set("to", String(params.to));
    if (params.limit != null) sp.set("limit", String(params.limit));
    return json<{ candles: Candle[] }>(`/candles?${sp}`).then((r) => r.candles);
  },

  markets: () =>
    json<ApiMarket[]>("/markets").then((rows) => rows.map(toMarketPair)),

  listOrders: (user?: string) => {
    const q = user ? `?user=${encodeURIComponent(user)}` : "";
    return json<
      {
        id: number;
        side: Side;
        price: number;
        quantity: number;
        remaining: number;
        user: string;
      }[]
    >(`/orders${q}`);
  },

  placeOrder: (body: {
    side: Side;
    price: number;
    quantity: number;
    user: string;
    market: string;
  }) =>
    json<PlaceOrderResponse>("/orders", {
      method: "POST",
      body: JSON.stringify(body),
    }),

  cancelOrder: (id: number) =>
    json<{ cancelled: boolean; order_id: number }>(`/orders/${id}`, {
      method: "DELETE",
    }),

  settlements: (limit = 50) =>
    json<SettlementJob[]>(`/settlements?limit=${limit}`),

  settlementConfig: () => json<Record<string, unknown>>("/settlement/config"),

  confirmSettlement: (id: number, signature: string, success = true) =>
    json<SettlementJob>(`/settlements/${id}/confirm`, {
      method: "POST",
      body: JSON.stringify({ signature, success }),
    }),

  // ----- on-chain program instructions -----
  onchainInstructions: () => json<Record<string, unknown>>("/onchain/instructions"),

  derivePdas: (q: {
    base_mint?: string;
    quote_mint?: string;
    owner?: string;
    market?: string;
  }) => {
    const sp = new URLSearchParams();
    Object.entries(q).forEach(([k, v]) => {
      if (v) sp.set(k, v);
    });
    return json<Record<string, unknown>>(`/onchain/derive?${sp}`);
  },

  initializeMarket: (body: {
    base_mint: string;
    quote_mint: string;
    authority?: string;
    submit?: boolean;
  }) =>
    json<OnchainResult>("/onchain/initialize-market", {
      method: "POST",
      body: JSON.stringify(body),
    }),

  initializeVault: (body: {
    owner: string;
    market?: string;
    submit?: boolean;
  }) =>
    json<OnchainResult>("/onchain/initialize-vault", {
      method: "POST",
      body: JSON.stringify(body),
    }),

  deposit: (body: {
    owner: string;
    amount: number;
    is_base: boolean;
    user_token: string;
    vault_token: string;
    market?: string;
    submit?: boolean;
  }) =>
    json<OnchainResult>("/onchain/deposit", {
      method: "POST",
      body: JSON.stringify(body),
    }),

  withdraw: (body: {
    owner: string;
    amount: number;
    is_base: boolean;
    user_token: string;
    vault_token: string;
    market?: string;
    submit?: boolean;
  }) =>
    json<OnchainResult>("/onchain/withdraw", {
      method: "POST",
      body: JSON.stringify(body),
    }),

  settleTrade: (body: {
    maker_user: string;
    taker_user: string;
    price: number;
    quantity: number;
    taker_is_buy: boolean;
    market?: string;
    authority?: string;
    submit?: boolean;
  }) =>
    json<OnchainResult>("/onchain/settle-trade", {
      method: "POST",
      body: JSON.stringify(body),
    }),
};

export function wsUrl(): string {
  if (import.meta.env.VITE_WS_URL) return import.meta.env.VITE_WS_URL as string;
  const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
  return `${proto}//${window.location.host}/ws`;
}

export function rpcUrl(): string {
  const raw = (import.meta.env.VITE_SOLANA_RPC as string | undefined)?.trim();
  if (!raw) {
    throw new Error(
      "VITE_SOLANA_RPC 未配置：推荐设置为 /rpc，由后端代理 RPC 请求，避免 api-key 下发到浏览器"
    );
  }
  // web3.js 需要绝对地址：相对路径按当前页面 origin 解析，交给 vite / nginx 代理。
  const url = raw.startsWith("/") ? `${window.location.origin}${raw}` : raw;
  if (import.meta.env.DEV && /[?&]api[-_]?key=/i.test(url)) {
    console.warn(
      "[rpc] VITE_SOLANA_RPC 里带有 api-key，会被打包进前端代码并公开泄露；请改用 /rpc 走后端代理。"
    );
  }
  return url;
}

