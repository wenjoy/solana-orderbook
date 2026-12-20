use borsh::{BorshDeserialize, BorshSerialize};
use solana_program::account_info::{AccountInfo, next_account_info};
use solana_program::entrypoint::ProgramResult;
use solana_program::msg;
use solana_program::program::{invoke, invoke_signed};
use solana_program::program_error::ProgramError;
use solana_program::pubkey::Pubkey;
use solana_program::rent::Rent;
use solana_program::sysvar::Sysvar;
use solana_system_interface::instruction::create_account;

use crate::error::SettlementError;
use crate::instruction::SettlementInstruction;
use crate::state::{Market, UserVault, apply_settle};
use spl_token_interface::instruction as token_instruction;

pub(crate) fn process(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8],
) -> ProgramResult {
    let ix = SettlementInstruction::unpack(instruction_data)?;

    match ix {
        SettlementInstruction::InitializeMarket => process_initialize_market(program_id, accounts),
        SettlementInstruction::InitializeVault => process_initialize_vault(program_id, accounts),
        SettlementInstruction::Deposit { amount, is_base } => {
            process_deposit(program_id, accounts, amount, is_base)
        }
        SettlementInstruction::Withdraw { amount, is_base } => {
            process_withdraw(program_id, accounts, amount, is_base)
        }
        SettlementInstruction::SettleTrade {
            price,
            quantity,
            taker_is_buy,
        } => process_settle_trade(program_id, accounts, price, quantity, taker_is_buy),
    }
}

fn process_initialize_market(program_id: &Pubkey, accounts: &[AccountInfo]) -> ProgramResult {
    let account_iter = &mut accounts.iter();
    let authority = next_account_info(account_iter)?;
    let market_info = next_account_info(account_iter)?;
    let base_mint = next_account_info(account_iter)?;
    let quote_mint = next_account_info(account_iter)?;
    let system_program = next_account_info(account_iter)?;

    if !authority.is_signer {
        return Err(SettlementError::Unauthorized.into());
    }

    let (market_pda, bump) = Pubkey::find_program_address(
        &[
            Market::SEED,
            base_mint.key.as_ref(),
            quote_mint.key.as_ref(),
        ],
        program_id,
    );

    if market_pda != *market_info.key {
        return Err(ProgramError::InvalidSeeds);
    }

    if !market_info.data_is_empty() {
        let existing = Market::try_from_slice(market_info.data.borrow().as_ref())?;
        if existing.is_initialized {
            return Err(SettlementError::AlreadyInitialized.into());
        }
    }
    let rent = Rent::get()?;
    let space = Market::LEN;
    let lamports = rent.minimum_balance(space);

    invoke_signed(
        &create_account(
            authority.key,
            market_info.key,
            lamports,
            space as u64,
            program_id,
        ),
        &[
            authority.clone(),
            market_info.clone(),
            system_program.clone(),
        ],
        &[&[
            Market::SEED,
            base_mint.key.as_ref(),
            quote_mint.key.as_ref(),
            &[bump],
        ]],
    )?;

    let market = Market {
        is_initialized: true,
        authority: *authority.key,
        base_mint: *base_mint.key,
        quote_mint: *quote_mint.key,
        total_base_deposited: 0,
        total_quote_deposited: 0,
        bump,
    };

    market.serialize(&mut *market_info.data.borrow_mut())?;

    msg!("Market initialized : {}", market_info.key);
    Ok(())
}

