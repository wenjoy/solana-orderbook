use std::{env, error::Error, str::FromStr};

use solana_client::rpc_client::RpcClient;
use solana_keypair::{Keypair, read_keypair_file, write_keypair_file};
use solana_pubkey::Pubkey;
use solana_signer::Signer;
use solana_transaction::{AccountMeta, Instruction, Transaction};
use spl_associated_token_account::{
    get_associated_token_address, instruction::create_associated_token_account_idempotent,
};
use spl_token::instruction::mint_to;
use tokio_postgres::Client;

const DEFAULT_DATABASE_URL: &str = "postgres://orderbook:123@127.0.0.1:6432/orderbook_markets";

struct PreparedMarket {
    id: i64,
    program_id: Pubkey,
    market: Pubkey,
    base_mint: Pubkey,
    quote_mint: Pubkey,
}

async fn connect_database(database_url: &str) -> Result<Client, Box<dyn Error>> {
    let (client, connection) = tokio_postgres::connect(database_url, tokio_postgres::NoTls).await?;
    tokio::spawn(async move {
        if let Err(error) = connection.await {
            eprintln!("database connection error: {error}");
        }
    });
    Ok(client)
}

async fn load_prepared_market(client: &Client) -> Result<PreparedMarket, Box<dyn Error>> {
    let row = client
        .query_opt(
            "select id, base_mint, quote_mint, program_id, market_pda
             from markets order by id desc limit 1",
            &[],
        )
        .await?
        .ok_or("no market found in database; run programs/scripts/prepare.sh first")?;

    let program_id: Option<String> = row.try_get("program_id")?;
    let market_pda: Option<String> = row.try_get("market_pda")?;
    let program_id = program_id
        .filter(|value| !value.is_empty())
        .ok_or("latest market has no program_id; rerun programs/scripts/prepare.sh")?;
    let market_pda = market_pda
        .filter(|value| !value.is_empty())
        .ok_or("latest market has no market_pda; rerun programs/scripts/prepare.sh")?;
    let base_mint: String = row.try_get("base_mint")?;
    let quote_mint: String = row.try_get("quote_mint")?;

    Ok(PreparedMarket {
        id: row.try_get("id")?,
        program_id: Pubkey::from_str(&program_id)?,
        market: Pubkey::from_str(&market_pda)?,
        base_mint: Pubkey::from_str(&base_mint)?,
        quote_mint: Pubkey::from_str(&quote_mint)?,
    })
}

async fn save_bot_wallets(
    client: &Client,
    market_id: i64,
    market: &Pubkey,
    maker: &Pubkey,
    taker: &Pubkey,
) -> Result<(), Box<dyn Error>> {
    let market_pda = market.to_string();
    let maker = maker.to_string();
    let taker = taker.to_string();
    client
        .execute(
            "insert into bot_wallets (market_id, market_pda, maker_pubkey, taker_pubkey)
             values ($1, $2, $3, $4)
             on conflict (market_id) do update set
               market_pda = excluded.market_pda,
               maker_pubkey = excluded.maker_pubkey,
               taker_pubkey = excluded.taker_pubkey,
               updated_at = now()",
            &[&market_id, &market_pda, &maker, &taker],
        )
        .await?;
    Ok(())
}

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

fn deposit_instruction(
    program_id: &Pubkey,
    wallet: &Keypair,
    market: &Pubkey,
    vault: &Pubkey,
    user_token: &Pubkey,
    vault_token: &Pubkey,
    is_base: bool,
) -> Instruction {
    let mut data = Vec::with_capacity(10);
    data.push(2);
    data.extend_from_slice(&AMOUNT.to_le_bytes());
    data.push(is_base as u8);

    Instruction {
        program_id: *program_id,
        data,
        accounts: vec![
            AccountMeta::new(wallet.pubkey(), true),
            AccountMeta::new(*market, false),
            AccountMeta::new(*vault, false),
            AccountMeta::new(*user_token, false),
            AccountMeta::new(*vault_token, false),
            AccountMeta::new(spl_token::ID, false),
        ],
    }
}

