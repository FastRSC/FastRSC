//! `fastrsc.server.staff.StaffRules`: what each staff group may see and do outside the game's own rank checks: a
//! capability's least group, read along upstream's staff chain, Owner above Admin above Super Moderator above
//! Moderator above Player Moderator (`isAdmin`, `isSuperMod`, `isMod` and `isPlayerMod`, Player.java:1990-2008). The
//! chain is not the groups' numbers: Developer (5), Event (7), Tester (9) and User (10) are on no step of it and
//! hold no capability, as none of those four tests is true for them.
//!
//! The defaults are upstream's split; a deployment moves a capability's least group with a `staff_rules` row, which
//! the admin module and every world read alike, so the website and the game agree.

use crate::fault::Fault;

pub const OWNER: i32 = 0;
pub const ADMIN: i32 = 1;
pub const SUPER_MOD: i32 = 2;
pub const MOD: i32 = 3;
pub const DEV: i32 = 5;
pub const EVENT: i32 = 7;
pub const PLAYER_MOD: i32 = 8;
pub const TESTER: i32 = 9;
pub const USER: i32 = 10;

/// The staff chain, senior first: the groups a least group may name.
const CHAIN: [i32; 5] = [OWNER, ADMIN, SUPER_MOD, MOD, PLAYER_MOD];

