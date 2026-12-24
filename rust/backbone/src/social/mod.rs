//! `fastrsc.backbone.social`: the deployment's socials across worlds: what the backbone's messages carry
//! ([`wire`]), and a world on its own's record of its clans ([`pg_clan_tables`]).

pub mod clan_store;
pub mod pg_clan_tables;
pub mod shared_backbone;
pub mod shared_clans;
pub mod wire;

pub use pg_clan_tables::PgClanTables;
