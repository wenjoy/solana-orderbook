use std::{
    env,
    path::{Path, PathBuf},
    str::FromStr,
};

use anyhow::Context;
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
const DEFAULT_RPC_URL: &str = "http://127.0.0.1:8899";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WalletRole {
    Maker,
    Taker,
}

impl WalletRole {
    fn as_str(self) -> &'static str {
        match self {
            WalletRole::Maker => "maker",
            WalletRole::Taker => "taker",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "maker" => Some(WalletRole::Maker),
            "taker" => Some(WalletRole::Taker),
            _ => None,
        }
    }
}

struct Cli {
    role: Option<WalletRole>,
    wallet: Option<String>,
    rpc_url: String,
}

fn print_usage() {
    eprintln!(
        "Usage: accounts-helper [maker|taker] [--role maker|taker] [--wallet <PUBKEY|KEYPAIR_JSON>] [--rpc-url <URL>]"
    );
    eprintln!();
    eprintln!("Creates and funds one wallet per run (or reuses the wallet passed with --wallet).");
    eprintln!(
        "Without --role, the first empty role for the latest market is used (maker, then taker)."
    );
}

fn parse_cli() -> Result<Cli, anyhow::Error> {
    let mut role = None;
    let mut wallet = None;
    let mut rpc_url = None;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_usage();
                std::process::exit(0);
            }
            "--role" => {
                let value = args
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("--role requires a value: maker or taker"))?;
                role =
                    Some(WalletRole::parse(&value).ok_or_else(|| {
                        anyhow::anyhow!("invalid role '{value}'; expected maker or taker")
                    })?);
            }
            "--wallet" => {
                let value = args
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("--wallet requires a public key or keypair JSON path"))?;
                wallet = Some(value);
            }
            "--rpc-url" => {
                let value = args.next().ok_or_else(|| anyhow::anyhow!("--rpc-url requires a value"))?;
                rpc_url = Some(value);
            }
            other if other.starts_with("--") => {
                anyhow::bail!("unknown argument '{other}'");
            }
            other if WalletRole::parse(other).is_some() && role.is_none() => {
                role = WalletRole::parse(other);
            }
            other if other.starts_with("http://") || other.starts_with("https://") => {
                rpc_url = Some(other.to_string());
            }
            other => {
                if wallet.is_some() {
                    anyhow::bail!("unexpected extra argument '{other}'");
                }
                wallet = Some(other.to_string());
            }
        }
    }

    let rpc_url = rpc_url
        .or_else(|| env::var("RPC_URL").ok())
        .unwrap_or_else(|| DEFAULT_RPC_URL.to_string());

    Ok(Cli {
        role,
        wallet,
        rpc_url,
    })
}

struct PreparedMarket {
    id: i64,
    program_id: Pubkey,
    market: Pubkey,
    base_mint: Pubkey,
    quote_mint: Pubkey,
}

async fn connect_database(database_url: &str) -> Result<Client, anyhow::Error> {
    let (client, connection) = tokio_postgres::connect(database_url, tokio_postgres::NoTls)
        .await
        .context("connect to database")?;
    tokio::spawn(async move {
        if let Err(error) = connection.await {
            eprintln!("database connection error: {error}");
        }
    });
    Ok(client)
}

async fn ensure_wallet_columns_nullable(client: &Client) -> Result<(), anyhow::Error> {
    client
        .batch_execute(
            "alter table bot_wallets
               alter column maker_pubkey drop not null,
               alter column taker_pubkey drop not null",
        )
        .await
        .context("make bot_wallets maker_pubkey/taker_pubkey nullable")?;
    Ok(())
}

