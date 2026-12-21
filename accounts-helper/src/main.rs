use std::env::args;

use solana_client::rpc_client::RpcClient;
use solana_keypair::{Keypair, read_keypair_file, write_keypair_file};
use solana_pubkey::Pubkey;
use solana_signer::Signer;
use solana_transaction::{AccountMeta, Instruction, Transaction};
use spl_associated_token_account::{
    get_associated_token_address, instruction::create_associated_token_account_idempotent,
};
use spl_token::instruction::mint_to;
const PROGRAM_ID: Pubkey = Pubkey::from_str_const("7znWd5GLn6aeay12iovNZWtRC8yau6H5Ee87vDTe4zbz");

// invoke init vault of the program
// invote deposit of the program
// output wallet pubkey for bot using
fn generate_wallet() -> Keypair {
    let wallet = solana_keypair::Keypair::new();
    let pubkey = wallet.pubkey();

    println!("genrated pubkey {}", pubkey);
    write_keypair_file(&wallet, format!("./{}.json", pubkey)).expect("write wallet file failed");
    wallet
}

fn fund_wallet(rpc: &RpcClient, payer: &Keypair, wallet: &Pubkey, lamports: u64) {
    let ix = solana_system_interface::instruction::transfer(&payer.pubkey(), wallet, lamports);
    let blockhash = rpc.get_latest_blockhash().unwrap();
    let tx = Transaction::new_signed_with_payer(&[ix], Some(&payer.pubkey()), &[payer], blockhash);
    rpc.send_and_confirm_transaction(&tx).unwrap();
}

const AMOUNT: u64 = 1_000_000_000_000_000;

fn create_funded_ata(
    rpc: &RpcClient,
    mint: &Pubkey,
    wallet: &Pubkey,
    payer: &solana_keypair::Keypair,
) -> Pubkey {
    let token_program_id = &spl_token::id();
    let payer_pub = &payer.pubkey();
    let ata_pubkey = get_associated_token_address(wallet, mint);
    let ata_ix =
        create_associated_token_account_idempotent(payer_pub, wallet, mint, token_program_id);
    let mint_to_ix = mint_to(token_program_id, mint, &ata_pubkey, payer_pub, &[], AMOUNT).unwrap();

    let blockhash = rpc.get_latest_blockhash().unwrap();

    let mut tx = Transaction::new_with_payer(&[ata_ix, mint_to_ix], Some(payer_pub));
    tx.sign(&[payer], blockhash);
    rpc.send_and_confirm_transaction(&tx).unwrap();

    ata_pubkey
}

fn init_and_fund_vault(
    rpc: &RpcClient,
    payer: &Keypair,
    wallet: &Keypair,
    market: &Pubkey,
    vault: &Pubkey,
    user_token: &Pubkey,
    vault_token: &Pubkey,
    is_base: bool,
) {
    let system_program_id = solana_system_interface::program::ID;

    let accounts = vec![
        AccountMeta::new(wallet.pubkey(), true),
        AccountMeta::new(*market, false),
        AccountMeta::new(*vault, false),
        AccountMeta::new(system_program_id, false),
    ];
    let init_ix = Instruction {
        program_id: PROGRAM_ID,
        data: vec![1],
        accounts,
    };

    let token_program = spl_token::ID;
    let mut data = Vec::with_capacity(10);
    data.push(2);
    data.extend_from_slice(&AMOUNT.to_le_bytes());
    data.push(is_base as u8);

    let deposit_ix = Instruction {
        program_id: PROGRAM_ID,
        data,
        accounts: vec![
            AccountMeta::new(wallet.pubkey(), true),
            AccountMeta::new(*market, false),
            AccountMeta::new(*vault, false),
            AccountMeta::new(*user_token, false),
            AccountMeta::new(*vault_token, false),
            AccountMeta::new(token_program, false),
        ],
    };
    let recent_blockhash = rpc.get_latest_blockhash().unwrap();
    let tx = Transaction::new_signed_with_payer(
        &[init_ix, deposit_ix],
        Some(&payer.pubkey()),
        &[payer, wallet],
        recent_blockhash,
    );
    rpc.send_and_confirm_transaction(&tx).unwrap();
}
fn create_vault_ata(rpc: &RpcClient, payer: &Keypair, mint: &Pubkey, vault: &Pubkey) -> Pubkey {
    let ata = get_associated_token_address(vault, mint);
    let ix =
        create_associated_token_account_idempotent(&payer.pubkey(), vault, mint, &spl_token::id());
    let blockhash = rpc.get_latest_blockhash().unwrap();
    let tx = Transaction::new_signed_with_payer(&[ix], Some(&payer.pubkey()), &[payer], blockhash);
    rpc.send_and_confirm_transaction(&tx).unwrap();
    ata
}

fn main() {
    let mut args = args().skip(1);
    let base_mint = args
        .next()
        .expect("usage: accounts-helper <base_mint> <quote_mint>");
    let quote_mint = args
        .next()
        .expect("usage: accounts-helper <base_mint> <quote_mint>");
    let payer = read_keypair_file("/Users/wenjoy/.config/solana/id.json").unwrap();

    let url = args.next().unwrap_or("http://127.0.0.1:8899".to_string());
    let rpc = solana_client::rpc_client::RpcClient::new(url);

    let wallet1 = generate_wallet();
    let wallet2 = generate_wallet();
    let base_mint_pub = Pubkey::from_str_const(&base_mint);
    let quote_mint_pub = Pubkey::from_str_const(&quote_mint);

    let (market_pub, _) = Pubkey::find_program_address(
        &[b"market", base_mint_pub.as_ref(), quote_mint_pub.as_ref()],
        &PROGRAM_ID,
    );

    println!("market pub {market_pub}");

    let (vault1_pub, _) = Pubkey::find_program_address(
        &[
            b"user_vault",
            market_pub.as_ref(),
            wallet1.pubkey().as_ref(),
        ],
        &PROGRAM_ID,
    );
    let (vault2_pub, _) = Pubkey::find_program_address(
        &[
            b"user_vault",
            market_pub.as_ref(),
            wallet2.pubkey().as_ref(),
        ],
        &PROGRAM_ID,
    );

    const WALLET_FUND_LAMPORTS: u64 = 50_000_000; // 0.05 SOL, covers the 1,066,800 transfer + rent

    let wallet1_ata = create_funded_ata(&rpc, &base_mint_pub, &wallet1.pubkey(), &payer);
    let vault1_ata = create_vault_ata(&rpc, &payer, &base_mint_pub, &vault1_pub);
    fund_wallet(&rpc, &payer, &wallet1.pubkey(), WALLET_FUND_LAMPORTS);
    init_and_fund_vault(
        &rpc,
        &payer,
        &wallet1,
        &market_pub,
        &vault1_pub,
        &wallet1_ata,
        &vault1_ata,
        true,
    );
    println!(
        "create and fund vault {} for {}",
        vault1_pub,
        wallet1.pubkey()
    );

    let wallet2_ata = create_funded_ata(&rpc, &quote_mint_pub, &wallet2.pubkey(), &payer);
    let vault2_ata = create_vault_ata(&rpc, &payer, &quote_mint_pub, &vault2_pub);
    fund_wallet(&rpc, &payer, &wallet2.pubkey(), WALLET_FUND_LAMPORTS);
    init_and_fund_vault(
        &rpc,
        &payer,
        &wallet2,
        &market_pub,
        &vault2_pub,
        &wallet2_ata,
        &vault2_ata,
        false,
    );
    println!(
        "create and fund vault {} for {}",
        vault2_pub,
        wallet2.pubkey()
    );
}
