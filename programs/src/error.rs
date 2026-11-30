use solana_program::program_error::ProgramError;

#[derive(Debug)]
pub enum SettlementError {
    InvalidInstruction,
    InvalidAmount,
    InsufficientBalance,
    Unauthorized,
    InvalidAccountData,
    AlreadyInitialized,
    NotInitialized,
    InvalidMint,
    InvalidOwner,
    Overflow,
}

impl From<SettlementError> for ProgramError {
    fn from(e: SettlementError) -> Self {
        ProgramError::Custom(e as u32)
    }
}