async fn load_prepared_market(client: &Client) -> Result<PreparedMarket, anyhow::Error> {
    let row = client
        .query_opt(
            "select id, base_mint, quote_mint, program_id, market_pda
             from markets order by id desc limit 1",
            &[],
        )
        .await
        .context("query latest market from markets table")?
        .context("no market found in database; run programs/scripts/prepare.sh first")?;

    let program_id: Option<String> = row
        .try_get("program_id")
        .context("read program_id from latest market row")?;
    let market_pda: Option<String> = row
        .try_get("market_pda")
        .context("read market_pda from latest market row")?;
    let program_id = program_id
        .filter(|value| !value.is_empty())
        .context("latest market has no program_id; rerun programs/scripts/prepare.sh")?;
    let market_pda = market_pda
        .filter(|value| !value.is_empty())
        .context("latest market has no market_pda; rerun programs/scripts/prepare.sh")?;
    let base_mint: String = row
        .try_get("base_mint")
        .context("read base_mint from latest market row")?;
    let quote_mint: String = row
        .try_get("quote_mint")
        .context("read quote_mint from latest market row")?;

    Ok(PreparedMarket {
        id: row.try_get("id").context("read id from latest market row")?,
        program_id: Pubkey::from_str(&program_id)
            .with_context(|| format!("invalid program_id '{program_id}'"))?,
        market: Pubkey::from_str(&market_pda)
            .with_context(|| format!("invalid market_pda '{market_pda}'"))?,
        base_mint: Pubkey::from_str(&base_mint)
            .with_context(|| format!("invalid base_mint '{base_mint}'"))?,
        quote_mint: Pubkey::from_str(&quote_mint)
            .with_context(|| format!("invalid quote_mint '{quote_mint}'"))?,
    })
}

async fn resolve_role(
    client: &Client,
    market_id: i64,
    requested: Option<WalletRole>,
) -> Result<WalletRole, anyhow::Error> {
    if let Some(role) = requested {
        return Ok(role);
    }

    let existing = client
        .query_opt(
            "select maker_pubkey, taker_pubkey from bot_wallets where market_id = $1",
            &[&market_id],
        )
        .await
        .context("query bot_wallets for existing maker/taker")?;
    let (maker, taker): (Option<String>, Option<String>) = match existing {
        Some(row) => (
            row.try_get("maker_pubkey")
                .context("read maker_pubkey from bot_wallets")?,
            row.try_get("taker_pubkey")
                .context("read taker_pubkey from bot_wallets")?,
        ),
        None => (None, None),
    };

    if maker.is_none() {
        return Ok(WalletRole::Maker);
    }
    if taker.is_none() {
        return Ok(WalletRole::Taker);
    }

    anyhow::bail!(
        "maker ({}) and taker ({}) are already set for market {}; pass --role maker or --role taker to replace one",
        maker.unwrap_or_default(),
        taker.unwrap_or_default(),
        market_id
    )
}

async fn save_bot_wallet(
    client: &Client,
    market_id: i64,
    market: &Pubkey,
    role: WalletRole,
    wallet: &Pubkey,
) -> Result<(), anyhow::Error> {
    let market_pda = market.to_string();
    let wallet = wallet.to_string();

    match role {
        WalletRole::Maker => {
            client
                .execute(
                    "insert into bot_wallets (market_id, market_pda, maker_pubkey)
                     values ($1, $2, $3)
                     on conflict (market_id) do update set
                       market_pda = excluded.market_pda,
                       maker_pubkey = excluded.maker_pubkey,
                       updated_at = now()",
                    &[&market_id, &market_pda, &wallet],
                )
                .await
                .context("save maker wallet to bot_wallets")?;
        }
        WalletRole::Taker => {
            client
                .execute(
                    "insert into bot_wallets (market_id, market_pda, taker_pubkey)
                     values ($1, $2, $3)
                     on conflict (market_id) do update set
                       market_pda = excluded.market_pda,
                       taker_pubkey = excluded.taker_pubkey,
                       updated_at = now()",
                    &[&market_id, &market_pda, &wallet],
                )
                .await
                .context("save taker wallet to bot_wallets")?;
        }
    }
    Ok(())
}

// invoke init vault of the program
// invote deposit of the program
// output wallet pubkey for bot using
fn generate_wallet() -> Result<Keypair, anyhow::Error> {
    let wallet = solana_keypair::Keypair::new();
    let pubkey = wallet.pubkey();
    let path = format!("./{pubkey}.json");

    println!("generated pubkey {}", pubkey);
    write_keypair_file(&wallet, &path)
        .map_err(|error| anyhow::anyhow!("write keypair file {path}: {error}"))?;
    Ok(wallet)
}

