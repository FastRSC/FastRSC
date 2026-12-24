//! `fastrsc.server.social.ClanBook` and `LocalClanBook`: the clans a world's players see and change (design §8:
//! clans span realms and worlds; a clan's members are identities). [`LocalClanBook`] is a world on its own,
//! upstream's scope; a deployment's book is every clan world's, and keeps the same contract:
//!
//! - [`ClanBook::state`] answers at once, from memory, as upstream's `ClanManager` does. It already holds every op
//!   this world submitted, in the order submitted.
//! - [`ClanBook::submit`] applies an op here at once and sends it to every other clan world, which applies it at its
//!   next tick boundary through `arrived`, in one order for every world.
//! - Where two worlds' ops race, the deployment's order decides, and a world whose players were shown otherwise is
//!   told through `reconciled`.
//!
//! What a book brings from elsewhere its world's host hands to `Clans.Listener`'s functions
//! ([`crate::player::clans`]: `arrived`, `reconciled`, `elsewhere`, `invited`, `noted`), each at a tick boundary,
//! on the game thread. Game thread only.

use super::clan_op::ClanOp;
use super::clan_state::{self, Clan, ClanState, Effect, Member};
use crate::fault::Fault;
use crate::persist::Completion;
use crate::persist::clan_tables::{ClanRow, ClanTables};
use std::sync::Arc;

/// An op of this world's the deployment's record refused: why, as [`ClanState::refusal`] gives it on the clans the
/// record decided on, or none when the record could not decide it (it failed on the op, and took nothing).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub op: ClanOp,
    pub reason: Option<&'static str>,
}

/// How a [`Note`] is shown: upstream's `message`, or `sendBox`, small or big.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteKind {
    Message,
    Box,
    BigBox,
}

/// A line for one player, as upstream's `message` or `sendBox` gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub kind: NoteKind,
    pub text: String,
}

pub trait ClanBook {
    fn state(&self) -> &ClanState;

    /// Applies `op`, which [`ClanState::refusal`] accepts here, and sends it to every other clan world.
    fn submit(&mut self, op: ClanOp) -> Result<Effect, Fault>;

    /// Whether the member of this name is online on another world that has clans.
    fn online_elsewhere(&self, username: &str) -> bool;

    /// Hands an invitation to the world `invited` is on, when that is another world with clans: there it is made as
    /// upstream's `createClanInvite` makes one (ClanInvite.java:18-70), through `invited`. False when `invited` is
    /// online on no other clan world.
    fn invite(&mut self, inviter: &str, inviter_group: i32, invited: &str) -> bool;

    /// Shows `line` to the player of this name on the other world it is on; nothing when it is on none.
    fn note(&mut self, to: &str, line: Note);

    /// The world stops cleanly: upstream saves every clan as it stands (World.java:439-443). A book whose record is
    /// written as it changes has nothing left to write.
    fn shutdown(&mut self) {}

    /// The tick boundary begins: before what arrived is applied (`SharedClans.begin`).
    fn begin(&mut self) {}

    /// One clan message from the bus, in the bus's order (`SharedClans.received`): what it brings this world's
    /// players, for the world's `Clans.Listener` functions. A world's own book has none arrive.
    fn received(&mut self, _kind: i32, _from: i32, _instance: i64, _body: &[u8]) -> Result<Vec<ClanEvent>, Fault> {
        Ok(Vec::new())
    }

    /// After what arrived (`SharedClans.settle`): the ops of this world's the deployment refused, when its players
    /// are to be told (`Clans.Listener.reconciled`); none when nothing settled.
    fn settle(&mut self) -> Option<Vec<Refused>> {
        None
    }

    /// Lockstep: everything submitted written, in order, now (`SharedClans.drain`).
    fn drain(&mut self) -> Result<(), Fault> {
        Ok(())
    }

    /// Where the book's writer's failures go: the world's log.
    fn log(&mut self, _log: Log) {}
}

/// What a clan message from another world brings this world (`ClanBook.Listener`).
#[derive(Clone, Debug)]
pub enum ClanEvent {
    /// `arrived`: another world's op, as it applied here.
    Arrived(Effect),
    /// `invited`.
    Invited { inviter: String, inviter_group: i32, invited: String },
    /// `noted`.
    Noted { to: String, line: Note },
}

/// Where a book's lines go: the server's log.
pub type Log = Arc<dyn Fn(&str) + Send + Sync>;

