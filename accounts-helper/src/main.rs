use std::env::args;

use solana_keypair::write_keypair_file;
use solana_signer::Signer;

// use spl-token to create ATA for mint
// mint token to the ATA
// invoke init vault of the program
// invote deposit of the program
// output wallet pubkey for bot using
fn generate_wallet() {
    let wallet = solana_keypair::Keypair::new();
    let pubkey = wallet.pubkey();

    println!("genrated pubkey {}", pubkey);
    write_keypair_file(&wallet, format!("./{}.json", pubkey)).expect("write wallet file failed");
}
fn main() {
    let mut args = args().skip(1);
    let base_mint = args
        .next()
        .expect("usage: accounts-helper <base_mint> <quote_mint>");
    let quote_mint = args
        .next()
        .expect("usage: accounts-helper <base_mint> <quote_mint>");

    generate_wallet();
    generate_wallet();
}
