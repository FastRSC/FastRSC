//! `fastrsc.server.persist.ClanTables`: a world's own record of its clans: upstream's `clan` and `clan_players`
//! tables (add_clans.sqlite) as `ClanManager` reads and writes them (ClanManager.java:106-254, the queries
//! MySqlQueries.java:190-197). Each call is upstream's statements for one of its methods, in its order. Rows go in
//! as copies taken when the call is made, so the clan may change before the write runs.

use super::Completion;
use crate::social::clan_state::Clan;

/// A member as `clan_players` holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberRow {
    pub username: String,
    pub rank: i32,
    pub kills: i32,
    pub deaths: i32,
}

/// A clan as `clan` holds it, with its members in their order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClanRow {
    pub id: i32,
    pub name: String,
    pub tag: String,
    pub leader: Option<String>,
    pub kick_setting: i32,
    pub invite_setting: i32,
    pub allow_search_join: i32,
    pub clan_points: i32,
    pub members: Vec<MemberRow>,
}

impl ClanRow {
    /// `c` as it stands.
    pub fn of(c: &Clan) -> ClanRow {
        let members = c
            .members
            .iter()
            .map(|m| MemberRow { username: m.username.clone(), rank: m.rank, kills: m.kills, deaths: m.deaths })
            .collect();
        ClanRow {
            id: c.id,
            name: c.name.clone(),
            tag: c.tag.clone(),
            leader: c.leader().map(|l| l.username.clone()),
            kick_setting: c.settings[0],
            invite_setting: c.settings[1],
            allow_search_join: c.settings[2],
            clan_points: c.points,
            members,
        }
    }
}

/// Every clan in the table's order, and the id the next clan made gets: one past every id the table has given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loaded {
    pub clans: Vec<ClanRow>,
    pub next_id: i32,
}

pub trait ClanTables {
    /// `getClans` then each clan's `getClanMembers` (ClanManager.java:121-157).
    #[must_use]
    fn load_clans(&self) -> Completion<Loaded>;

    /// `databaseCreateClan` (ClanManager.java:159-182): the clan row with the name, tag and leader alone, so its
    /// settings are the table's defaults (kick 1, invite 1, search 2, add_clans.sqlite:9-11), then its members with
    /// no kills or deaths.
    #[must_use]
    fn create_clan(&self, c: ClanRow) -> Completion<()>;

    /// `saveClanChanges` (ClanManager.java:112-119): the clan row, then its members deleted and written again.
    #[must_use]
    fn save_clan(&self, c: ClanRow) -> Completion<()>;

    /// `deleteClan`: the clan row, then its members (GameDatabase.java:623-626).
    #[must_use]
    fn delete_clan(&self, id: i32) -> Completion<()>;

    /// `updateClanRankPlayer` (ClanManager.java:243-254): the rank of every member row whose name is `LIKE` the
    /// name with its `_` and `%` escaped, though no escape character is declared (SQLUtils.java:4-6).
    #[must_use]
    fn update_rank(&self, username: &str, rank: i32) -> Completion<()>;
}
