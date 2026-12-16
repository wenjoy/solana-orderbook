use std::env::args;

// create wallet
// use spl-token to create ATA for mint
// mint token to the ATA
// invoke init vault of the program
// invote deposit of the program
// output wallet pubkey for bot using
fn main() {
    let mut args = args().skip(1);
    let base_mint = args
        .next()
        .expect("usage: accounts-helper <base_mint> <quote_mint>");
    let quote_mint = args
        .next()
        .expect("usage: accounts-helper <base_mint> <quote_mint>");
}
