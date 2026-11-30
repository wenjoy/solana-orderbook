use solana_program::pubkey::Pubkey;

use crate::error::SettlementError;

#[derive(borsh::BorshDeserialize, borsh::BorshSerialize, Debug)]
pub struct Market {
    pub is_initialized: bool,
    pub authority: Pubkey,
    pub base_mint: Pubkey,
    pub quote_mint: Pubkey,
    pub total_base_deposited: u64,
    pub total_quote_deposited: u64,
    pub bump: u8,
}
impl Market {
    pub const LEN: usize = 1 + 32 + 32 + 32 + 8 + 8 + 1; //114
    pub const SEED: &'static [u8] = b"market";
}

#[derive(Debug, Clone, PartialEq, borsh::BorshDeserialize, borsh::BorshSerialize)]
pub struct UserVault {
    pub is_initialized: bool,
    pub owner: Pubkey,
    pub market: Pubkey,
    pub base_balance: u64,
    pub quote_balance: u64,
    pub bump: u8,
}
impl UserVault {
    pub const LEN: usize = 1 + 32 + 32 + 8 + 8 + 1;
    pub const SEED: &'static [u8] = b"user_vault";
}

pub fn apply_settle(
    maker: &mut UserVault,
    taker: &mut UserVault,
    price: u64,
    quantity: u64,
    taker_is_buy: bool,
) -> Result<(), SettlementError> {
    if price == 0 || quantity == 0 {
        return Err(SettlementError::InvalidAmount);
    }
    let quote_amount = price
        .checked_mul(quantity)
        .ok_or(SettlementError::Overflow)?;

    if taker_is_buy {
        if taker.quote_balance < quote_amount {
            return Err(SettlementError::InsufficientBalance);
        }
        if maker.base_balance < quantity {
            return Err(SettlementError::InsufficientBalance);
        }
        taker.quote_balance = taker
            .quote_balance
            .checked_sub(quote_amount)
            .ok_or(SettlementError::Overflow)?;
        taker.base_balance = taker
            .base_balance
            .checked_add(quantity)
            .ok_or(SettlementError::Overflow)?;
        maker.base_balance = maker
            .base_balance
            .checked_sub(quantity)
            .ok_or(SettlementError::Overflow)?;
        maker.quote_balance = maker
            .quote_balance
            .checked_add(quote_amount)
            .ok_or(SettlementError::Overflow)?;
    } else {
        if taker.base_balance < quantity {
            return Err(SettlementError::InsufficientBalance);
        }
        if maker.quote_balance < quote_amount {
            return Err(SettlementError::InsufficientBalance);
        }
        taker.base_balance = taker
            .base_balance
            .checked_sub(quantity)
            .ok_or(SettlementError::Overflow)?;
        taker.quote_balance = taker
            .quote_balance
            .checked_add(quote_amount)
            .ok_or(SettlementError::Overflow)?;
        maker.quote_balance = maker
            .quote_balance
            .checked_sub(quote_amount)
            .ok_or(SettlementError::Overflow)?;
        maker.base_balance = maker
            .base_balance
            .checked_add(quantity)
            .ok_or(SettlementError::Overflow)?;
    }

    Ok(())
}
