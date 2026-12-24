//! `fastrsc.server.social.ClanState`: the clans of a deployment as upstream's `ClanManager` holds them
//! (content/clan/ClanManager.java): each [`Clan`] with its members in order, its leader among them, its three
//! settings and its points. Every change is a [`ClanOp`], applied the same way wherever the state lives: a world on
//! its own, a world's view of the deployment, and the deployment's own record of it. A world's copy is its game
//! thread's.
//!
//! A clan is shared by handle: who holds one holds the clan as it stood when it was given, and a change made while
//! a handle is out is made to the state's own.

use super::clan_op::ClanOp;
use crate::fault::Fault;
use fastrsc_java::string::equals_ignore_case;
use std::rc::Rc;

/// `Constants.MAX_CLAN_SIZE` (Constants.java:81).
pub const MAX_SIZE: usize = 200;
/// `ClanRank` (ClanRank.java:4-6).
pub const NORMAL: i32 = 0;
pub const LEADER: i32 = 1;
pub const GENERAL: i32 = 2;

/// A create whose name or tag a clan has (InterfaceOptionHandler.java:390-403), upstream's box.
pub const NAME_TAKEN: &str = "There is already a clan with this Clan Name or Clan Tag";
/// A create by a member of a clan (InterfaceOptionHandler.java:385-388), upstream's box.
pub const IN_A_CLAN: &str = "You are already in a clan";
/// A rank or settings change by a player who does not lead the clan (InterfaceOptionHandler.java:455-458,
/// :476-479).
pub const NOT_THE_LEADER: &str = "You are not the leader of this clan";
/// A rank change of the clan's leader (InterfaceOptionHandler.java:459-462).
pub const ALREADY_THE_LEADER: &str = "You are already the leader of the clan";
/// The refusals upstream answers with no message (Clan.java:28, :55-57, :84-91).
pub const NO_SUCH_CLAN: &str = "no such clan";
pub const FULL: &str = "full";
pub const JOINER_IN_A_CLAN: &str = "already in a clan";
pub const NOT_A_MEMBER: &str = "not a member";
pub const UNCHANGED: &str = "unchanged";

/// A member: upstream's `ClanPlayer` without its player reference, which is each world's own. Equal as
/// `Member.same` tells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub username: String,
    pub rank: i32,
    pub kills: i32,
    pub deaths: i32,
}

/// A clan (content/clan/Clan.java). `version` counts the changes made to it, so a world that loaded a clan can tell
/// a change it already holds from one it does not.
#[derive(Clone, Debug)]
pub struct Clan {
    pub id: i32,
    pub name: String,
    pub tag: String,
    /// The leader, by its place among the members; none for a clan loaded with no member of the leader's rank.
    pub leader: Option<usize>,
    pub members: Vec<Member>,
    /// Kick, invite and search-join, as `clanSetting` (Clan.java:18).
    pub settings: [i32; 3],
    pub points: i32,
    pub version: i32,
}

impl Clan {
    pub fn new(id: i32, name: impl Into<String>, tag: impl Into<String>) -> Clan {
        Clan {
            id,
            name: name.into(),
            tag: tag.into(),
            leader: None,
            members: Vec::new(),
            settings: [0; 3],
            points: 0,
            version: 0,
        }
    }

    fn member_index(&self, username: &str) -> Option<usize> {
        self.members.iter().position(|m| equals_ignore_case(&m.username, username))
    }

    /// `Clan.getPlayer`: the first member with the name, ignoring case (Clan.java:134-141).
    pub fn member(&self, username: &str) -> Option<&Member> {
        self.member_index(username).map(|i| &self.members[i])
    }

    /// The leader; none is upstream's null.
    pub fn leader(&self) -> Option<&Member> {
        self.leader.map(|i| &self.members[i])
    }

    /// The leader where upstream reads it with no test: a clan with none throws.
    pub fn leader_or_throw(&self) -> Result<&Member, Fault> {
        self.leader().ok_or_else(Fault::null_pointer)
    }

