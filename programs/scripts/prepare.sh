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
# cargo build-sbf
# PROGRAM_ID=$(solana program deploy \
#   -u "$RPC_URL" \
#   target/deploy/orderbook_programs.so | awk '/Program Id:/ {print $3}')
PROGRAM_ID="7znWd5GLn6aeay12iovNZWtRC8yau6H5Ee87vDTe4zbz"
echo "Program ID: $PROGRAM_ID"

echo "=== 2. Create Base Mint ==="
# BASE_MINT=$(spl-token create-token -u "$RPC_URL" | awk '/Creating token/ {print $3}')
# echo "Base Mint: $BASE_MINT"
BASE_MINT="7k84U6AaEnd6tcP1DS8U9wHS3JnmGWv1VzV6kk5LN4SZ"

echo "=== 3. Create Quote Mint ==="
# QUOTE_MINT=$(spl-token create-token -u "$RPC_URL" | awk '/Creating token/ {print $3}')
# echo "Quote Mint: $QUOTE_MINT"
QUOTE_MINT="FXqhxjxxdAyEfjCJgtn5pk7rgTJQZinBPkvfnCRgDV2M"

echo "=== 4. create market onchain ==="
MARKET_PDA=$("$DERIVE" market "$PROGRAM_ID" "$BASE_MINT" "$QUOTE_MINT")

$INIT_MARKET ~/.config/solana/id.json $MARKET_PDA $BASE_MINT $QUOTE_MINT $RPC_URL

echo "=== 5. Create makret Vault ATAs (PDAs as Owners) ==="
spl-token create-account "$QUOTE_MINT" --owner "$MARKET_PDA" --fee-payer ~/.config/solana/id.json -u "$RPC_URL" | awk '/Creating account/ {print $3}'
spl-token create-account "$BASE_MINT" --owner "$MARKET_PDA" --fee-payer ~/.config/solana/id.json -u "$RPC_URL" | awk '/Creating account/ {print $3}'

echo "=== 6. create and mint token to admin for faucet ==="
DEPLOYER_QUOTE_MINT_ATA=$(spl-token create-account "$QUOTE_MINT" --owner "$ADMIN_WALLET" --fee-payer ~/.config/solana/id.json -u "$RPC_URL" | awk '/Creating account/ {print $3}')
DEPLOYER_BASE_MINT_ATA=$(spl-token create-account "$BASE_MINT" --owner "$ADMIN_WALLET" --fee-payer ~/.config/solana/id.json -u "$RPC_URL" | awk '/Creating account/ {print $3}')
spl-token mint "$QUOTE_MINT" 10000 "$DEPLOYER_QUOTE_MINT_ATA" 
spl-token mint "$BASE_MINT" 10000 "$DEPLOYER_BASE_MINT_ATA" 

echo "=== 7. presist markets info ==="
docker exec -it orderbook psql -U orderbook -d orderbook_markets -c "INSERT INTO markets (symbol, base_symbol, quote_symbol, base_mint, quote_mint) values ('WENBI/MYUSD', 'WENBI', 'MYUSD', '$BASE_MINT', '$QUOTE_MINT') on conflict (symbol) do update set base_mint=excluded.base_mint,quote_mint=excluded.quote_mint"

echo "Setup completed successfully."