fn init_and_fund_vault(
    rpc: &RpcClient,
    program_id: &Pubkey,
    payer: &Keypair,
    wallet: &Keypair,
    market: &Pubkey,
    vault: &Pubkey,
    user_base_token: &Pubkey,
    vault_base_token: &Pubkey,
    user_quote_token: &Pubkey,
    vault_quote_token: &Pubkey,
) {
    let system_program_id = solana_system_interface::program::ID;

    let accounts = vec![
        AccountMeta::new(wallet.pubkey(), true),
        AccountMeta::new(*market, false),
        AccountMeta::new(*vault, false),
        AccountMeta::new(system_program_id, false),
    ];
    let init_ix = Instruction {
        program_id: *program_id,
        data: vec![1],
        accounts,
    };
    let base_deposit_ix = deposit_instruction(
        program_id,
        wallet,
        market,
        vault,
        user_base_token,
        vault_base_token,
        true,
    );
    let quote_deposit_ix = deposit_instruction(
        program_id,
        wallet,
        market,
        vault,
        user_quote_token,
        vault_quote_token,
        false,
    );

    let recent_blockhash = rpc.get_latest_blockhash().unwrap();
    let tx = Transaction::new_signed_with_payer(
        &[init_ix, base_deposit_ix, quote_deposit_ix],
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

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let database_url =
        env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.to_string());
    let db = connect_database(&database_url).await?;
    let PreparedMarket {
        id: market_id,
        program_id,
        market: market_pub,
        base_mint: base_mint_pub,
        quote_mint: quote_mint_pub,
    } = load_prepared_market(&db).await?;

    let payer_path = env::var("SOLANA_PAYER_KEYPAIR").unwrap_or_else(|_| {
        let home = env::var("HOME").expect("HOME is required to locate the Solana payer keypair");
        format!("{home}/.config/solana/id.json")
    });
    let payer = read_keypair_file(payer_path).unwrap();

    let url = env::args()
        .nth(1)
        .or_else(|| env::var("RPC_URL").ok())
        .unwrap_or_else(|| "http://127.0.0.1:8899".to_string());
    let rpc = RpcClient::new(url);

    let wallet1 = generate_wallet();
    let wallet2 = generate_wallet();

    println!("market pub {market_pub}");

    let (vault1_pub, _) = Pubkey::find_program_address(
        &[
            b"user_vault",
            market_pub.as_ref(),
            wallet1.pubkey().as_ref(),
        ],
        &program_id,
    );
    let (vault2_pub, _) = Pubkey::find_program_address(
        &[
            b"user_vault",
            market_pub.as_ref(),
            wallet2.pubkey().as_ref(),
        ],
        &program_id,
    );

    const WALLET_FUND_LAMPORTS: u64 = 50_000_000; // 0.05 SOL, covers the 1,066,800 transfer + rent

    let wallet1_base_ata = create_funded_ata(&rpc, &base_mint_pub, &wallet1.pubkey(), &payer);
    let vault1_base_ata = create_vault_ata(&rpc, &payer, &base_mint_pub, &vault1_pub);
    let wallet1_quote_ata = create_funded_ata(&rpc, &quote_mint_pub, &wallet1.pubkey(), &payer);
    let vault1_quote_ata = create_vault_ata(&rpc, &payer, &quote_mint_pub, &vault1_pub);
    fund_wallet(&rpc, &payer, &wallet1.pubkey(), WALLET_FUND_LAMPORTS);
    init_and_fund_vault(
        &rpc,
        &program_id,
        &payer,
        &wallet1,
        &market_pub,
        &vault1_pub,
        &wallet1_base_ata,
        &vault1_base_ata,
        &wallet1_quote_ata,
        &vault1_quote_ata,
    );
    println!(
        "create and fund vault {} for {}",
        vault1_pub,
        wallet1.pubkey()
    );

    let wallet2_base_ata = create_funded_ata(&rpc, &base_mint_pub, &wallet2.pubkey(), &payer);
    let vault2_base_ata = create_vault_ata(&rpc, &payer, &base_mint_pub, &vault2_pub);
    let wallet2_quote_ata = create_funded_ata(&rpc, &quote_mint_pub, &wallet2.pubkey(), &payer);
    let vault2_quote_ata = create_vault_ata(&rpc, &payer, &quote_mint_pub, &vault2_pub);
    fund_wallet(&rpc, &payer, &wallet2.pubkey(), WALLET_FUND_LAMPORTS);
    init_and_fund_vault(
        &rpc,
        &program_id,
        &payer,
        &wallet2,
        &market_pub,
        &vault2_pub,
        &wallet2_base_ata,
        &vault2_base_ata,
        &wallet2_quote_ata,
        &vault2_quote_ata,
    );
    println!(
        "create and fund vault {} for {}",
        vault2_pub,
        wallet2.pubkey()
    );

    save_bot_wallets(
        &db,
        market_id,
        &market_pub,
        &wallet1.pubkey(),
        &wallet2.pubkey(),
    )
    .await?;
    println!(
        "saved maker {} and taker {} for market {market_pub}",
        wallet1.pubkey(),
        wallet2.pubkey()
    );
    Ok(())
}