    /// `Clan.isAllowed` (Clan.java:217-228) for a member of this clan: setting 0 lets everyone, 1 the leader, 2 and
    /// 3 the leader and generals. A setting past the array throws as upstream's does, and so does one who is no
    /// member where the member's rank decides.
    pub fn allowed(&self, setting: i32, username: &str) -> Result<bool, Fault> {
        let s = *usize::try_from(setting).ok().and_then(|i| self.settings.get(i)).ok_or_else(|| {
            Fault::index_out_of_bounds(format!("Index {setting} out of bounds for length {}", self.settings.len()))
        })?;
        let m = self.member(username);
        if s == 0 || s == 1 && m.ok_or_else(Fault::null_pointer)?.rank == LEADER {
            return Ok(true);
        }
        if s == 2 || s == 3 {
            let rank = m.ok_or_else(Fault::null_pointer)?.rank;
            return Ok(rank == LEADER || rank == GENERAL);
        }
        Ok(false)
    }

    /// Whether `o` holds the same clan as this, member for member.
    pub fn same(&self, o: Option<&Clan>) -> bool {
        let Some(o) = o else { return false };
        if self.id != o.id
            || self.name != o.name
            || self.tag != o.tag
            || self.points != o.points
            || self.settings != o.settings
            || self.members != o.members
        {
            return false;
        }
        match (self.leader(), o.leader()) {
            (None, None) => true,
            (Some(a), Some(b)) => a.username == b.username,
            _ => false,
        }
    }
}

/// What applying an op did, for the messages that follow it: the clan as it now stands, the member a leave took
/// off, whether that was the leader, whether the clan went with its last member.
#[derive(Clone, Debug)]
pub struct Effect {
    pub op: ClanOp,
    pub clan: Rc<Clan>,
    pub removed: Option<Member>,
    pub leader_left: bool,
    pub deleted: bool,
}

impl Effect {
    fn of(op: ClanOp, clan: Rc<Clan>) -> Effect {
        Effect { op, clan, removed: None, leader_left: false, deleted: false }
    }
}

#[derive(Clone, Debug)]
pub struct ClanState {
    clans: Vec<Rc<Clan>>,
    next_id: i32,
}

impl Default for ClanState {
    fn default() -> ClanState {
        ClanState { clans: Vec::new(), next_id: 1 }
    }
}

impl ClanState {
    /// Upstream's list, in its order: as loaded, then each clan made appended.
    pub fn clans(&self) -> &[Rc<Clan>] {
        &self.clans
    }

    /// The id the next clan made gets: one past every id ever given.
    pub fn next_id(&self) -> i32 {
        self.next_id
    }

    /// `next_id` once `id` is given; a world's own unconfirmed clans' negative ids move it not at all.
    fn given(&mut self, id: i32) {
        self.next_id = self.next_id.max(id.wrapping_add(1));
    }

    pub fn set_next_id(&mut self, id: i32) {
        self.next_id = id;
    }

    fn index(&self, id: i32) -> Option<usize> {
        self.clans.iter().position(|c| c.id == id)
    }

    pub fn clan(&self, id: i32) -> Option<Rc<Clan>> {
        self.index(id).map(|i| self.clans[i].clone())
    }

    /// `ClanManager.getClan`: the first clan named or tagged so, ignoring case (ClanManager.java:72-80).
    pub fn by_name_or_tag(&self, s: &str) -> Option<Rc<Clan>> {
        self.clans.iter().find(|c| equals_ignore_case(&c.name, s) || equals_ignore_case(&c.tag, s)).cloned()
    }

    /// The clan with a member of this name, as `checkAndAttachToClan` finds it (ClanManager.java:82-93).
    pub fn clan_of(&self, username: &str) -> Option<Rc<Clan>> {
        self.clans.iter().find(|c| c.member(username).is_some()).cloned()
    }

