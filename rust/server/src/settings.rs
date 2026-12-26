//! The settings fastrsc reads besides upstream's `ServerConfig`, as far as the engine reads them: the reference's
//! lockstep keys, the test capability that gates them, and the respawn keys. The keys of the store, the logs, the
//! feed, the sleep words, the transports and the accounts are their own parts', and are not read
//! here.

use crate::not_built::Mode;
use fastrsc_world::config::{ConfSettings, ConfigException};

/// `respawn_population`'s default, 1,000: the recordings' rocks, ground items and NPC respawns at their worlds'
/// labelled populations fit it (U235, U242).
pub const JAGEX_RESPAWN_POPULATION: i32 = 1000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// `test_capability`: the lockstep driver, `boot_seed` and `clock_origin`, the digest and dump, the embedded API
    /// and the test commands. Off unless set.
    pub test_capability: bool,
    /// `lockstep`: ticks only when the host asks, and both clocks count its ticks.
    pub lockstep: bool,
    /// `digest`: under the test capability, the world keeps its digest of each tick and what feeds it (the drawn
    /// streams, the scenery ledger). True unless set; set, it needs the test capability.
    pub digest: bool,
    /// `npc_sleep`: an idle NPC far from every player sleeps. Off unless set; set, it needs the test capability.
    pub npc_sleep: bool,
    /// `boot_seed`: the streams' key, before the world loads; none for a secret key.
    pub boot_seed: Option<i64>,
    /// `clock_origin`: the wall time at tick 0, epoch ms; none for the host's clock, or in lockstep the boot's hour.
    pub clock_origin: Option<i64>,
    /// `duration_tick`, else the game tick (reference ServerConfiguration.java:503).
    pub duration_tick: i32,
    /// `not_built`: `stop` or `contain`. Unset, a world with the test capability stops and a live one contains.
    pub not_built: Mode,
    /// `rock_respawn_percent`: 1 or more, 100 unless set.
    pub rock_respawn_percent: i32,
    /// `respawn_population`: 0, or 2 or more.
    pub respawn_population: i32,
    /// `item_respawn_percent`: 1 or more, 100 unless set.
    pub item_respawn_percent: i32,
    /// `auto_create_accounts`: an unknown username gets an account at its first login, in group
    /// `auto_create_group_id` at (`auto_create_x`, `auto_create_y`) (reference ServerConfiguration.java:283-289); a
    /// test capability.
    pub auto_create: bool,
    pub auto_create_group: i32,
    pub auto_create_x: i32,
    pub auto_create_y: i32,
    /// `password_logins`: whether a login may open an account by its game password.
    pub password_logins: bool,
    /// `account_recovery`: whether accounts keep recovery questions and contact details.
    pub account_recovery: bool,
    /// `security_change_interval_seconds`: the fewest seconds of game time between two of a player's security
    /// changes of one kind.
    pub security_change_seconds: i32,
    /// `password_changes`: whether a player may change its game password in game.
    pub password_changes: bool,
    /// `game_logs`: the game log tables kept, by kind (`chat`, `private_messages`, `trades`, `staff`, `generic`,
    /// `live_feed`, `drops`, `reports`), `all` or `none`; all unless set.
    pub game_logs: Vec<crate::persist::game_log_row::Table>,
    /// The `staff_command_<name>`, `staff_item_<name>` and `staff_auction_delete` switches, every one on unless set
    /// ([`crate::staff::StaffCommands`]).
    pub staff_commands: crate::staff::StaffCommands,
    /// The `sleepword_` keys: how generated sleep words are made, checked and kept, upstream's unless set.
    pub sleepwords: crate::player::sleepword_settings::SleepwordSettings,
    /// `auction_max_listings`: the most auction house listings a seller may have at once, 0 for any number, as
    /// upstream, unless set (D-auction-bounds).
    pub auction_max_listings: i32,
    /// `auction_max_listings_per_item`: the most listings of one item id, noted or not, a seller may have at once,
    /// 0 for any number, as upstream, unless set (D-auction-bounds).
    pub auction_max_listings_per_item: i32,
    /// `token_joins_per_tick`: the token logins a tick admits, in hosted seats' joins,
    /// a deliberate deviation (design §2, D-bot-logins).
    pub token_joins_per_tick: i32,
    /// `sessions_per_character`: how many sessions one character may have on a world at once, a login of a
    /// character in the world here attaching while it has fewer; 1, upstream's one session, unless set.
    /// A deliberate deviation (design §2, D-attach).
    pub sessions_per_character: i32,
}

