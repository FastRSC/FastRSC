//! `fastrsc.backbone.social.ClanStore`: the deployment's record of its clans (`V5__clans`), which decides between
//! worlds: each op is checked against the clans as they stand and applied in one transaction, under `clan_book`'s
//! lock, and goes on the bus in that same transaction, so the record is always the clans at the bus's head. Every
//! world applies the ops in the bus's order and so holds the same clans.
//!
//! An op reads only the clans it is decided by ([`candidates`]): the clan it names, and those whose name, tag or
//! member could match its names ignoring case, found by keys folded as `String.equalsIgnoreCase` compares
//! (`V7__clan_keys`). The checks themselves are [`ClanState`]'s, on those clans, as on every clan.

use crate::database::Database;
use crate::sql::{Conn, Failure, P, SqlError, get};
use fastrsc_server::fault::Fault;
use fastrsc_server::persist::StoreError;
use fastrsc_server::social::clan_op::ClanOp;
use fastrsc_server::social::clan_state::{self, Clan, ClanState, Member};
use std::collections::{BTreeSet, HashMap};

/// `ClanStore.key`: `s` folded as `String.equalsIgnoreCase` compares, code point by code point: each one's upper
/// case, then that one's lower (StringUTF16.compareCodePointCI, StringLatin1.regionMatchesCI_UTF16). Two strings it
/// finds equal fold the same; two that fold the same it may still tell apart, which the checks on the clans read then
/// do. An ASCII string folds to its lower case, which is how `V7__clan_keys` keys the rows before it.
pub use super::pg_clan_tables::key;

/// What the record made of an op: whether it took it, the clan's id (a made clan's new one) and its version after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub accepted: bool,
    pub clan: i32,
    pub version: i32,
    pub refusal: Option<&'static str>,
}

/// A failure of the clans' own rules, thrown inside the record's transaction: never retried.
fn thrown(f: Fault) -> Failure {
    Failure::Thrown(StoreError::IllegalState(f.to_string()))
}

/// Every clan as the record holds it, members in order, and the next id.
pub fn load(db: &Database) -> Result<ClanState, StoreError> {
    db.tx(load_in)
}

/// [`load`] in `c`'s transaction (`ClanStore.load(Connection)`).
pub fn load_in(c: &mut Conn) -> Result<ClanState, Failure> {
    let mut s = read(c, None)?;
    let rows = c.query("SELECT next_id FROM clan_book", &[])?;
    let Some(rs) = rows.first() else {
        return Err(Failure::Sql(SqlError::new(None, "the clans' book holds no row")));
    };
    let next = get::int(rs, 1)?;
    s.set_next_id(s.next_id().max(next));
    Ok(s)
}

/// The live clans with these ids, every one for none, in id order, each with its members in order.
fn read(c: &mut Conn, ids: Option<&BTreeSet<i32>>) -> Result<ClanState, Failure> {
    let mut s = ClanState::default();
    if ids.is_some_and(BTreeSet::is_empty) {
        return Ok(s);
    }
    let which = if ids.is_none() { "" } else { " AND id = ANY (?)" };
    let array = || -> Vec<P> { ids.map(|ids| vec![P::Ints(ids.iter().copied().collect())]).unwrap_or_default() };
    let mut clans: Vec<Clan> = Vec::new();
    let mut by_id: HashMap<i32, usize> = HashMap::new();
    for rs in c.query(
        &format!(
            "SELECT id, name, tag, kick_setting, invite_setting, allow_search_join, clan_points, version FROM clans WHERE NOT deleted{which} ORDER BY id"
        ),
        &array(),
    )? {
        let mut clan = Clan::new(get::int(&rs, 1)?, get::string(&rs, 2)?, get::string(&rs, 3)?);
        clan.settings[0] = get::int(&rs, 4)?;
        clan.settings[1] = get::int(&rs, 5)?;
        clan.settings[2] = get::int(&rs, 6)?;
        clan.points = get::int(&rs, 7)?;
        clan.version = get::int(&rs, 8)?;
        by_id.insert(clan.id, clans.len());
        clans.push(clan);
    }
    let members = if ids.is_none() { "" } else { " WHERE clan_id = ANY (?)" };
    for rs in c.query(
        &format!("SELECT clan_id, username, rank, kills, deaths FROM clan_members{members} ORDER BY clan_id, ord"),
        &array(),
    )? {
        let Some(&at) = by_id.get(&get::int(&rs, 1)?) else {
            continue;
        };
        let clan = &mut clans[at];
        let m = Member {
            username: get::string(&rs, 2)?,
            rank: get::int(&rs, 3)?,
            kills: get::int(&rs, 4)?,
            deaths: get::int(&rs, 5)?,
        };
        // loadClans takes the last member ranked leader (ClanManager.java:144-146).
        if m.rank == clan_state::LEADER {
            clan.leader = Some(clan.members.len());
        }
        clan.members.push(m);
    }
    for clan in clans {
        s.load(clan);
    }
    Ok(s)
}