/// The clans of one world in one process, upstream's own scope: every op applied at once, nobody elsewhere. With a
/// world's own [`ClanTables`] the clans load from them at boot and each change is written as upstream's `Clan` and
/// `ClanManager` write it, a settings change only at the shutdown's save; without, they are kept in memory for the
/// world's life. A deployment's book persists them in its own record.
#[derive(Default)]
pub struct LocalClanBook {
    state: ClanState,
    tables: Option<Box<dyn ClanTables>>,
    log: Option<Log>,
}

impl LocalClanBook {
    /// The clans in `tables`, loaded now (`loadClans`, ClanManager.java:58-64, :121-157), and kept there.
    pub fn kept_in(tables: Box<dyn ClanTables>, log: Log) -> Result<LocalClanBook, crate::persist::StoreError> {
        let loaded = tables.load_clans().join()?;
        let mut state = ClanState::default();
        for r in loaded.clans {
            let mut c = Clan::new(r.id, r.name, r.tag);
            for m in r.members {
                // Each leader-ranked member is made the leader in turn: the last one leads
                // (ClanManager.java:144-146).
                if m.rank == clan_state::LEADER {
                    c.leader = Some(c.members.len());
                }
                c.members.push(Member { username: m.username, rank: m.rank, kills: m.kills, deaths: m.deaths });
            }
            c.settings = [r.kick_setting, r.invite_setting, r.allow_search_join];
            c.points = r.clan_points;
            state.load(c);
        }
        state.set_next_id(state.next_id().max(loaded.next_id));
        Ok(LocalClanBook { state, tables: Some(tables), log: Some(log) })
    }

    /// What upstream writes for each change: a create's clan and leader (InterfaceOptionHandler.java:399,
    /// ClanManager.java:48-51); the whole clan after a join and a leave that leaves members, and after the lead is
    /// passed (Clan.java:45-47, :68-75, :94-100); the clan gone with its last member (Clan.java:76-77); a rank alone
    /// otherwise (Clan.java:108-109). Settings and chat write nothing.
    fn write(&self, tables: &dyn ClanTables, e: &Effect) -> Result<(), Fault> {
        let c = &e.clan;
        match &e.op {
            ClanOp::Create { name, .. } => {
                self.logged(format!("creating clan {name}"), tables.create_clan(ClanRow::of(c)));
            }
            ClanOp::Join { .. } => self.logged(format!("saving clan {}", c.name), tables.save_clan(ClanRow::of(c))),
            ClanOp::Leave { .. } => {
                if e.deleted {
                    self.logged(format!("deleting clan {}", c.name), tables.delete_clan(c.id));
                } else {
                    self.logged(format!("saving clan {}", c.name), tables.save_clan(ClanRow::of(c)));
                }
            }
            ClanOp::Rank { username, rank, .. } => {
                if *rank == clan_state::LEADER {
                    self.logged(format!("saving clan {}", c.name), tables.save_clan(ClanRow::of(c)));
                } else {
                    let username = &c.member(username).ok_or_else(Fault::null_pointer)?.username;
                    self.logged(format!("updating the rank of {username}"), tables.update_rank(username, *rank));
                }
            }
            ClanOp::Settings { .. } | ClanOp::Chat { .. } => {}
        }
        Ok(())
    }

    /// Upstream logs a failed write and goes on (ClanManager.java:178-181, :209-212, :237-240, :250-253).
    fn logged(&self, what: String, write: Completion<()>) {
        let log = self.log.clone();
        write.when_complete(move |done| {
            if let (Err(e), Some(log)) = (done, log) {
                log(&format!("clans: failed {what}: {e}"));
            }
        });
    }
}

impl ClanBook for LocalClanBook {
    fn state(&self) -> &ClanState {
        &self.state
    }

    fn submit(&mut self, op: ClanOp) -> Result<Effect, Fault> {
        let id = op.clan();
        let e = self.state.apply(op, id)?;
        if let Some(tables) = &self.tables {
            self.write(tables.as_ref(), &e)?;
        }
        Ok(e)
    }

    fn online_elsewhere(&self, _username: &str) -> bool {
        false
    }

    fn invite(&mut self, _inviter: &str, _inviter_group: i32, _invited: &str) -> bool {
        false
    }

    fn note(&mut self, _to: &str, _line: Note) {}

    /// `saveClans` at the shutdown: every clan in the list's order (World.java:439-443, ClanManager.java:106-110).
    fn shutdown(&mut self) {
        let Some(tables) = &self.tables else { return };
        for c in self.state.clans() {
            self.logged(format!("saving clan {}", c.name), tables.save_clan(ClanRow::of(c)));
        }
    }
}
