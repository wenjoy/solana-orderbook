-- The helper provisions one wallet per run, so maker and taker can be filled incrementally.
alter table bot_wallets
  alter column maker_pubkey drop not null,
  alter column taker_pubkey drop not null;
