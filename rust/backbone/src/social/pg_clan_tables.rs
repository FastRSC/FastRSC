//! `fastrsc.backbone.social.PgClanTables`: a world on its own's record of its clans, in the schema's clan tables
//! (`V5__clans`, `V7__clan_keys`), written by upstream's statements at upstream's moments (`ClanTables`). Every call
//! runs on one thread of its own, in the order asked for. Where upstream deletes a clan the record keeps it as
//! deleted, so its id is never given again, as upstream's AUTOINCREMENT never gives it (add_clans.sqlite). Each write
//! counts one more change in the clan's `version`.

use crate::database::Database;
use crate::sql::{Conn, Failure, P, SqlError, get};
use fastrsc_server::persist::clan_tables::{ClanRow, ClanTables, Loaded, MemberRow};
use fastrsc_server::persist::{Completion, StoreError};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// The `clan` table's defaults a made clan takes (add_clans.sqlite:8-10, :13): kick 1, invite 1, search 2, no
/// points.
const MADE_SETTINGS: [i32; 3] = [1, 1, 2];

const ASCII_LOWER_USERNAME: &str = "translate(username, 'ABCDEFGHIJKLMNOPQRSTUVWXYZ', 'abcdefghijklmnopqrstuvwxyz')";
const ASCII_LOWER_PARAMETER: &str = "translate(?, 'ABCDEFGHIJKLMNOPQRSTUVWXYZ', 'abcdefghijklmnopqrstuvwxyz')";

type Work = Box<dyn FnOnce(&Database) + Send>;

struct Lane {
    work: Option<Sender<Work>>,
    thread: Option<JoinHandle<()>>,
}

/// A handle on the record's one thread: each copy asks of the same.
#[derive(Clone)]
pub struct PgClanTables {
    lane: Arc<Mutex<Lane>>,
}

/// `ClanStore.key`: the case-insensitive key of a clan's name or tag, or of a member's name, each code point the
/// lower case of its upper case, as `String.equalsIgnoreCase` compares.
pub fn key(s: &str) -> String {
    s.chars()
        .map(|c| {
            let folded = fastrsc_java::character::to_lower_case(fastrsc_java::character::to_upper_case(c as u32));
            char::from_u32(folded).unwrap_or(c)
        })
        .collect()
}

impl PgClanTables {
    pub fn new(db: Database, name: &str) -> PgClanTables {
        let (work, queued) = channel::<Work>();
        let thread = std::thread::Builder::new()
            .name(format!("{name} clans"))
            .spawn(move || {
                for work in queued {
                    work(&db);
                }
            })
            .expect("the clans' thread starts");
        PgClanTables { lane: Arc::new(Mutex::new(Lane { work: Some(work), thread: Some(thread) })) }
    }

    fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Database) -> Result<T, StoreError> + Send + 'static,
    ) -> Completion<T> {
        let (done, read) = Completion::pair();
        let lane = self.lane.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match &lane.work {
            Some(queue) => {
                let closed = StoreError::Rejected("the clans' record is closed".to_string());
                if queue.send(Box::new(move |db| done.complete(work(db)))).is_err() {
                    return Completion::failed(closed);
                }
                read
            }
            None => Completion::failed(StoreError::Rejected("the clans' record is closed".to_string())),
        }
    }

    /// Waits for every write asked for, then lets the thread go.
    pub fn close(&self) {
        let mut lane = self.lane.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        lane.work = None;
        if let Some(thread) = lane.thread.take() {
            let _ = thread.join();
        }
    }
}

fn delete_members(c: &mut Conn, clan: i32) -> Result<(), SqlError> {
    c.update("DELETE FROM clan_members WHERE clan_id = ?", &[P::Int(clan)])?;
    Ok(())
}

