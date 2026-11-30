use std::cell::RefCell;

use borsh::BorshDeserialize;
use orderbook_programs::{
    error::SettlementError,
    instruction::SettlementInstruction,
    process_instruction,
    state::{Market, UserVault, apply_settle},
};
use solana_program::{account_info::AccountInfo, program_error::ProgramError, pubkey::Pubkey};

#[test]
fn test_instruction_pack_unpack_all_variants() {
    let cases = vec![
        SettlementInstruction::InitializeMarket,
        SettlementInstruction::InitializeVault,
        SettlementInstruction::Deposit {
            amount: 1_000_000,
            is_base: true,
        },
        SettlementInstruction::Deposit {
            amount: 42,
            is_base: false,
        },
        SettlementInstruction::Withdraw {
            amount: 99,
            is_base: true,
        },
        SettlementInstruction::SettleTrade {
            price: 100,
            quantity: 5,
            taker_is_buy: true,
        },
        SettlementInstruction::SettleTrade {
            price: 1,
            quantity: 1,
            taker_is_buy: false,
        },
    ];

    for ix in cases {
        let data = ix.pack();
        let unpacked = SettlementInstruction::unpack(&data).unwrap();
        assert_eq!(unpacked, ix);
    }
}

#[test]
fn instruction_unpack_rejects_empty_and_unknown_tag() {
    assert!(SettlementInstruction::unpack(&[]).is_err());
    assert!(SettlementInstruction::unpack(&[255]).is_err());
    // Deposit 缺 is_base 字节
    assert!(SettlementInstruction::unpack(&[2, 1, 0, 0, 0, 0, 0, 0, 0]).is_err());
}

fn gen_pubkey(byte: u8) -> Pubkey {
    Pubkey::new_from_array([byte; 32])
}
fn make_market(authority: Pubkey, bump: u8) -> Market {
    Market {
        is_initialized: true,
        authority,
        base_mint: gen_pubkey(10),
        quote_mint: gen_pubkey(11),
        total_base_deposited: 0,
        total_quote_deposited: 0,
        bump,
    }
}

fn make_vault(owner: Pubkey, market: Pubkey, base: u64, quote: u64, bump: u8) -> UserVault {
    UserVault {
        is_initialized: true,
        owner,
        market,
        base_balance: base,
        quote_balance: quote,
        bump,
    }
}
/// 把状态写入缓冲区，构造可写 AccountInfo，调用 process_instruction
fn invoke_settle(
    program_id: &Pubkey,
    authority: &Pubkey,
    authority_is_signer: bool,
    market: &mut Market,
    maker: &mut UserVault,
    taker: &mut UserVault,
    price: u64,
    quantity: u64,
    taker_is_buy: bool,
) -> Result<(), ProgramError> {
    let mut market_data = borsh::to_vec(market).unwrap();
    let mut maker_data = borsh::to_vec(maker).unwrap();
    let mut taker_data = borsh::to_vec(taker).unwrap();

    let mut auth_lamports = 1_000_000u64;
    let mut market_lamports = 1_000_000u64;
    let mut maker_lamports = 1_000_000u64;
    let mut taker_lamports = 1_000_000u64;

    let market_key = gen_pubkey(20);
    let maker_key = gen_pubkey(21);
    let taker_key = gen_pubkey(22);

    let auth_info = AccountInfo::new(
        authority,
        authority_is_signer,
        false,
        &mut auth_lamports,
        &mut [],
        program_id,
        false,
    );
    let market_info = AccountInfo::new(
        &market_key,
        false,
        true,
        &mut market_lamports,
        &mut market_data,
        program_id,
        false,
    );
    let maker_info = AccountInfo::new(
        &maker_key,
        false,
        true,
        &mut maker_lamports,
        &mut maker_data,
        program_id,
        false,
    );
    let taker_info = AccountInfo::new(
        &taker_key,
        false,
        true,
        &mut taker_lamports,
        &mut taker_data,
        program_id,
        false,
    );

    let ix = SettlementInstruction::SettleTrade {
        price,
        quantity,
        taker_is_buy,
    };
    let data = ix.pack();
    let accounts = vec![auth_info, market_info, maker_info, taker_info];
    let result = process_instruction(program_id, &accounts, &data);

    match &result {
        Ok(_) => {
            *market = Market::try_from_slice(&market_data).unwrap();
            *maker = UserVault::try_from_slice(&maker_data).unwrap();
            *taker = UserVault::try_from_slice(&taker_data).unwrap();
        }
        Err(e) => {
            eprintln!("process_instruction err: {}", e);
        }
    }

    result
}
#[test]
fn settle_taker_buy_via_process_instruction() {
    let program_id = gen_pubkey(1);
    let authority = gen_pubkey(2);
    let mut market = make_market(authority, 255);
    let mut maker = make_vault(gen_pubkey(3), gen_pubkey(20), 100, 0, 254);
    let mut taker = make_vault(gen_pubkey(4), gen_pubkey(20), 0, 1000, 253);

    invoke_settle(
        &program_id,
        &authority,
        true,
        &mut market,
        &mut maker,
        &mut taker,
        10,
        5,
        true,
    )
    .unwrap();

    assert_eq!(taker.base_balance, 5);
    assert_eq!(taker.quote_balance, 950);
    assert_eq!(maker.base_balance, 95);
    assert_eq!(maker.quote_balance, 50);
}

