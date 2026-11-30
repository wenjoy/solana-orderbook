use crate::error::SettlementError;
use solana_program::program_error::ProgramError;

#[derive(PartialEq, Debug)]
pub enum SettlementInstruction {
    InitializeMarket,
    InitializeVault,
    Deposit {
        amount: u64,
        is_base: bool,
    },
    Withdraw {
        amount: u64,
        is_base: bool,
    },
    SettleTrade {
        price: u64,
        quantity: u64,
        taker_is_buy: bool,
    },
}
impl SettlementInstruction {
    pub fn unpack(input: &[u8]) -> Result<Self, ProgramError> {
        let (tag, rest) = input
            .split_first()
            .ok_or(SettlementError::InvalidInstruction)?;

        Ok(match tag {
            0 => Self::InitializeMarket,
            1 => Self::InitializeVault,
            2 => {
                let amount = rest
                    .get(..8)
                    .and_then(|s| s.try_into().ok())
                    .map(|a| u64::from_le_bytes(a))
                    .ok_or(SettlementError::InvalidInstruction)?;
                let is_base = rest.get(8).ok_or(SettlementError::InvalidInstruction)?;
                Self::Deposit {
                    amount,
                    is_base: *is_base != 0,
                }
            }
            3 => {
                let amount = rest
                    .get(..8)
                    .and_then(|s| s.try_into().ok())
                    .map(|a| u64::from_le_bytes(a))
                    .ok_or(SettlementError::InvalidInstruction)?;
                let is_base = rest.get(8).ok_or(SettlementError::InvalidInstruction)?;
                Self::Withdraw {
                    amount,
                    is_base: *is_base != 0,
                }
            }
            4 => {
                let price = rest
                    .get(..8)
                    .and_then(|s| s.try_into().ok())
                    .map(u64::from_le_bytes)
                    .ok_or(SettlementError::InvalidInstruction)?;
                let quantity = rest
                    .get(8..16)
                    .and_then(|s| s.try_into().ok())
                    .map(u64::from_le_bytes)
                    .ok_or(SettlementError::InvalidInstruction)?;
                let taker_is_buy = rest
                    .get(16)
                    .map(|s| *s != 0)
                    .ok_or(SettlementError::InvalidInstruction)?;
                Self::SettleTrade {
                    price,
                    quantity,
                    taker_is_buy,
                }
            }
            _ => return Err(SettlementError::InvalidInstruction.into()),
        })
    }

    pub fn pack(&self) -> Vec<u8> {
        match self {
            Self::InitializeMarket => vec![0],
            Self::InitializeVault => vec![1],
            Self::Deposit { amount, is_base } => {
                let mut data = vec![];
                data.push(2);
                data.extend(amount.to_le_bytes());
                data.push(u8::from(*is_base));
                data
            }
            Self::Withdraw { amount, is_base } => {
                let mut data = vec![];
                data.push(3);
                data.extend(amount.to_le_bytes());
                data.push(u8::from(*is_base));
                data
            }
            Self::SettleTrade {
                price,
                quantity,
                taker_is_buy,
            } => {
                let mut data = vec![];
                data.push(4);
                data.extend(price.to_le_bytes());
                data.extend(quantity.to_le_bytes());
                data.push(u8::from(*taker_is_buy));
                data
            }
        }
    }
}