/// The members in order, each as the identity of its name; a name no identity holds fails the write.
fn insert_members(c: &mut Conn, clan: i32, members: &[MemberRow]) -> Result<(), Failure> {
    if members.is_empty() {
        return Ok(());
    }
    let each: Vec<Vec<P>> = members
        .iter()
        .enumerate()
        .map(|(ord, m)| {
            vec![
                P::Int(clan),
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
    c.batch(
        "INSERT INTO clan_members (clan_id, ord, account_id, username, rank, kills, deaths, username_key) SELECT ?, ?, a.id, ?, ?, ?, ?, ? FROM accounts a WHERE lower(a.username) = lower(?)",
        &each,
    )?;
    let rows = c.query("SELECT count(*) FROM clan_members WHERE clan_id = ?", &[P::Int(clan)])?;
    let count = match rows.first() {
        Some(rs) => get::int(rs, 1)?,
        None => 0,
    };
    if count as usize != members.len() {
        return Err(Failure::Thrown(StoreError::IllegalState(format!(
            "a member of clan {clan} is no identity of this world"
        ))));
    }
    Ok(())
}

impl ClanTables for PgClanTables {
    /// Upstream's queries have no order; its SQLite reads them in id order, each clan's members as last written.
    fn load_clans(&self) -> Completion<Loaded> {
        self.run(|db| {
            db.snapshot(|c| {
                let mut clans = Vec::new();
                for rs in c.query(
                    "SELECT id, name, tag, leader, kick_setting, invite_setting, allow_search_join, clan_points FROM clans WHERE NOT deleted ORDER BY id",
                    &[],
                )? {
                    clans.push(ClanRow {
                        id: get::int(&rs, 1)?,
                        name: get::string(&rs, 2)?,
                        tag: get::string(&rs, 3)?,
                        leader: get::opt_string(&rs, 4)?,
                        kick_setting: get::int(&rs, 5)?,
                        invite_setting: get::int(&rs, 6)?,
                        allow_search_join: get::int(&rs, 7)?,
                        clan_points: get::int(&rs, 8)?,
                        members: Vec::new(),
                    });
                }
                for clan in &mut clans {
                    for rs in c.query(
                        "SELECT username, rank, kills, deaths FROM clan_members WHERE clan_id = ? ORDER BY ord",
                        &[P::Int(clan.id)],
                    )? {
                        clan.members.push(MemberRow {
                            username: get::string(&rs, 1)?,
                            rank: get::int(&rs, 2)?,
                            kills: get::int(&rs, 3)?,
                            deaths: get::int(&rs, 4)?,
                        });
                    }
                }
                let book = c.query("SELECT next_id FROM clan_book", &[])?;
                let next_id = match book.first() {
                    Some(rs) => get::int(rs, 1)?,
                    None => return Err(Failure::Sql(SqlError::new(None, "the clans' book holds no row"))),
                };
                Ok(Loaded { clans, next_id })
            })
        })
    }

    /// The clan takes the id the world gave it, the next the record would give: this world alone writes the record.
    fn create_clan(&self, r: ClanRow) -> Completion<()> {
        self.run(move |db| {
            db.tx(|c| {
                c.update("UPDATE clan_book SET next_id = greatest(next_id, ?)", &[P::Int(r.id + 1)])?;
                c.update(
                    "INSERT INTO clans (id, name, tag, leader, kick_setting, invite_setting, allow_search_join, clan_points, version, name_key, tag_key) VALUES (?, ?, ?, ?, ?, ?, ?, 0, 1, ?, ?)",
                    &[
                        P::Int(r.id),
                        P::str(&r.name),
                        P::str(&r.tag),
                        P::Str(r.leader.clone()),
                        P::Int(MADE_SETTINGS[0]),
                        P::Int(MADE_SETTINGS[1]),
                        P::Int(MADE_SETTINGS[2]),
                        P::str(&key(&r.name)),
                        P::str(&key(&r.tag)),
                    ],
                )?;
                let members: Vec<MemberRow> = r
                    .members
                    .iter()
                    .map(|m| MemberRow { username: m.username.clone(), rank: m.rank, kills: 0, deaths: 0 })
                    .collect();
                insert_members(c, r.id, &members)
            })
        })
    }

    fn save_clan(&self, r: ClanRow) -> Completion<()> {
        self.run(move |db| {
            db.tx(|c| {
                c.update(
                    "UPDATE clans SET name = ?, tag = ?, leader = ?, kick_setting = ?, invite_setting = ?, allow_search_join = ?, clan_points = ?, version = version + 1, name_key = ?, tag_key = ? WHERE id = ? AND NOT deleted",
                    &[
                        P::str(&r.name),
                        P::str(&r.tag),
                        P::Str(r.leader.clone()),
                        P::Int(r.kick_setting),
                        P::Int(r.invite_setting),
                        P::Int(r.allow_search_join),
                        P::Int(r.clan_points),
                        P::str(&key(&r.name)),
                        P::str(&key(&r.tag)),
                        P::Int(r.id),
                    ],
                )?;
                delete_members(c, r.id)?;
                insert_members(c, r.id, &r.members)
            })
        })
    }

    fn delete_clan(&self, id: i32) -> Completion<()> {
        self.run(move |db| {
            db.tx(|c| {
                c.update("UPDATE clans SET deleted = true, version = version + 1 WHERE id = ?", &[P::Int(id)])?;
                delete_members(c, id)?;
                Ok(())
            })
        })
    }

    /// As SQLite runs upstream's `LIKE` (SQLUtils.java:4-6): letters matched ignoring case in ASCII only, `_` and
    /// `%` wild, and no escape character, so the backslash upstream puts before each is a character to match.
    fn update_rank(&self, username: &str, rank: i32) -> Completion<()> {
        let pattern = username.replace('_', "\\_").replace('%', "\\%");
        self.run(move |db| {
            db.tx(|c| {
                c.update(
                    &format!(
                        "UPDATE clan_members SET rank = ? WHERE {ASCII_LOWER_USERNAME} LIKE {ASCII_LOWER_PARAMETER} ESCAPE ''"
                    ),
                    &[P::Int(rank), P::str(&pattern)],
                )?;
                Ok(())
            })
        })
    }
}