#[test]
fn settle_taker_sell_via_process_instruction() {
    let program_id = gen_pubkey(1);
    let authority = gen_pubkey(2);
    let mut market = make_market(authority, 255);
    let mut maker = make_vault(gen_pubkey(3), gen_pubkey(20), 0, 500, 254);
    let mut taker = make_vault(gen_pubkey(4), gen_pubkey(20), 20, 0, 253);

    invoke_settle(
        &program_id,
        &authority,
        true,
        &mut market,
        &mut maker,
        &mut taker,
        10,
        5,
        false,
    )
    .unwrap();

    assert_eq!(taker.base_balance, 15);
    assert_eq!(taker.quote_balance, 50);
    assert_eq!(maker.base_balance, 5);
    assert_eq!(maker.quote_balance, 450);
}

// failed cases
#[test]
fn settle_fails_without_signer() {
    let program_id = gen_pubkey(1);
    let authority = gen_pubkey(2);
    let mut market = make_market(authority, 255);
    let mut maker = make_vault(gen_pubkey(3), gen_pubkey(20), 0, 500, 254);
    let mut taker = make_vault(gen_pubkey(4), gen_pubkey(20), 20, 0, 253);

    let err = invoke_settle(
        &program_id,
        &authority,
        false, // not signer
        &mut market,
        &mut maker,
        &mut taker,
        10,
        5,
        true,
    )
    .unwrap_err();

    assert_eq!(
        err,
        ProgramError::Custom(SettlementError::Unauthorized as u32)
    );
}
#[test]
fn settle_fails_wrong_authority() {
    let program_id = gen_pubkey(1);
    let authority = gen_pubkey(2);
    let fake_authority = gen_pubkey(99);
    let mut market = make_market(authority, 255);
    let mut maker = make_vault(gen_pubkey(3), gen_pubkey(20), 0, 500, 254);
    let mut taker = make_vault(gen_pubkey(4), gen_pubkey(20), 20, 0, 253);

    let err = invoke_settle(
        &program_id,
        &fake_authority,
        true,
        &mut market,
        &mut maker,
        &mut taker,
        10,
        5,
        true,
    )
    .unwrap_err();

    assert_eq!(
        err,
        ProgramError::Custom(SettlementError::Unauthorized as u32)
    );
}

#[test]
fn settle_fails_insufficient_taker_quote() {
    let program_id = gen_pubkey(1);
    let authority = gen_pubkey(2);
    let mut market = make_market(authority, 255);
    let mut maker = make_vault(gen_pubkey(3), gen_pubkey(20), 0, 500, 254);
    let mut taker = make_vault(gen_pubkey(4), gen_pubkey(20), 20, 45, 253);

    let err = invoke_settle(
        &program_id,
        &authority,
        true,
        &mut market,
        &mut maker,
        &mut taker,
        10,
        5,
        true,
    )
    .unwrap_err();

    assert_eq!(
        err,
        ProgramError::Custom(SettlementError::InsufficientBalance as u32)
    );
}

#[test]
fn settle_fails_zero_price_or_qty() {
    let program_id = gen_pubkey(1);
    let authority = gen_pubkey(2);
    let mut market = make_market(authority, 255);
    let mut maker = make_vault(gen_pubkey(3), gen_pubkey(20), 0, 500, 254);
    let mut taker = make_vault(gen_pubkey(4), gen_pubkey(20), 20, 45, 253);

    let err = invoke_settle(
        &program_id,
        &authority,
        true,
        &mut market,
        &mut maker,
        &mut taker,
        0,
        5,
        true,
    )
    .unwrap_err();

    assert_eq!(
        err,
        ProgramError::Custom(SettlementError::InvalidAmount as u32)
    );
}

//full path: deposit -> settle -> withdraw

