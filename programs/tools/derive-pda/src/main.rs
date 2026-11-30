use std::{
    env::{self},
    process,
    str::FromStr,
};

use solana_program::pubkey::Pubkey;

fn main() {
    let cmd_args: Vec<String> = env::args().collect();

    match cmd_args[1].as_str() {
        "market" if cmd_args.len() == 5 => {
            let program_id = Pubkey::from_str(&cmd_args[2]).unwrap();
            let base_mint = Pubkey::from_str(&cmd_args[3]).unwrap();
            let quote_mint = Pubkey::from_str(&cmd_args[4]).unwrap();

            let (pda, _) = Pubkey::find_program_address(
                &[b"market", base_mint.as_ref(), quote_mint.as_ref()],
                &program_id,
            );

            print!("{pda}");
        }
        "vault" if cmd_args.len() == 5 => {
            let program_id = Pubkey::from_str(&cmd_args[2]).unwrap();
            let market = Pubkey::from_str(&cmd_args[3]).unwrap();
            let owner = Pubkey::from_str(&cmd_args[4]).unwrap();

            let (pda, _) = Pubkey::find_program_address(
                &[b"user_vault", market.as_ref(), owner.as_ref()],
                &program_id,
            );

            print!("{pda}");
        }
        _ => {
            eprintln!("unexpected type, expect market or vault");
            process::exit(1);
        }
    }
}
