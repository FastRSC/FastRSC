//! The schema's migrations: the Java module's own files (`backbone/src/main/resources/fastrsc/backbone/db`), built
//! in from where they are, so the two servers migrate from one text.

/// The migrations, in order: each runs once; those a boot finds missing run in one transaction.
pub const MIGRATIONS: [&str; 46] = [
    "V1__schema",
    "V2__map_sessions",
    "V3__handovers_indexes",
    "V4__login_columns_tail",
    "V5__game_log_packed",
    "V6__login_history",
    "V7__staff_reads",
    "V8__game_log_party",
    "V9__website_sessions",
    "V10__filter_words",
    "V12__skill_xp_bigint",
    "V13__users",
    "V14__realm_new_character",
    "V15__login_tokens",
    "V16__online_limit",
    "V17__see_private",
    "V18__launcher",
    "V19__ip_sanction_list_for_good",
    "V20__realm_names",
    "V21__public_handles",
    "V22__character_list",
    "V23__identity_cleanup",
    "V24__operator_sessions",
    "V25__account_recovery",
    "V26__world_links",
    "V27__staff_sorts",
    "V28__staff_edits",
    "V29__staff_auction",
    "V30__session_per_realm",
    "V31__online_limit_per_realm",
    "V32__map_token_keys",
    "V33__view_as",
    "V34__map_control",
    "V35__hosted_tokens",
    "V36__hosted_memory",
    "V37__hosted_bots",
    "V38__hosted_migrations",
    "V39__hosted_bot_address",
    "V40__operator_session_label",
    "V41__hosted_owner_notify",
    "V42__hosted_bot_status",
    "V43__hosted_bot_updates",
    "V44__hosted_bot_idle",
    "V45__socials_versions",
    "V46__hosted_memory_kept",
    "V47__bus_partitions",
];

/// The text of the migration `name`.
pub fn script(name: &str) -> &'static str {
    match name {
        "V1__schema" => include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V1__schema.sql"),
        "V2__map_sessions" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V2__map_sessions.sql")
        }
        "V3__handovers_indexes" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V3__handovers_indexes.sql")
        }
        "V4__login_columns_tail" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V4__login_columns_tail.sql")
        }
        "V5__game_log_packed" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V5__game_log_packed.sql")
        }
        "V6__login_history" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V6__login_history.sql")
        }
        "V7__staff_reads" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V7__staff_reads.sql")
        }
        "V8__game_log_party" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V8__game_log_party.sql")
        }
        "V9__website_sessions" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V9__website_sessions.sql")
        }
        "V10__filter_words" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V10__filter_words.sql")
        }
        "V12__skill_xp_bigint" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V12__skill_xp_bigint.sql")
        }
        "V13__users" => include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V13__users.sql"),
        "V14__realm_new_character" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V14__realm_new_character.sql")
        }
        "V15__login_tokens" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V15__login_tokens.sql")
        }
        "V16__online_limit" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V16__online_limit.sql")
        }
        "V17__see_private" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V17__see_private.sql")
        }
        "V18__launcher" => include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V18__launcher.sql"),
        "V19__ip_sanction_list_for_good" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V19__ip_sanction_list_for_good.sql")
        }
        "V20__realm_names" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V20__realm_names.sql")
        }
        "V21__public_handles" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V21__public_handles.sql")
        }
        "V22__character_list" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V22__character_list.sql")
        }
        "V23__identity_cleanup" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V23__identity_cleanup.sql")
        }
        "V24__operator_sessions" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V24__operator_sessions.sql")
        }
        "V25__account_recovery" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V25__account_recovery.sql")
        }
        "V26__world_links" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V26__world_links.sql")
        }
        "V27__staff_sorts" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V27__staff_sorts.sql")
        }
        "V28__staff_edits" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V28__staff_edits.sql")
        }
        "V29__staff_auction" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V29__staff_auction.sql")
        }
        "V30__session_per_realm" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V30__session_per_realm.sql")
        }
        "V31__online_limit_per_realm" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V31__online_limit_per_realm.sql")
        }
        "V32__map_token_keys" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V32__map_token_keys.sql")
        }
        "V33__view_as" => include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V33__view_as.sql"),
        "V34__map_control" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V34__map_control.sql")
        }
        "V35__hosted_tokens" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V35__hosted_tokens.sql")
        }
        "V36__hosted_memory" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V36__hosted_memory.sql")
        }
        "V37__hosted_bots" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V37__hosted_bots.sql")
        }
        "V38__hosted_migrations" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V38__hosted_migrations.sql")
        }
        "V39__hosted_bot_address" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V39__hosted_bot_address.sql")
        }
        "V40__operator_session_label" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V40__operator_session_label.sql")
        }
        "V41__hosted_owner_notify" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V41__hosted_owner_notify.sql")
        }
        "V42__hosted_bot_status" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V42__hosted_bot_status.sql")
        }
        "V43__hosted_bot_updates" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V43__hosted_bot_updates.sql")
        }
        "V44__hosted_bot_idle" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V44__hosted_bot_idle.sql")
        }
        "V45__socials_versions" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V45__socials_versions.sql")
        }
        "V46__hosted_memory_kept" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V46__hosted_memory_kept.sql")
        }
        "V47__bus_partitions" => {
            include_str!("../../../backbone/src/main/resources/fastrsc/backbone/db/V47__bus_partitions.sql")
        }
        _ => panic!("migration {name} is not built in"),
    }
}

/// Every migration with its text, in order.
pub fn all() -> Vec<(&'static str, &'static str)> {
    MIGRATIONS.iter().map(|name| (*name, script(name))).collect()
}
