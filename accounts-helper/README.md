# Accounts helper

Creates and funds the maker/taker wallets used by the bot.

## Workflow

1. Run `programs/scripts/prepare.sh`. It saves the latest market's base mint,
   quote mint, program ID and market PDA in the `markets` table.
2. Run `cargo run` from this directory. No mint arguments are needed; the helper
   reads the latest prepared market from PostgreSQL.
3. After both wallets are funded and their vaults are initialized, the helper
   upserts their public keys into `bot_wallets`.
4. Run the bot with `cargo run` from the `bot` directory. It reads the market PDA
   and maker/taker public keys from PostgreSQL.

`DATABASE_URL` defaults to the local Docker database
`postgres://orderbook:123@127.0.0.1:6432/orderbook_markets` in both the helper and
bot. Set it explicitly for another environment.

The helper uses `http://127.0.0.1:8899` by default. Override the RPC endpoint with
`RPC_URL` or pass it as the sole optional argument. The payer keypair defaults to
`$HOME/.config/solana/id.json`; override it with `SOLANA_PAYER_KEYPAIR`.
