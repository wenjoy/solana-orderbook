alter table markets
  add column if not exists program_id text,
  add column if not exists market_pda text;

create table if not exists bot_wallets (
  market_id bigint primary key references markets(id) on delete cascade,
  market_pda text not null,
  maker_pubkey text not null unique,
  taker_pubkey text not null unique,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
