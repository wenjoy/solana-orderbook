# Accounts helper

Creates and funds one bot wallet (maker or taker) per run.

## Workflow

1. Run `programs/scripts/prepare.sh`. It saves the latest market's base mint,
   quote mint, program ID and market PDA in the `markets` table.
2. Run `cargo run` from this directory once for each wallet. Each invocation
   creates (or reuses) exactly one wallet, funds it, initializes and deposits
   into its vault, then saves its public key into `bot_wallets`.
3. Run the bot with `cargo run` from the `bot` directory. It reads the market PDA
   and maker/taker public keys from PostgreSQL.

## Options

```
cargo run -- [maker|taker] [--role maker|taker] [--wallet <PUBKEY|KEYPAIR_JSON>] [--rpc-url <URL>]
```

- `--role maker|taker` (or bare `maker` / `taker`): which wallet slot to configure.
  If omitted, the helper fills the first empty role for the latest market
  (maker first, then taker). Use `--role` to replace an existing wallet.
- `--wallet <PUBKEY|KEYPAIR_JSON>`: reuse an existing wallet instead of generating
  a new one. Pass either a keypair JSON path, or a public key whose keypair file
  exists at `./<pubkey>.json` in the current directory.
- `--rpc-url <URL>` (or a bare `http(s)://...` argument): RPC endpoint.
  Defaults to `RPC_URL` or `http://127.0.0.1:8899`.

If the passed wallet already has an initialized vault for the latest market,
funding is skipped and only the database entry is updated.

## Environment variables

On startup the helper loads variables from a `.env` file via `dotenvy`
(searched in the current directory, then parent directories). Existing shell
environment variables take precedence over the file. Copy `env.example` to
`.env` to get started.

`DATABASE_URL` defaults to the local Docker database
`postgres://orderbook:123@127.0.0.1:6432/orderbook_markets` in both the helper and
bot. Set it explicitly for another environment.

The payer keypair defaults to `$HOME/.config/solana/id.json`; override it with
`SOLANA_PAYER_KEYPAIR`.
