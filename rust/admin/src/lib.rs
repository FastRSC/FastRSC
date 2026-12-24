//! `fastrsc.backbone.admin`: the internal admin API the website calls, and the operator's account tools.

#![forbid(unsafe_code)]

pub mod accounts;
#[cfg(feature = "cli")]
pub mod accounts_cli;
pub mod admin_api;
pub mod filter_words;
pub mod hosted_bots;
pub mod hosted_refused;
pub mod http;
pub mod ip_bans;
pub mod json;
pub mod launchers;
pub mod log_query;
pub mod login_history_reads;
pub mod operator;
pub mod order;
pub mod script_files;
pub mod staff_actor;
pub mod staff_auctions;
pub mod staff_edit_bell;
pub mod staff_edits;
pub mod staff_reads;
pub mod staff_rule_rows;
pub mod staff_view;
pub mod users;
#[cfg(feature = "cli")]
pub mod users_cli;