/// `token_joins_per_tick`'s default: the token logins (bot channels, hosted seats) a tick admits, counted in hosted
/// seats' joins, past `max_logins_per_server_per_tick`, which holds the password logins alone
/// (docs/bot-transport.md §5.1). A seat's join takes the game thread about 0.4 ms, so 160 are a tenth of a 640 ms
/// tick.
pub const TOKEN_JOINS_PER_TICK: i32 = 160;

fn number<T: std::str::FromStr>(v: &str) -> Result<T, ConfigException> {
    v.parse().map_err(|_| ConfigException::new(format!("For input string: \"{v}\"")))
}

/// `security_change_interval_seconds`' default: shorter than a player takes to type its passwords again after a
/// refusal; one bcrypt a second a player at most.
pub const SECURITY_CHANGE_SECONDS: i32 = 1;

impl Settings {
    pub fn read(raw: &ConfSettings, game_tick: i32) -> Result<Settings, ConfigException> {
        let test = bool(raw, "test_capability");
        let lockstep = bool(raw, "lockstep");
        let seed: Option<i64> = raw.get("boot_seed").map(number).transpose()?;
        let origin: Option<i64> = raw.get("clock_origin").map(number).transpose()?;
        let duration_tick: Option<i32> = raw.get("duration_tick").map(number).transpose()?;
        if !test && (lockstep || seed.is_some() || origin.is_some() || duration_tick.is_some()) {
            return Err(ConfigException::new(
                "lockstep, boot_seed, clock_origin and duration_tick need test_capability",
            ));
        }
        if !test && raw.get("digest").is_some() {
            return Err(ConfigException::new("digest needs test_capability"));
        }
        let digest = test && strict_bool(raw, "digest", true)?;
        if !test && raw.get("npc_sleep").is_some() {
            return Err(ConfigException::new("npc_sleep needs test_capability"));
        }
        let npc_sleep = strict_bool(raw, "npc_sleep", false)?;
        let auto_create = bool(raw, "auto_create_accounts");
        if auto_create && !test {
            return Err(ConfigException::new("auto_create_accounts needs test_capability"));
        }
        // The retired key is taken where it agrees with want_experience_cap, so a conf keeping it boots as before on
        // either server; one that disagrees would boot other than its operator meant (Settings.java:210-216).
        if let Some(retired) = text(raw, "uncapped_experience")
            && !retired.eq_ignore_ascii_case(&(!bool(raw, "want_experience_cap")).to_string())
        {
            return Err(ConfigException::new(
                "uncapped_experience is gone: a realm without want_experience_cap holds experience uncapped \
                 (D-uncapped-experience); take the line out, and set want_experience_cap: false where it was true",
            ));
        }
        let not_built = match text(raw, "not_built") {
            Some(v) => match v.to_ascii_lowercase().as_str() {
                "stop" => Mode::Stop,
                "contain" => Mode::Contain,
                _ => return Err(ConfigException::new(format!("not_built is stop or contain, not {v}"))),
            },
            None if test => Mode::Stop,
            None => Mode::Contain,
        };
        let rock_respawn_percent = integer(raw, "rock_respawn_percent", 100)?;
        if rock_respawn_percent < 1 {
            return Err(ConfigException::new(format!("rock_respawn_percent is 1 or more, not {rock_respawn_percent}")));
        }
        let respawn_population = integer(raw, "respawn_population", JAGEX_RESPAWN_POPULATION)?;
        if respawn_population < 0 || respawn_population == 1 {
            return Err(ConfigException::new(format!(
                "respawn_population is 0, or 2 or more, not {respawn_population}"
            )));
        }
        let item_respawn_percent = integer(raw, "item_respawn_percent", 100)?;
        if item_respawn_percent < 1 {
            return Err(ConfigException::new(format!("item_respawn_percent is 1 or more, not {item_respawn_percent}")));
        }
        let security_change_seconds = integer(raw, "security_change_interval_seconds", SECURITY_CHANGE_SECONDS)?;
        if security_change_seconds < 0 {
            return Err(ConfigException::new(format!(
                "security_change_interval_seconds is 0 or more, not {security_change_seconds}"
            )));
        }
        let auction_max_listings = integer(raw, "auction_max_listings", 0)?;
        if auction_max_listings < 0 {
            return Err(ConfigException::new(format!("auction_max_listings is 0 or more, not {auction_max_listings}")));
        }
        let auction_max_listings_per_item = integer(raw, "auction_max_listings_per_item", 0)?;
        if auction_max_listings_per_item < 0 {
            return Err(ConfigException::new(format!(
                "auction_max_listings_per_item is 0 or more, not {auction_max_listings_per_item}"
            )));
        }
        let token_joins_per_tick = integer(raw, "token_joins_per_tick", TOKEN_JOINS_PER_TICK)?;
        if token_joins_per_tick < 1 {
            return Err(ConfigException::new(format!("token_joins_per_tick is 1 or more, not {token_joins_per_tick}")));
        }
        let sessions_per_character = integer(raw, "sessions_per_character", 1)?;
        if sessions_per_character < 1 {
            return Err(ConfigException::new(format!(
                "sessions_per_character is 1 or more, not {sessions_per_character}"
            )));
        }
        Ok(Settings {
            test_capability: test,
            lockstep,
            digest,
            npc_sleep,
            boot_seed: seed,
            clock_origin: origin,
            duration_tick: duration_tick.unwrap_or(game_tick),
            not_built,
            rock_respawn_percent,
            respawn_population,
            item_respawn_percent,
            auto_create,
            auto_create_group: integer(raw, "auto_create_group_id", 1)?,
            auto_create_x: integer(raw, "auto_create_x", 122)?,
            auto_create_y: integer(raw, "auto_create_y", 647)?,
            password_logins: strict_bool(raw, "password_logins", true)?,
            account_recovery: strict_bool(raw, "account_recovery", true)?,
            security_change_seconds,
            password_changes: strict_bool(raw, "password_changes", true)?,
            game_logs: game_logs(text(raw, "game_logs").unwrap_or("all"))?,
            staff_commands: crate::staff::StaffCommands::read(raw)?,
            sleepwords: crate::player::sleepword_settings::SleepwordSettings::read(raw)?,
            auction_max_listings,
            auction_max_listings_per_item,
            token_joins_per_tick,
            sessions_per_character,
        })
    }
}

