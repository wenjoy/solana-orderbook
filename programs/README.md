# Orderbook Programs

A Solana settlement layer for an off-chain orderbook exchange. Matching happens off-chain; this program
custodies funds and applies the resulting trades on-chain, updating user balances atomically.

## Architecture

```
 Off-chain matcher / API
        │  SettleTrade(price, quantity, taker_is_buy)
        ▼
 ┌───────────────────────────────────────────────┐
 │  orderbook_programs                           │
 │                                               │
 │  InitializeMarket ──▶ Market PDA              │
 │  InitializeVault  ──▶ UserVault PDA           │
 │  Deposit          ──▶ SPL transfer (invoke)   │
 │  Withdraw         ──▶ invoke_signed (market)  │
 │  SettleTrade      ──▶ vault-to-vault ledger   │
 └───────────────────────────────────────────────┘
        │                          │
        ▼                          ▼
  SPL token vault ATAs      Market / UserVault
  (owned by Market PDA)     (Borsh state)
```

**PDAs**

| Account | Seeds |
| --- | --- |
| `Market` | `["market", base_mint, quote_mint]` |
| `UserVault` | `["user_vault", market, owner]` |

**Instructions** (`src/instruction.rs`, one-byte tag)

| Tag | Instruction | Accounts |
| --- | --- | --- |
| 0 | `InitializeMarket` | authority, market, base_mint, quote_mint, system |
| 1 | `InitializeVault` | owner, market, vault, system |
| 2 | `Deposit{amount,is_base}` | owner, market, vault, user ATA, vault ATA, token |
| 3 | `Withdraw{amount,is_base}` | owner, market, vault, user ATA, vault ATA, token |
| 4 | `SettleTrade{price,quantity,taker_is_buy}` | authority, market, maker vault, taker vault |

## Build & Test

```bash
cargo test                  # unit + integration tests
cargo build-sbf             # on-chain .so
```

`scripts/prepare.sh` deploys the program, creates mints and market vaults, and registers the market in
the backend database.

## Status

Early-stage. The matching engine is out of scope, and settlement trusts a market `authority` to submit
trade results; there is no per-trade signature from makers. Audit before use with real funds.