fn load_or_generate_wallet(input: Option<&str>) -> Result<Keypair, anyhow::Error> {
    let Some(value) = input else {
        return generate_wallet();
    };

    let direct_path = Path::new(value);
    if direct_path.is_file() {
        return read_keypair_file(direct_path)
            .map_err(|error| anyhow::anyhow!("read keypair file {}: {error}", direct_path.display()));
    }

    let pubkey = Pubkey::from_str(value).context(format!(
        "wallet '{value}' is neither an existing keypair file nor a valid public key"
    ))?;
    let path = PathBuf::from(format!("./{pubkey}.json"));
    if !path.is_file() {
        anyhow::bail!(
            "no keypair file found for wallet {pubkey} at {}; pass the keypair JSON path with --wallet",
            path.display()
        );
    }

    let wallet = read_keypair_file(&path)
        .map_err(|error| anyhow::anyhow!("read keypair file {}: {error}", path.display()))?;
    if wallet.pubkey() != pubkey {
        anyhow::bail!(
            "keypair file {} belongs to {}, not {pubkey}",
            path.display(),
            wallet.pubkey()
        );
    }
    println!("loaded existing pubkey {}", wallet.pubkey());
    Ok(wallet)
}

fn fund_wallet(
    rpc: &RpcClient,
    payer: &Keypair,
    wallet: &Pubkey,
    lamports: u64,
) -> Result<(), anyhow::Error> {
    let ix = solana_system_interface::instruction::transfer(&payer.pubkey(), wallet, lamports);
    let blockhash = rpc
        .get_latest_blockhash()
        .context("get latest blockhash before funding wallet")?;
    let tx = Transaction::new_signed_with_payer(&[ix], Some(&payer.pubkey()), &[payer], blockhash);
    rpc.send_and_confirm_transaction(&tx)
        .with_context(|| format!("fund wallet {wallet} with {lamports} lamports"))?;
    Ok(())
}

const AMOUNT: u64 = 1_000_000_000_000_000;

fn create_funded_ata(
    rpc: &RpcClient,
    mint: &Pubkey,
    wallet: &Pubkey,
    payer: &solana_keypair::Keypair,
) -> Result<Pubkey, anyhow::Error> {
    let token_program_id = &spl_token::id();
    let payer_pub = &payer.pubkey();
    let ata_pubkey = get_associated_token_address(wallet, mint);
    let ata_ix =
        create_associated_token_account_idempotent(payer_pub, wallet, mint, token_program_id);
    let mint_to_ix = mint_to(token_program_id, mint, &ata_pubkey, payer_pub, &[], AMOUNT)
        .with_context(|| format!("build mint_to instruction for mint {mint}"))?;

    let blockhash = rpc
        .get_latest_blockhash()
        .context("get latest blockhash before creating funded ATA")?;

    let mut tx = Transaction::new_with_payer(&[ata_ix, mint_to_ix], Some(payer_pub));
    tx.sign(&[payer], blockhash);
    rpc.send_and_confirm_transaction(&tx)
        .with_context(|| format!("create and fund ATA {ata_pubkey} (mint {mint}) for {wallet}"))?;

    Ok(ata_pubkey)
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
) -> Result<(), anyhow::Error> {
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

    let recent_blockhash = rpc
        .get_latest_blockhash()
        .context("get latest blockhash before initializing vault")?;
    let tx = Transaction::new_signed_with_payer(
        &[init_ix, base_deposit_ix, quote_deposit_ix],
        Some(&payer.pubkey()),
        &[payer, wallet],
        recent_blockhash,
    );
    rpc.send_and_confirm_transaction(&tx)
        .with_context(|| format!("init and fund vault {vault} for wallet {}", wallet.pubkey()))?;
    Ok(())
}
fn create_vault_ata(
    rpc: &RpcClient,
    payer: &Keypair,
    mint: &Pubkey,
    vault: &Pubkey,
) -> Result<Pubkey, anyhow::Error> {
    let ata = get_associated_token_address(vault, mint);
    let ix =
        create_associated_token_account_idempotent(&payer.pubkey(), vault, mint, &spl_token::id());
    let blockhash = rpc
        .get_latest_blockhash()
        .context("get latest blockhash before creating vault ATA")?;
    let tx = Transaction::new_signed_with_payer(&[ix], Some(&payer.pubkey()), &[payer], blockhash);
    rpc.send_and_confirm_transaction(&tx)
        .with_context(|| format!("create vault ATA {ata} (mint {mint}) for vault {vault}"))?;
    Ok(ata)
}

