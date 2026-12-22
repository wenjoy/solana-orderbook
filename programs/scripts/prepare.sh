#!/usr/bin/env bash
set -euo pipefail

# Configuration
RPC_URL="$(solana config get json_rpc_url|awk '{print $3}')"
ADMIN_WALLET="$(solana address)"

# Build the tool once
cargo build --release -p derive-pda
DERIVE="./target/release/derive-pda"
cargo build --bins --features tools
INIT_MARKET="./target/debug/init-market"

echo "=== 1. Deploy Program ==="
cargo build-sbf
PROGRAM_ID=$(solana program deploy \
  -u "$RPC_URL" \
  target/deploy/orderbook_programs.so | awk '/Program Id:/ {print $3}')
echo "Program ID: $PROGRAM_ID"

echo "=== 2. Create Base Mint ==="
BASE_MINT=$(spl-token create-token -u "$RPC_URL" | awk '/Creating token/ {print $3}')
echo "Base Mint: $BASE_MINT"

echo "=== 3. Create Quote Mint ==="
QUOTE_MINT=$(spl-token create-token -u "$RPC_URL" | awk '/Creating token/ {print $3}')
echo "Quote Mint: $QUOTE_MINT"

echo "=== 4. create market onchain ==="
MARKET_PDA=$("$DERIVE" market "$PROGRAM_ID" "$BASE_MINT" "$QUOTE_MINT")

$INIT_MARKET ~/.config/solana/id.json $MARKET_PDA $BASE_MINT $QUOTE_MINT $RPC_URL

# TODO: remove this
echo "=== 5. Create makret Vault ATAs (PDAs as Owners) ==="
spl-token create-account "$QUOTE_MINT" --owner "$MARKET_PDA" --fee-payer ~/.config/solana/id.json -u "$RPC_URL" | awk '/Creating account/ {print $3}'
spl-token create-account "$BASE_MINT" --owner "$MARKET_PDA" --fee-payer ~/.config/solana/id.json -u "$RPC_URL" | awk '/Creating account/ {print $3}'

# no need this, should extract as more convenient tool
# echo "=== 6. create and mint token to admin for faucet ==="
# DEPLOYER_QUOTE_MINT_ATA=$(spl-token create-account "$QUOTE_MINT" --owner "$ADMIN_WALLET" --fee-payer ~/.config/solana/id.json -u "$RPC_URL" | awk '/Creating account/ {print $3}')
# DEPLOYER_BASE_MINT_ATA=$(spl-token create-account "$BASE_MINT" --owner "$ADMIN_WALLET" --fee-payer ~/.config/solana/id.json -u "$RPC_URL" | awk '/Creating account/ {print $3}')
# spl-token mint "$QUOTE_MINT" 1000000 "$DEPLOYER_QUOTE_MINT_ATA" 
# spl-token mint "$BASE_MINT" 1000000 "$DEPLOYER_BASE_MINT_ATA" 

echo "=== 7. persist markets info ==="
MIGRATION="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../server/migrations/0002_bot_wallets.sql"
docker exec -i orderbook psql -U orderbook -d orderbook_markets < "$MIGRATION"
docker exec -i orderbook psql -U orderbook -d orderbook_markets -c "INSERT INTO markets (symbol, base_symbol, quote_symbol, base_mint, quote_mint, program_id, market_pda) values ('WENBI/MYUSD', 'WENBI', 'MYUSD', '$BASE_MINT', '$QUOTE_MINT', '$PROGRAM_ID', '$MARKET_PDA') on conflict (symbol) do update set base_symbol=excluded.base_symbol,quote_symbol=excluded.quote_symbol,base_mint=excluded.base_mint,quote_mint=excluded.quote_mint,program_id=excluded.program_id,market_pda=excluded.market_pda"

echo "Setup completed successfully."
