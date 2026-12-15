#!/bin/sh
set -eu

: "${QUOTE_MINT:?QUOTE_MINT is required}"
: "${BASE_MINT:?BASE_MINT is required}"
: "${ADMIN_WALLET:?ADMIN_WALLET is required}"
: "${RPC_URL:?RPC_URL is required}"

FEE_PAYER="${FEE_PAYER:-$HOME/.config/solana/id.json}"
MINT_AMOUNT="${MINT_AMOUNT:-10000}"

if [ ! -f "$FEE_PAYER" ]; then
	printf 'fee payer keypair not found: %s\n' "$FEE_PAYER" >&2
	exit 1
fi

FEE_PAYER_PUBKEY=$(solana address -k "$FEE_PAYER")

# spl-token mint requires the fee payer to hold the mint authority.
check_mint_authority() {
	authority=$(spl-token display "$1" -u "$RPC_URL" 2>/dev/null \
		| awk '/Mint authority/ {print $NF; exit}')
	if [ -n "$authority" ] && [ "$authority" != "$FEE_PAYER_PUBKEY" ]; then
		printf 'warning: mint authority of %s is %s, not the fee payer %s\n' \
			"$1" "$authority" "$FEE_PAYER_PUBKEY" >&2
	fi
}

# create-account is not idempotent; fall back to deriving the ATA when it exists.
ata_for() {
	mint=$1
	out=$(spl-token create-account "$mint" \
		--owner "$ADMIN_WALLET" \
		--fee-payer "$FEE_PAYER" \
		-u "$RPC_URL" 2>&1) || true

	addr=$(printf '%s\n' "$out" | awk '/Creating account/ {print $NF; exit}')

	if [ -z "$addr" ]; then
		addr=$(spl-token address --token "$mint" --owner "$ADMIN_WALLET" \
			--verbose -u "$RPC_URL" \
			| awk '/Associated token address/ {print $NF; exit}')
	fi

	if [ -z "$addr" ]; then
		printf 'failed to resolve ATA for %s\n%s\n' "$mint" "$out" >&2
		exit 1
	fi

	printf '%s\n' "$addr"
}

check_mint_authority "$QUOTE_MINT"
check_mint_authority "$BASE_MINT"

DEPLOYER_QUOTE_MINT_ATA=$(ata_for "$QUOTE_MINT")
DEPLOYER_BASE_MINT_ATA=$(ata_for "$BASE_MINT")

spl-token mint "$QUOTE_MINT" "$MINT_AMOUNT" "$DEPLOYER_QUOTE_MINT_ATA" \
	--fee-payer "$FEE_PAYER" -u "$RPC_URL"
spl-token mint "$BASE_MINT" "$MINT_AMOUNT" "$DEPLOYER_BASE_MINT_ATA" \
	--fee-payer "$FEE_PAYER" -u "$RPC_URL"

printf 'DEPLOYER_QUOTE_MINT_ATA=%s\n' "$DEPLOYER_QUOTE_MINT_ATA"
printf 'DEPLOYER_BASE_MINT_ATA=%s\n' "$DEPLOYER_BASE_MINT_ATA"