#[test]
fn full_ledger_path_deposit_settle_withdraw() {
    let alice_owner = gen_pubkey(3);
    let bob_owner = gen_pubkey(4);
    let market_key = gen_pubkey(20);
    let authority = gen_pubkey(2);

    let mut alice = make_vault(alice_owner, market_key, 0, 0, 253);
    let mut bob = make_vault(bob_owner, market_key, 0, 0, 254);
    let mut market = make_market(authority, 255);

    // --- Step 1: 模拟 deposit（真实链上会先做 SPL transfer，再更新记账）---
    // Alice 存 1000 quote
    alice.quote_balance = alice.quote_balance.checked_add(1000).unwrap();
    market.total_quote_deposited = market.total_quote_deposited.checked_add(1000).unwrap();

    // Bob 存 50 base
    bob.base_balance = bob.base_balance.checked_add(50).unwrap();
    market.total_base_deposited = market.total_base_deposited.checked_add(50).unwrap();

    assert_eq!(alice.quote_balance, 1000);
    assert_eq!(bob.base_balance, 50);
    assert_eq!(market.total_quote_deposited, 1000);
    assert_eq!(market.total_base_deposited, 50);

    // --- Step 2: 链下撮合结果 ---
    // Alice (taker) 买 5 base @ 10 → 花费 50 quote
    let price = 10u64;
    let qty = 5u64;

    // --- Step 3: settle_trade via process_instruction ---
    let program_id = gen_pubkey(1);
    invoke_settle(
        &program_id,
        &authority,
        true,
        &mut market,
        &mut bob,   // maker
        &mut alice, // taker
        price,
        qty,
        true, // taker buys base
    )
    .unwrap();

    assert_eq!(alice.base_balance, 5);
    assert_eq!(alice.quote_balance, 950);
    assert_eq!(bob.base_balance, 45);
    assert_eq!(bob.quote_balance, 50);

    // market totals 不变（settle 只在用户间划转，不改变总存入量）
    assert_eq!(market.total_base_deposited, 50);
    assert_eq!(market.total_quote_deposited, 1000);

    // --- Step 4: 模拟 withdraw ---
    // Alice 提 5 base
    assert!(alice.base_balance >= 5);
    alice.base_balance -= 5;
    market.total_base_deposited -= 5;

    // Bob 提 50 quote
    assert!(bob.quote_balance >= 50);
    bob.quote_balance -= 50;
    market.total_quote_deposited -= 50;

    assert_eq!(alice.base_balance, 0);
    assert_eq!(alice.quote_balance, 950); // 剩余 quote 可继续交易或提走
    assert_eq!(bob.base_balance, 45);
    assert_eq!(bob.quote_balance, 0);
    assert_eq!(market.total_base_deposited, 45);
    assert_eq!(market.total_quote_deposited, 950);
}

/// 多笔连续结算（同一对 maker/taker）
#[test]
fn sequential_settles() {
    let program_id = gen_pubkey(1);
    let authority = gen_pubkey(2);
    let mut market = make_market(authority, 255);
    let mut maker = make_vault(gen_pubkey(3), gen_pubkey(20), 1000, 0, 254);
    let mut taker = make_vault(gen_pubkey(4), gen_pubkey(20), 0, 10_000, 253);

    // 三笔：买 10 @ 5, 买 20 @ 6, 卖 5 @ 7
    invoke_settle(
        &program_id,
        &authority,
        true,
        &mut market,
        &mut maker,
        &mut taker,
        5,
        10,
        true,
    )
    .unwrap();
    invoke_settle(
        &program_id,
        &authority,
        true,
        &mut market,
        &mut maker,
        &mut taker,
        6,
        20,
        true,
    )
    .unwrap();
    invoke_settle(
        &program_id,
        &authority,
        true,
        &mut market,
        &mut maker,
        &mut taker,
        7,
        5,
        false,
    )
    .unwrap();

    assert_eq!(maker.quote_balance, 135);
    assert_eq!(maker.base_balance, 975);
    assert_eq!(taker.base_balance, 25);
    assert_eq!(taker.quote_balance, 10_000 - 135);
}

// ---------------------------------------------------------------------------
// 5. 纯逻辑与 process 路径一致性
// ---------------------------------------------------------------------------

#[test]
fn apply_settle_matches_process_instruction() {
    let mut maker_a = make_vault(gen_pubkey(3), gen_pubkey(20), 80, 10, 254);
    let mut taker_a = make_vault(gen_pubkey(4), gen_pubkey(20), 5, 500, 253);

    let mut maker_b = maker_a.clone();
    let mut taker_b = taker_a.clone();

    // pure
    apply_settle(&mut maker_a, &mut taker_a, 12, 3, true).unwrap();

    // via process
    let program_id = gen_pubkey(1);
    let authority = gen_pubkey(2);
    let mut market = make_market(authority, 255);
    invoke_settle(
        &program_id,
        &authority,
        true,
        &mut market,
        &mut maker_b,
        &mut taker_b,
        12,
        3,
        true,
    )
    .unwrap();

    assert_eq!(maker_a, maker_b);
    assert_eq!(taker_a, taker_b);
}

// ---------------------------------------------------------------------------
// 6. Borsh 账户布局稳定性（链上反序列化依赖固定长度）
// ---------------------------------------------------------------------------

#[test]
fn account_layout_sizes_are_stable() {
    assert_eq!(Market::LEN, 114);
    assert_eq!(UserVault::LEN, 82);

    let m = make_market(gen_pubkey(1), 1);
    let bytes = borsh::to_vec(&m).unwrap();
    assert_eq!(bytes.len(), Market::LEN);

    let v = make_vault(gen_pubkey(2), gen_pubkey(3), 1, 2, 3);
    let bytes = borsh::to_vec(&v).unwrap();
    assert_eq!(bytes.len(), UserVault::LEN);
}
