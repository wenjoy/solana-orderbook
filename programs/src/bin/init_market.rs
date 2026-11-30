use std::{env, error::Error, fs, str::FromStr};

use solana_client::rpc_client::RpcClient;
use solana_program::{
    example_mocks::solana_sdk::system_program,
    instruction::{AccountMeta, Instruction},
    pubkey::Pubkey,
};
use solana_sdk::{signature::Keypair, signer::Signer, transaction::Transaction};

fn load_settle_keypair(path: &str) -> Result<Keypair, Box<dyn Error>> {
    let content = fs::read_to_string(path)?;
    let bytes: Vec<u8> = serde_json::from_str(&content)?;
    let keypair = Keypair::try_from(&bytes[..])?;
    Ok(keypair)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    //TODO: calculate from id json
    let program_id =
        Pubkey::from_str("7znWd5GLn6aeay12iovNZWtRC8yau6H5Ee87vDTe4zbz").expect("invalid pubkey");
    let authority_json_path = &args[1];
    let authority = load_settle_keypair(authority_json_path).expect("invalid keypair");
    let authority_pub = authority.pubkey();

    let market_pub_str = &args[2];
    let base_mint_pub_str = &args[3];
    let quote_mint_pub_str = &args[4];
    let market_pub = Pubkey::from_str(market_pub_str).expect("invalid market pub");
    let base_mint_pub = Pubkey::from_str(base_mint_pub_str).expect("invalid base_mint pub");
    let quote_mint_pub = Pubkey::from_str(quote_mint_pub_str).expect("invalid quote_mint pub");

    let rpc_url = &args[5];
    let client = RpcClient::new(rpc_url);

    let ix = Instruction {
        program_id,
        data: vec![0],
        accounts: vec![
            AccountMeta::new(authority_pub, true),
            AccountMeta::new(market_pub, false),
            AccountMeta::new(base_mint_pub, false),
            AccountMeta::new(quote_mint_pub, false),
            AccountMeta::new(system_program::id(), false),
        ],
    };

    let recent_blockhash = client
        .get_latest_blockhash()
        .expect("get block hash failed");
    let tx = Transaction::new_signed_with_payer(
        &[ix],
        Some(&authority_pub),
        &[authority],
        recent_blockhash,
    );
    match client.send_and_confirm_transaction(&tx) {
        Ok(sig) => println!("sig: {sig}"),
        Err(e) => {
            eprintln!("send tx error: {e}");
        }
    }
}
