//! A party.

use super::Player;
use crate::event::EventId;
use crate::model::PlayerId;
use std::cell::RefCell;
use std::rc::Rc;

/// `Constants.MAX_PARTY_SIZE` (Constants.java:85).
pub const MAX_SIZE: usize = 5;
/// `PartyRank`: normal, leader, general (PartyRank.java:4-8).
pub const NORMAL: i32 = 0;
pub const LEADER: i32 = 1;
pub const GENERAL: i32 = 2;

/// A party object, which its members share: two players are in one party exactly when [`Party::same`] says so.
pub type PartyRef = Rc<RefCell<Party>>;
/// A member object: the party's list and its leader may name one member.
pub type MemberRef = Rc<RefCell<Member>>;

/// A party, upstream's `Party` (content/party/Party.java): kept in memory only, its store calls commented out
/// (PartyManager.java:41-55). Its id and points are never set, so both stay 0.
#[derive(Debug, Default)]
pub struct Party {
    pub id: i32,
    pub name: Option<String>,
    pub tag: Option<String>,
    pub leader: Option<MemberRef>,
    pub members: Vec<MemberRef>,
    /// Kick, invite and search-join, each 0 when a party is made, all 1 once its first member joins
    /// (Party.java:34-38).
    pub settings: [i32; 3],
    pub points: i32,
    /// The world feed's key for it, which the hosted engine compares parties by; 0 until the feed gives it one.
    pub feed_key: i32,
    /// Content's view of the party (`Party.content`), made on first use so that two views of one party are one
    /// object (content/party/Party.java:20-29): its handle's bits.
    pub content: Option<u64>,
}

/// `PartyPlayer` (content/party/PartyPlayer.java): the member's name and its player while it is attached, which the
/// member holds ([`crate::model::arena`]). Loot and experience sharing are switched only by the leader's commands
/// (RegularPlayer.java:779-811).
#[derive(Debug)]
pub struct Member {
    pub username: String,
    pub player: Option<PlayerId>,
    pub rank: i32,
    pub share_loot: i32,
    pub share_exp: i32,
}

impl Member {
    pub fn new(username: impl Into<String>) -> MemberRef {
        Rc::new(RefCell::new(Member { username: username.into(), player: None, rank: 0, share_loot: 0, share_exp: 0 }))
    }

    /// `isOnline` (PartyPlayer.java:44-46); `player` is this member's, read from the arena.
    pub fn online(&self, player: Option<&Player>) -> bool {
        player.is_some_and(|p| !p.unregistering)
    }
}

/// `PartyInvite` (content/party/PartyInvite.java): its timeout, the "Party Invite" event. The invite holds both
/// players.
#[derive(Debug)]
pub struct Invite {
    pub inviter: PlayerId,
    pub invited: PlayerId,
    pub timeout: Option<EventId>,
}

impl Invite {
    pub fn new(inviter: PlayerId, invited: PlayerId) -> Invite {
        Invite { inviter, invited, timeout: None }
    }
}

impl Party {
    pub fn new() -> PartyRef {
        Rc::new(RefCell::new(Party::default()))
    }

    /// `a.party == b.party`: the same party object, or both none.
    pub fn same(a: &Option<PartyRef>, b: &Option<PartyRef>) -> bool {
        match (a, b) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }

    /// `getPlayer`: the first member of the name, ignoring case (Party.java:140-147).
    pub fn member(&self, username: &str) -> Option<MemberRef> {
        self.members.iter().find(|m| fastrsc_java::string::equals_ignore_case(&m.borrow().username, username)).cloned()
    }

    /// `isAllowed` (Party.java:232-243): a setting of 0 lets anyone, 1 the leader, 2 or 3 the leader or a general;
    /// read on the asking player's own party. `None` where upstream throws a `NullPointerException`: the rank is
    /// asked of a party that has no member of the player's name.
    pub fn allowed(&self, setting: usize, p: &Player) -> Option<bool> {
        let Some(own) = &p.party else { return Some(false) };
        let rank = || own.borrow().member(&p.username).map(|m| m.borrow().rank);
        match self.settings[setting] {
            0 => Some(true),
            1 => Some(rank()? == LEADER),
            2 | 3 => {
                let rank = rank()?;
                Some(rank == LEADER || rank == GENERAL)
            }
            _ => Some(false),
        }
    }
}