macro_rules! capabilities {
    ($($(#[$doc:meta])* $name:ident = $key:literal, $min:expr;)*) => {
        /// A capability, with its default least group.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Capability {
            $($(#[$doc])* $name,)*
        }

        impl Capability {
            pub const VALUES: &'static [Capability] = &[$(Capability::$name,)*];

            /// Its `staff_rules.capability`: the name in lower case.
            pub fn key(self) -> &'static str {
                match self {
                    $(Capability::$name => $key,)*
                }
            }

            fn default_min(self) -> i32 {
                match self {
                    $(Capability::$name => $min,)*
                }
            }
        }
    };
}

capabilities! {
    /// Names and former names looked up.
    Search = "search", PLAYER_MOD;
    /// An account's rank, ban and mute ends, creation, former names, imports and characters.
    Account = "account", PLAYER_MOD;
    /// An account's staff rows: its sanctions and account changes.
    History = "history", PLAYER_MOD;
    /// The abuse reports and their evidence.
    Reports = "reports", PLAYER_MOD;
    /// The worlds' state.
    Worlds = "worlds", PLAYER_MOD;
    /// The public lines of the game log: chat, global chat and the live feed.
    LogsChat = "logs_chat", PLAYER_MOD;
    /// The staff member's own staff rows.
    AuditOwn = "audit_own", PLAYER_MOD;
    /// A stored character: inventory, bank, equipment, skills, quests, tile.
    Character = "character", MOD;
    /// The chat filter's word lists, read and changed, as the word commands change them, which are Moderator's
    /// (Moderator.java:50, :126-141).
    ManageFilter = "manage_filter", MOD;
    /// The game log's trades, generic lines and drops.
    LogsPlay = "logs_play", MOD;
    /// An account's login history.
    Sessions = "sessions", MOD;
    /// Every address (creation, last login, trades', sessions', staff rows', a staff command's answer) and every
    /// private message: one threshold, the game's and the website's.
    SeePrivate = "see_private", ADMIN;
    /// Every staff member's staff rows.
    AuditAll = "audit_all", ADMIN;
    /// Users: found by their provider logins and accounts, their logins linked and unlinked, their game password
    /// set, their online limit; the website's alone.
    Users = "users", ADMIN;
    /// The website as a user below the staff member signs in to it, in a tab of its own (View as): the website's
    /// alone, as no game command does it.
    ViewAs = "view_as", ADMIN;
    /// A user's rank changed on the website, as `::setgroup` changes a player's, which is Admin's
    /// (Event.java:1004-1007).
    ManageRanks = "manage_ranks", ADMIN;
    /// A user banned or unbanned on the website, as `::ban` bans a player, which is Moderator's
    /// (Moderator.java:49-51).
    Ban = "ban", MOD;
    /// A user muted or unmuted on the website, as `::mute` and `::gmute` mute a player, which are Player
    /// Moderator's (PlayerModerator.java:39-41).
    Mute = "mute", PLAYER_MOD;
    /// A user's characters online kicked on the website, as `::kick` kicks a player, which is Moderator's
    /// (Moderator.java:49-51, :76).
    Kick = "kick", MOD;
    /// The users related to one by address banned or unbanned on the website, as `::banall` and `::unbanall` ban
    /// the players related to one, which are Super Moderator's (SuperModerator.java:36-38, :62-65).
    BanRelated = "ban_related", SUPER_MOD;
    /// The IP bans and IP mutes read and changed on the website, as `::viewipbans`, `::ipban`, `::viewipmutes` and
    /// `::ipmute` read and change them, which are Super Moderator's (SuperModerator.java:36-38, :60-75).
    IpSanctions = "ip_sanctions", SUPER_MOD;
    /// A character's items removed, an amount lowered, moved between its inventory and bank, put on, taken off, or
    /// dropped, on the website, as `::ritem`, `::rbitem` and `::wipeinventory` remove them, which are Admin's
    /// (Admins.java:86-88).
    EditItems = "edit_items", ADMIN;
    /// An item put on a character on the website past its quest requirements, which the game's own wield refuses:
    /// a capability of its own beside `edit_items`, as Admin's by default.
    ForceEquip = "force_equip", ADMIN;
    /// Items made in a character's inventory or bank on the website, as `::item` and `::bankitem` make them
    /// (Admins.java:86-88): a capability of its own, so a deployment can raise it above removing items.
    SpawnItems = "spawn_items", ADMIN;
    /// A character's levels set on the website, as `::setstat` and `::setcurstat` set another player's, which is
    /// Admin's (Admins.java:86-88, Event.java:1166-1169).
    EditStats = "edit_stats", ADMIN;
    /// A character moved on the website, as `::teleport` moves another player (Event.java:124-126).
    EditLocation = "edit_location", MOD;
    /// A character's fatigue set on the website, as `::fatigue` sets it, which is Moderator's
    /// (Moderator.java:49-51).
    EditFatigue = "edit_fatigue", MOD;
    /// A character's quest stages set on the website, as `::setquest` sets them, which is Super Moderator's
    /// (SuperModerator.java:37-39).
    EditQuests = "edit_quests", SUPER_MOD;
    /// A character's cache keys set or removed on the website, as `::setcache` and `::deletecache` do, which are
    /// Super Moderator's (SuperModerator.java:37-39).
    EditCache = "edit_cache", SUPER_MOD;
    /// A listing of the auction house deleted on the website, as the in-game "[Staff] Delete Item" deletes one,
    /// which is a moderator's (`isMod`, ModeratorDeleteAuctionTask.java:28).
    Auction = "auction", MOD;
}

impl Capability {
    /// The capability a `staff_rules` row names.
    pub fn of_key(key: &str) -> Result<Capability, Fault> {
        Capability::VALUES
            .iter()
            .copied()
            .find(|c| c.key() == key)
            .ok_or_else(|| Fault::illegal_argument(format!("no staff capability is named {key}")))
    }

    /// Its place among the capabilities.
    pub fn ordinal(self) -> usize {
        self as usize
    }
}

/// Each capability's least group, by [`Capability::ordinal`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StaffRules {
    min: Vec<i32>,
}

impl Default for StaffRules {
    /// Upstream's split (`StaffRules.DEFAULT`).
    fn default() -> StaffRules {
        StaffRules { min: Capability::VALUES.iter().map(|c| c.default_min()).collect() }
    }
}

impl StaffRules {
    /// The defaults with `min_groups`' least groups in their place; a group off the staff chain is refused, the
    /// first by the capabilities' order.
    pub fn with(min_groups: &[(Capability, i32)]) -> Result<StaffRules, Fault> {
        let mut min = Vec::with_capacity(Capability::VALUES.len());
        for c in Capability::VALUES {
            // A capability named twice holds its last group, as a map's put.
            let g = min_groups.iter().rev().find(|(named, _)| named == c).map_or(c.default_min(), |(_, g)| *g);
            if step(g).is_none() {
                return Err(Fault::illegal_argument(format!(
                    "{}'s least group is {g}, which is not on the staff chain (0, 1, 2, 3, 8)",
                    c.key()
                )));
            }
            min.push(g);
        }
        Ok(StaffRules { min })
    }

    /// Whether `group` holds `c`: on the staff chain, at or above its least group.
    pub fn allows(&self, group: i32, c: Capability) -> bool {
        match (step(group), step(self.min[c.ordinal()])) {
            (Some(s), Some(least)) => s <= least,
            _ => false,
        }
    }

    /// `c`'s least group.
    pub fn min_group(&self, c: Capability) -> i32 {
        self.min[c.ordinal()]
    }

    /// The capabilities `group` holds, in their order; none off the staff chain.
    pub fn held(&self, group: i32) -> Vec<Capability> {
        Capability::VALUES.iter().copied().filter(|c| self.allows(group, *c)).collect()
    }

    /// Whether `group` holds any capability: a staff member's.
    pub fn staff(&self, group: i32) -> bool {
        Capability::VALUES.iter().any(|c| self.allows(group, *c))
    }
}

fn step(group: i32) -> Option<usize> {
    CHAIN.iter().position(|g| *g == group)
}

/// `StaffRules.toString`: `StaffRules{SEARCH=8, ...}`, the capabilities by their Java names.
impl std::fmt::Display for StaffRules {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StaffRules{")?;
        for (i, c) in Capability::VALUES.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            write!(f, "{}={}", c.key().to_ascii_uppercase(), self.min[i])?;
        }
        f.write_str("}")
    }
}