    /// The state as it stands, its own from here on.
    pub fn copy(&self) -> ClanState {
        self.clone()
    }

    /// The clan `e` applied to at `version`, as this state holds it and as `e` holds it: what `e.clan().version = v`
    /// does to the one clan both hold (`SharedClans.received`). A clan `e` took out of the state changes in `e` alone.
    pub fn set_version(&mut self, e: &mut Effect, version: i32) {
        match self.clans.iter().position(|c| Rc::ptr_eq(c, &e.clan)) {
            Some(i) => {
                Rc::make_mut(&mut self.clans[i]).version = version;
                e.clan = self.clans[i].clone();
            }
            None => Rc::make_mut(&mut e.clan).version = version,
        }
    }

    /// A loaded clan, appended as `loadClans` appends it (ClanManager.java:121-157).
    pub fn load(&mut self, c: Clan) {
        self.given(c.id);
        self.clans.push(Rc::new(c));
    }

    /// Why `op` cannot apply to this state, or none when it can: what two worlds may race on. The checks of the
    /// handlers that make each op (names, ranks, settings) are theirs; these are only the ones another world's
    /// change can break between them and the deployment's record. A clan with no leader, as upstream's boot loads
    /// one whose leader lost the rank (ClanManager.java:144-146), refuses every rank and settings change.
    /// A rank change's checks are in the order of the handler's, then `updateRankPlayer`'s
    /// (InterfaceOptionHandler.java:448-463, Clan.java:84-91).
    pub fn refusal(&self, op: &ClanOp) -> Option<&'static str> {
        match op {
            ClanOp::Create { name, tag, leader, .. } => {
                if self.by_name_or_tag(name).is_some() || self.by_name_or_tag(tag).is_some() {
                    Some(NAME_TAKEN)
                } else if self.clan_of(leader).is_some() {
                    Some(IN_A_CLAN)
                } else {
                    None
                }
            }
            ClanOp::Join { clan, username, .. } => match self.clan(*clan) {
                None => Some(NO_SUCH_CLAN),
                Some(c) if c.members.len() >= MAX_SIZE => Some(FULL),
                Some(_) if self.clan_of(username).is_some() => Some(JOINER_IN_A_CLAN),
                Some(_) => None,
            },
            ClanOp::Leave { clan, username } => match self.clan(*clan) {
                Some(c) if c.member(username).is_some() => None,
                _ => Some(NOT_A_MEMBER),
            },
            ClanOp::Rank { clan, actor, username, rank } => {
                let Some(c) = self.clan(*clan) else { return Some(NOT_A_MEMBER) };
                let Some(leader) = c.leader().filter(|l| equals_ignore_case(&l.username, actor)) else {
                    return Some(NOT_THE_LEADER);
                };
                // The leader is tested ignoring case, as the member is found, a deliberate deviation (design §2, U14).
                if equals_ignore_case(&leader.username, username) {
                    return Some(ALREADY_THE_LEADER);
                }
                match c.member(username) {
                    None => Some(NOT_A_MEMBER),
                    Some(m) if m.rank == *rank => Some(UNCHANGED),
                    Some(_) => None,
                }
            }
            ClanOp::Settings { clan, actor, .. } => match self.clan(*clan) {
                Some(c) if c.leader().is_some_and(|l| l.username == *actor) => None,
                _ => Some(NOT_THE_LEADER),
            },
            ClanOp::Chat { clan, .. } => self.clan(*clan).is_none().then_some(NO_SUCH_CLAN),
        }
    }

    /// The state's own clan with this id, to change; none is upstream's null, which its next read throws on.
    fn own(&mut self, id: i32) -> Result<(usize, &mut Clan), Fault> {
        let i = self.index(id).ok_or_else(Fault::null_pointer)?;
        Ok((i, Rc::make_mut(&mut self.clans[i])))
    }

    /// Applies `op`, which [`ClanState::refusal`] accepts: what upstream's `Clan` methods do to the clan
    /// (Clan.java:27-116, InterfaceOptionHandler.java:395-410, :466-500), without the messages, which are the
    /// caller's. A made clan takes `id`. An op `refusal` does not accept throws where upstream's reads a null,
    /// what it changed before that staying changed.
    pub fn apply(&mut self, op: ClanOp, id: i32) -> Result<Effect, Fault> {
        match &op {
            ClanOp::Create { name, tag, leader, .. } => {
                let mut clan = Clan::new(id, name.clone(), tag.clone());
                // Clan.addPlayer's first member leads, and every setting starts at 1 (Clan.java:34-38).
                clan.members.push(Member { username: leader.clone(), rank: LEADER, kills: 0, deaths: 0 });
                clan.leader = Some(0);
                clan.settings = [1; 3];
                clan.version = 1;
                let clan = Rc::new(clan);
                self.clans.push(clan.clone());
                self.given(id);
                Ok(Effect::of(op, clan))
            }
            ClanOp::Join { clan, username, .. } => {
                let (i, c) = self.own(*clan)?;
                c.members.push(Member { username: username.clone(), rank: NORMAL, kills: 0, deaths: 0 });
                c.version = c.version.wrapping_add(1);
                Ok(Effect::of(op, self.clans[i].clone()))
            }
            ClanOp::Leave { clan, username } => {
                // Clan.removePlayer (Clan.java:53-80): the first remaining member leads after a leader leaves.
                let (i, c) = self.own(*clan)?;
                let at = c.member_index(username);
                let removed = at.map(|at| c.members.remove(at));
                c.version = c.version.wrapping_add(1);
                if !c.members.is_empty() {
                    let leader = c.leader.ok_or_else(Fault::null_pointer)?;
                    // The leader is read where it stood before the member went.
                    let leader_left = match (&removed, at) {
                        (Some(gone), Some(at)) if at == leader => equals_ignore_case(&gone.username, username),
                        (_, at) => {
                            let now = if at.is_some_and(|at| at < leader) { leader - 1 } else { leader };
                            c.leader = Some(now);
                            equals_ignore_case(&c.members[now].username, username)
                        }
                    };
                    if leader_left {
                        c.leader = Some(0);
                        c.members[0].rank = LEADER;
                    }
                    let clan = self.clans[i].clone();
                    return Ok(Effect { op, clan, removed, leader_left, deleted: false });
                }
                let clan = self.clans.remove(i);
                Ok(Effect { op, clan, removed, leader_left: false, deleted: true })
            }
            ClanOp::Rank { clan, actor, username, rank } => {
                // Clan.updateRankPlayer (Clan.java:82-116): a rank of 1 passes the lead.
                let (i, c) = self.own(*clan)?;
                let m = c.member_index(username);
                if *rank == LEADER {
                    let a = c.member_index(actor).ok_or_else(Fault::null_pointer)?;
                    c.members[a].rank = NORMAL;
                    c.leader = m;
                    c.members[m.ok_or_else(Fault::null_pointer)?].rank = LEADER;
                } else {
                    c.members[m.ok_or_else(Fault::null_pointer)?].rank = *rank;
                }
                c.version = c.version.wrapping_add(1);
                Ok(Effect::of(op, self.clans[i].clone()))
            }
            ClanOp::Settings { clan, setting, state, .. } => {
                let (i, c) = self.own(*clan)?;
                if (0..=2).contains(setting) {
                    c.settings[*setting as usize] = *state;
                }
                c.version = c.version.wrapping_add(1);
                Ok(Effect::of(op, self.clans[i].clone()))
            }
            // A chat of no clan, which `refusal` does not accept, throws here.
            ClanOp::Chat { clan, .. } => {
                let clan = self.clan(*clan).ok_or_else(Fault::null_pointer)?;
                Ok(Effect::of(op, clan))
            }
        }
    }
}