fn process_initialize_vault(program_id: &Pubkey, accounts: &[AccountInfo]) -> ProgramResult {
    let accounts_iter = &mut accounts.iter();
    let owner = next_account_info(accounts_iter)?;
    let market_info = next_account_info(accounts_iter)?;
    let vault_info = next_account_info(accounts_iter)?;
    let system_program = next_account_info(accounts_iter)?;

    if !owner.is_signer {
        return Err(SettlementError::Unauthorized.into());
    }

    let market_info_data = market_info.data.borrow();
    let market = Market::try_from_slice(&market_info_data)?;
    if !market.is_initialized {
        return Err(SettlementError::NotInitialized.into());
    }

    let (user_vault_pda, bump) = Pubkey::find_program_address(
        &[
            UserVault::SEED,
            market_info.key.as_ref(),
            owner.key.as_ref(),
        ],
        program_id,
    );
    if user_vault_pda != *vault_info.key {
        return Err(ProgramError::InvalidSeeds);
    }

    if !vault_info.data_is_empty() {
        let user_vault = UserVault::try_from_slice(&vault_info.data.borrow())?;
        if user_vault.is_initialized {
            return Err(SettlementError::AlreadyInitialized.into());
        }
    }

    let rent = Rent::get()?;
    let space = UserVault::LEN;
    let lamports = rent.minimum_balance(space);

    invoke_signed(
        &create_account(
            owner.key,
            &user_vault_pda,
            lamports,
            space as u64,
            program_id,
        ),
        &[owner.clone(), vault_info.clone(), system_program.clone()],
        &[&[
            UserVault::SEED,
            market_info.key.as_ref(),
            owner.key.as_ref(),
            &[bump],
        ]],
    )?;

    let vault = UserVault {
        is_initialized: true,
        owner: *owner.key,
        market: *market_info.key,
        base_balance: 0,
        quote_balance: 0,
        bump,
    };

    vault.serialize(&mut *vault_info.data.borrow_mut())?;
    msg!("UserVault initialized for {}", owner.key);
    Ok(())
}
fn process_deposit(
    _program_id: &Pubkey,
    accounts: &[AccountInfo],
    amount: u64,
    is_base: bool,
) -> ProgramResult {
    if amount == 0 {
        return Err(SettlementError::InvalidAmount.into());
    }
    let account_info_iter = &mut accounts.iter();
    let owner = next_account_info(account_info_iter)?;
    let market_info = next_account_info(account_info_iter)?;
    let vault_info = next_account_info(account_info_iter)?;
    let user_token = next_account_info(account_info_iter)?;
    let vault_token = next_account_info(account_info_iter)?;
    let token_program = next_account_info(account_info_iter)?;

    if !owner.is_signer {
        return Err(SettlementError::Unauthorized.into());
    }
    //TODO: validate vault address
    let mut market = Market::try_from_slice(&market_info.data.borrow())?;
    let mut vault = UserVault::try_from_slice(&vault_info.data.borrow())?;

    if !market.is_initialized || !vault.is_initialized {
        return Err(SettlementError::NotInitialized.into());
    }

    if vault.owner != *owner.key {
        return Err(SettlementError::InvalidOwner.into());
    }

    if vault.market != *market_info.key {
        return Err(SettlementError::InvalidAccountData.into());
    }

    invoke(
        &token_instruction::transfer(
            token_program.key,
            user_token.key,
            vault_token.key,
            owner.key,
            &[],
            amount,
        )?,
        &[
            user_token.clone(),
            vault_token.clone(),
            owner.clone(),
            token_program.clone(),
        ],
    )?;

    if is_base {
        vault.base_balance = vault
            .base_balance
            .checked_add(amount)
            .ok_or(SettlementError::Overflow)?;
        market.total_base_deposited = market
            .total_base_deposited
            .checked_add(amount)
            .ok_or(SettlementError::Overflow)?;
    } else {
        vault.quote_balance = vault
            .quote_balance
            .checked_add(amount)
            .ok_or(SettlementError::Overflow)?;
        market.total_quote_deposited = market
            .total_quote_deposited
            .checked_add(amount)
            .ok_or(SettlementError::Overflow)?;
    }

    market.serialize(&mut *market_info.data.borrow_mut())?;
    vault.serialize(&mut *vault_info.data.borrow_mut())?;

    msg!("deposited {}, is_base {}", amount, is_base);
    Ok(())
}
fn process_withdraw(
    _program_id: &Pubkey,
    accounts: &[AccountInfo],
    amount: u64,
    is_base: bool,
) -> ProgramResult {
    if amount == 0 {
        return Err(SettlementError::InvalidAmount.into());
    }

    let mut accounts_iter = accounts.iter();
    let owner = next_account_info(&mut accounts_iter)?;
    let market = next_account_info(&mut accounts_iter)?;
    let vault = next_account_info(&mut accounts_iter)?;
    let user_token = next_account_info(&mut accounts_iter)?;
    let vault_token = next_account_info(&mut accounts_iter)?;
    let token_program = next_account_info(&mut accounts_iter)?;

    if !owner.is_signer {
        return Err(SettlementError::Unauthorized.into());
    }

    let mut market_new = Market::try_from_slice(&market.data.borrow_mut())?;
    let mut vault_new = UserVault::try_from_slice(&vault.data.borrow_mut())?;

    if !market_new.is_initialized || !vault_new.is_initialized {
        return Err(SettlementError::NotInitialized.into());
    }

    if vault_new.owner != *owner.key {
        return Err(SettlementError::InvalidOwner.into());
    }

    if is_base {
        market_new.total_base_deposited = market_new
            .total_base_deposited
            .checked_sub(amount)
            .ok_or(SettlementError::Overflow)?;
        vault_new.base_balance = vault_new
            .base_balance
            .checked_sub(amount)
            .ok_or(SettlementError::Overflow)?;
    } else {
        market_new.total_quote_deposited = market_new
            .total_quote_deposited
            .checked_sub(amount)
            .ok_or(SettlementError::Overflow)?;
        vault_new.quote_balance = vault_new
            .quote_balance
            .checked_sub(amount)
            .ok_or(SettlementError::Overflow)?;
    }

    invoke_signed(
        &spl_token_interface::instruction::transfer(
            token_program.key,
            vault_token.key,
            user_token.key,
            market.key,
            &[],
            amount,
        )?,
        &[
            user_token.clone(),
            market.clone(),
            vault_token.clone(),
            token_program.clone(),
        ],
        &[&[
            b"market",
            market_new.base_mint.as_ref(),
            market_new.quote_mint.as_ref(),
            &[market_new.bump],
        ]],
    )?;
    market_new.serialize(&mut *market.data.borrow_mut())?;
    vault_new.serialize(&mut *vault.data.borrow_mut())?;

    msg!("withdraw {}, is_base {}", amount, is_base);
    Ok(())
}

