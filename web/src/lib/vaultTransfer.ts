import { PublicKey } from "@solana/web3.js";
import type { MarketPair } from "../markets";
import { getAssociatedTokenAddress } from "./chainStatus";
import {
  buildDeposit,
  buildWithdraw,
  deriveMarket,
  programId,
} from "./settlementIx";
import { signAndSendInstruction, type WalletSendResult } from "./walletSend";

/**
 * Build, simulate, sign and send a vault Deposit or Withdraw instruction.
 */
export async function executeVaultTransfer(params: {
  kind: "deposit" | "withdraw";
  wallet: string;
  market: MarketPair;
  amountRaw: bigint;
  isBase: boolean;
}): Promise<WalletSendResult> {
  const { kind, wallet, market, amountRaw, isBase } = params;
  const mint = isBase ? market.baseMint : market.quoteMint;
  const [marketPda] = deriveMarket(
    programId(),
    new PublicKey(market.baseMint),
    new PublicKey(market.quoteMint)
  );
  const mintPk = new PublicKey(mint);
  const ownerPk = new PublicKey(wallet);
  const userToken = getAssociatedTokenAddress(ownerPk, mintPk);
  // 托管 token 账户：owner = Market PDA
  const vaultToken = getAssociatedTokenAddress(marketPda, mintPk);

  const ixParams = {
    owner: ownerPk,
    market: marketPda,
    userToken,
    vaultToken,
    amount: amountRaw,
    isBase,
  };
  const built =
    kind === "deposit" ? buildDeposit(ixParams) : buildWithdraw(ixParams);
  return signAndSendInstruction(built.ix);
}