fn game_logs(value: &str) -> Result<Vec<crate::persist::game_log_row::Table>, ConfigException> {
    use crate::persist::game_log_row::Table;
    let mut kept: Vec<Table> = Vec::new();
    for kind in fastrsc_java::string::split(value, ',') {
        let k = fastrsc_java::string::to_lower_case(fastrsc_java::string::trim(kind));
        let tables = if k == "all" {
            Table::VALUES.to_vec()
        } else if k == "none" {
            Vec::new()
        } else {
            let tables = Table::of_kind(&k);
            if tables.is_empty() {
                return Err(ConfigException::new(format!(
                    "game_logs names chat, private_messages, trades, staff, generic, live_feed, drops, reports, all or \
                     none, not {}",
                    fastrsc_java::string::trim(kind)
                )));
            }
            tables
        };
        for t in tables {
            if !kept.contains(&t) {
                kept.push(t);
            }
        }
    }
    Ok(kept)
}

fn text<'a>(raw: &'a ConfSettings, key: &str) -> Option<&'a str> {
    raw.get(key).map(fastrsc_java::string::trim).filter(|v| !v.is_empty())
}

fn integer(raw: &ConfSettings, key: &str, otherwise: i32) -> Result<i32, ConfigException> {
    raw.get(key).map(number).transpose().map(|v| v.unwrap_or(otherwise))
}

/// `Boolean.parseBoolean`, false unless set.
fn bool(raw: &ConfSettings, key: &str) -> bool {
    raw.get(key).is_some_and(|v| v.eq_ignore_ascii_case("true"))
}

/// A key that is true or false, `otherwise` unless set: any other value refuses the boot.
fn strict_bool(raw: &ConfSettings, key: &str, otherwise: bool) -> Result<bool, ConfigException> {
    match text(raw, key) {
        None => Ok(otherwise),
        Some(v) => match v.to_ascii_lowercase().as_str() {
            "true" => Ok(true),
            "false" => Ok(false),
            lower => Err(ConfigException::new(format!("{key} is true or false, not {lower}"))),
        },
    }
}