fn is_vault_initialized(rpc: &RpcClient, vault: &Pubkey) -> bool {
    rpc.get_account(vault)
        .map(|account| account.data.first() == Some(&1))
        .unwrap_or(false)
}

#[tokio::main]
async fn main() -> Result<(), anyhow::Error> {
    dotenvy::dotenv().ok();
    let cli = parse_cli().context("parse command line arguments")?;

    let database_url =
        env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.to_string());
    let db = connect_database(&database_url).await?;
    ensure_wallet_columns_nullable(&db).await?;

    let PreparedMarket {
        id: market_id,
        program_id,
        market: market_pub,
        base_mint: base_mint_pub,
        quote_mint: quote_mint_pub,
    } = load_prepared_market(&db).await?;

    let role = resolve_role(&db, market_id, cli.role).await?;

    let payer_path = match env::var("SOLANA_PAYER_KEYPAIR") {
        Ok(path) => path,
        Err(_) => {
            let home = env::var("HOME")
                .context("HOME is required to locate the Solana payer keypair")?;
            format!("{home}/.config/solana/id.json")
        }
    };
    let payer = read_keypair_file(&payer_path)
        .map_err(|error| anyhow::anyhow!("read payer keypair {payer_path}: {error}"))?;

    let rpc = RpcClient::new(cli.rpc_url);

    let wallet = load_or_generate_wallet(cli.wallet.as_deref())
        .context("load or generate wallet")?;
    let wallet_pub = wallet.pubkey();

    println!("market pub {market_pub}");
    println!("configuring {} wallet {wallet_pub}", role.as_str());

    let (vault_pub, _) = Pubkey::find_program_address(
        &[b"user_vault", market_pub.as_ref(), wallet_pub.as_ref()],
        &program_id,
    );

    if is_vault_initialized(&rpc, &vault_pub) {
        println!("vault {vault_pub} already initialized for {wallet_pub}; skipping funding");
    } else {
        const WALLET_FUND_LAMPORTS: u64 = 50_000_000; // 0.05 SOL, covers the 1,066,800 transfer + rent

        let wallet_base_ata = create_funded_ata(&rpc, &base_mint_pub, &wallet_pub, &payer)
            .context("create base ATA for wallet")?;
        let vault_base_ata = create_vault_ata(&rpc, &payer, &base_mint_pub, &vault_pub)
            .context("create base ATA for vault")?;
        let wallet_quote_ata = create_funded_ata(&rpc, &quote_mint_pub, &wallet_pub, &payer)
            .context("create quote ATA for wallet")?;
        let vault_quote_ata = create_vault_ata(&rpc, &payer, &quote_mint_pub, &vault_pub)
            .context("create quote ATA for vault")?;
        fund_wallet(&rpc, &payer, &wallet_pub, WALLET_FUND_LAMPORTS)
            .context("fund new wallet with SOL")?;
        init_and_fund_vault(
            &rpc,
            &program_id,
            &payer,
            &wallet,
            &market_pub,
            &vault_pub,
            &wallet_base_ata,
            &vault_base_ata,
            &wallet_quote_ata,
            &vault_quote_ata,
        )
        .context("initialize and fund vault")?;
        println!("created and funded vault {vault_pub} for {wallet_pub}");
    }

    save_bot_wallet(&db, market_id, &market_pub, role, &wallet_pub)
        .await
        .context("save wallet to database")?;
    println!(
        "saved {} {} for market {market_pub}",
        role.as_str(),
        wallet_pub
    );
    Ok(())
}