/// The ids of every live clan `op` can be decided by, as [`ClanState::refusal`] and [`ClanState::apply`] read the
/// clans: the clan it names, and for a create every clan named or tagged as its name or tag and the one its leader is
/// in, for a join the one its joiner is in. A row keyed before `V7__clan_keys` that it could not key is always among
/// them.
fn candidates(c: &mut Conn, op: &ClanOp) -> Result<BTreeSet<i32>, SqlError> {
    let mut ids = BTreeSet::new();
    ids.insert(op.clan());
    let member = match op {
        ClanOp::Create { leader, .. } => Some(leader),
        ClanOp::Join { username, .. } => Some(username),
        _ => None,
    };
    if let ClanOp::Create { name, tag, .. } = op {
        let keys = vec![key(name), key(tag)];
        for rs in c.query(
            "SELECT id FROM clans WHERE NOT deleted AND (name_key = ANY (?) OR tag_key = ANY (?) OR name_key IS NULL OR tag_key IS NULL)",
            &[P::Texts(keys.clone()), P::Texts(keys)],
        )? {
            ids.insert(get::int(&rs, 1)?);
        }
    }
    if let Some(member) = member {
        for rs in c.query(
            "SELECT clan_id FROM clan_members WHERE username_key = ? OR username_key IS NULL",
            &[P::str(&key(member))],
        )? {
            ids.insert(get::int(&rs, 1)?);
        }
    }
    Ok(ids)
}

/// Checks `op` against the record and applies it, in `c`'s transaction: the record locked, the clans the op is
/// decided by read, the op checked and applied by the same rules every world applies it by, and the clan it touched
/// written back. A settings change is written here as every op is, a deliberate deviation (design §2, U22).
pub fn apply(c: &mut Conn, op: &ClanOp) -> Result<Verdict, Failure> {
    let rows = c.query("SELECT next_id FROM clan_book FOR UPDATE", &[])?;
    let Some(rs) = rows.first() else {
        return Err(Failure::Sql(SqlError::new(None, "the clans' book holds no row")));
    };
    let next_id = get::int(rs, 1)?;
    let ids = candidates(c, op)?;
    let mut s = read(c, Some(&ids))?;
    s.set_next_id(s.next_id().max(next_id));
    if let ClanOp::Chat { .. } = op {
        return Ok(if s.clan(op.clan()).is_none() {
            Verdict { accepted: false, clan: op.clan(), version: 0, refusal: Some(clan_state::NO_SUCH_CLAN) }
        } else {
            Verdict { accepted: true, clan: op.clan(), version: 0, refusal: None }
        });
    }
    if let Some(refusal) = s.refusal(op) {
        return Ok(Verdict { accepted: false, clan: op.clan(), version: 0, refusal: Some(refusal) });
    }
    let created = matches!(op, ClanOp::Create { .. });
    let id = if created { next_id } else { op.clan() };
    let e = s.apply(op.clone(), id).map_err(thrown)?;
    let clan = &e.clan;
    if created {
        c.update("UPDATE clan_book SET next_id = ?", &[P::Int(id.wrapping_add(1))])?;
        let leader = clan.leader().ok_or_else(|| thrown(Fault::null_pointer()))?;
        c.update(
            "INSERT INTO clans (id, name, tag, leader, kick_setting, invite_setting, allow_search_join, clan_points, version, name_key, tag_key) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                P::Int(id),
                P::str(&clan.name),
                P::str(&clan.tag),
                P::str(&leader.username),
                P::Int(clan.settings[0]),
                P::Int(clan.settings[1]),
                P::Int(clan.settings[2]),
                P::Int(clan.points),
                P::Int(clan.version),
                P::str(&key(&clan.name)),
                P::str(&key(&clan.tag)),
            ],
        )?;
    } else {
        let leader = if e.deleted {
            e.removed.as_ref().map(|m| m.username.clone())
        } else {
            clan.leader().map(|m| m.username.clone())
        };
        let leader = leader.ok_or_else(|| thrown(Fault::null_pointer()))?;
        c.update(
            "UPDATE clans SET leader = ?, kick_setting = ?, invite_setting = ?, allow_search_join = ?, clan_points = ?, version = ?, deleted = ?, name_key = ?, tag_key = ? WHERE id = ?",
            &[
                P::str(&leader),
                P::Int(clan.settings[0]),
                P::Int(clan.settings[1]),
                P::Int(clan.settings[2]),
                P::Int(clan.points),
                P::Int(clan.version),
                P::Bool(e.deleted),
                P::str(&key(&clan.name)),
                P::str(&key(&clan.tag)),
                P::Int(id),
            ],
        )?;
        c.update("DELETE FROM clan_members WHERE clan_id = ?", &[P::Int(id)])?;
    }
    let members: &[Member] = if e.deleted { &[] } else { &clan.members };
    let each: Vec<Vec<P>> = members
        .iter()
        .enumerate()
        .map(|(ord, m)| {
            vec![
                P::Int(id),
                P::Int(ord as i32),
                P::str(&m.username),
                P::Int(m.rank),
                P::Int(m.kills),
                P::Int(m.deaths),
                P::str(&key(&m.username)),
                P::str(&m.username),
            ]
        })
        .collect();
    if !each.is_empty() {
        c.batch(
            "INSERT INTO clan_members (clan_id, ord, account_id, username, rank, kills, deaths, username_key) SELECT ?, ?, a.id, ?, ?, ?, ?, ? FROM accounts a WHERE lower(a.username) = lower(?)",
            &each,
        )?;
    }
    let rows = c.query("SELECT count(*) FROM clan_members WHERE clan_id = ?", &[P::Int(id)])?;
    let Some(rs) = rows.first() else {
        return Err(Failure::Sql(SqlError::new(None, "count(*) answered no row")));
    };
    if get::int(rs, 1)? as usize != members.len() {
        return Err(Failure::Thrown(StoreError::IllegalState(format!(
            "a member of clan {id} is no identity of the deployment"
        ))));
    }
    Ok(Verdict { accepted: true, clan: id, version: clan.version, refusal: None })
}