fn process_settle_trade(
    _program_id: &Pubkey,
    accounts: &[AccountInfo],
    price: u64,
    quantity: u64,
    taker_is_buy: bool,
) -> ProgramResult {
    let account_info_iter = &mut accounts.iter();
    let authority = next_account_info(account_info_iter)?;
    let market_info = next_account_info(account_info_iter)?;
    let maker_vault_info = next_account_info(account_info_iter)?;
    let taker_vault_info = next_account_info(account_info_iter)?;

    if !authority.is_signer {
        return Err(SettlementError::Unauthorized.into());
    }

    let market = Market::try_from_slice(&market_info.data.borrow())?;
    if !market.is_initialized {
        return Err(SettlementError::NotInitialized.into());
    }

    if *authority.key != market.authority {
        return Err(SettlementError::Unauthorized.into());
    }

    let mut maker_vault = UserVault::try_from_slice(&maker_vault_info.data.borrow())?;
    let mut taker_vault = UserVault::try_from_slice(&taker_vault_info.data.borrow())?;

    if !maker_vault.is_initialized || !taker_vault.is_initialized {
        return Err(SettlementError::NotInitialized.into());
    }

    apply_settle(
        &mut maker_vault,
        &mut taker_vault,
        price,
        quantity,
        taker_is_buy,
    )?;

    //why check it here
    if maker_vault_info.key == taker_vault_info.key {
        return Err(SettlementError::InvalidOwner.into());
    }
    maker_vault.serialize(&mut *maker_vault_info.data.borrow_mut())?;
    // borsh will throw error here, drained error
    taker_vault.serialize(&mut *taker_vault_info.data.borrow_mut())?;

    msg!(
        "Settled: price={} qty={} taker_buy={}",
        price,
        quantity,
        taker_is_buy
    );
    Ok(())
}
