//! `fastrsc.backbone.social.Wire`: what the backbone's messages carry on the bus, and how each is written: all data,
//! so it can cross a process. Each body is what Java's `DataOutputStream` writes of it, byte for byte, so worlds of
//! the two servers share one bus.

use crate::bus::message::{ALL_WORLDS, Message};
use fastrsc_server::fault::{Fault, Kind};
use fastrsc_server::market::auction_news::AuctionNews;
use fastrsc_server::market::auction_store::{Auction, Claim};
use fastrsc_server::persist::character_store::{AccountState, Rename, UserFlags};
use fastrsc_server::player::word_filter::Kind as Words;
use fastrsc_server::social::clan_op::ClanOp;
use fastrsc_server::social::map_session::MapSession;
use fastrsc_server::social::notice::{Channel, Notice, SocialChange};
use fastrsc_server::social::staff_order::{
    AccountChanged, AuctionDelete, CharacterEdit, CharacterMade, FilterWordsChanged, Held, IpSanctioned,
    IpSanctionsCleared, IpSanctionsReloaded, Listed, RenameParked, StaffOrder, Told,
};
use fastrsc_server::staff::staff_edit::{In, StaffEdit, write_utf};

/// A player's presence, keyed by its username hash at its session's epoch; retired at logout.
pub const PRESENCE: i32 = 1;
/// A notice for every world's players.
pub const NOTICE_ALL: i32 = 2;
/// A notice for one player, sent to the world it is on.
pub const NOTICE_ONE: i32 = 3;
/// An account made, or its group changed in a realm.
pub const ACCOUNT: i32 = 4;
/// A clan op with the deployment's verdict on it, to every clan world, the sender too.
pub const CLAN: i32 = 5;
/// A clan invitation, to the world the invited player is on.
pub const CLAN_INVITE: i32 = 6;
/// A line for one player from a clan world, to the world that player is on.
pub const CLAN_NOTE: i32 = 7;
/// A staff order, to every other world: those of its realm apply it.
pub const STAFF: i32 = 8;
/// A realm's auction house rows, or a sale's lines for its seller (docs/auction-house.md §3).
pub const AUCTION: i32 = 9;
/// A website session ended or its scope changed, for every process's map links (docs/2026-11-24-world-map.md §7.2).
/// A deliberate deviation (design §2, D-map-link).
pub const MAP_SESSION: i32 = 10;
/// A direct login of a character another world holds for a map login, to that world: its player logged out if a map
/// control plays it (docs/2026-11-24-world-map.md §7.8). A deliberate deviation (design §2, D-map-control).
pub const MAP_YIELD: i32 = 11;
/// A change one session made to its name's friends, ignores or privacy, to every world, the sender too: the name's
/// hash first, so a login reads the name's changes since its stored ones from the bus's table; then the number of the
/// sender's session that made it, and the change as a notice for the name carries it. Its place on the bus orders it among the name's changes.
/// A deliberate deviation (design §2, D-socials-every-realm).
pub const SOCIALS: i32 = 15;

/// A player online on another world, as its world replicates it: what a peer reads, its friends' and ignores' hashes
/// sorted, whether its world has clans (where it shows online to its clan), and its world's realm, in which its
/// session's epoch counts: a name is online once in each realm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Presence {
    pub hash: i64,
    pub epoch: i64,
    pub world: i32,
    pub instance: i64,
    pub world_name: String,
    pub username: String,
    pub former_name: String,
    pub block_private: i32,
    pub r#mod: bool,
    pub elevated: bool,
    pub icon: i32,
    pub index: i32,
    pub friends: Vec<i64>,
    pub ignores: Vec<i64>,
    pub clans: bool,
    pub realm: i32,
}

impl Presence {
    /// Every field but the world, its instance and name and the realm.
    pub fn same_as(&self, o: Option<&Presence>) -> bool {
        o.is_some_and(|o| {
            self.hash == o.hash
                && self.epoch == o.epoch
                && self.block_private == o.block_private
                && self.r#mod == o.r#mod
                && self.elevated == o.elevated
                && self.icon == o.icon
                && self.index == o.index
                && self.username == o.username
                && self.former_name == o.former_name
                && self.friends == o.friends
                && self.ignores == o.ignores
                && self.clans == o.clans
        })
    }
}

/// A clan op as the deployment's record decided it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClanMessage {
    pub op: ClanOp,
    pub accepted: bool,
    pub clan: i32,
    pub version: i32,
}

/// `ClanBook.invite`'s invitation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClanInvite {
    pub inviter: String,
    pub inviter_group: i32,
    pub invited: String,
}

/// `ClanBook.note`'s line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClanNote {
    pub to: String,
    pub kind: i32,
    pub text: String,
}

/// A staff order and the realm whose worlds it is for, "" for every realm's: a deployment-wide ban, and a rename,
/// whose name is the identity's in every realm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Staff {
    pub realm: String,
    pub order: StaffOrder,
}

/// An account made, for every world's account index: its rank the group, the account's in every realm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub realm: String,
    pub username: String,
    pub former_name: String,
    pub group_id: i32,
}

/// A body that does not read as its kind: `java.io.UncheckedIOException` for bytes that end early or do not decode,
/// `IllegalArgumentException` for a kind of op this server does not have (a newer server's).
pub type Unread = Fault;

/// Whether a failure to read is an op this server does not have (`IllegalArgumentException`).
pub fn unknown(e: &Unread) -> bool {
    e.exception == "java.lang.IllegalArgumentException"
}

/// `DataOutputStream` over a byte array.
#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    fn byte(&mut self, v: i32) {
        self.0.push(v as u8);
    }

    fn boolean(&mut self, v: bool) {
        self.0.push(u8::from(v));
    }

    fn short(&mut self, v: i32) {
        self.0.extend_from_slice(&(v as i16).to_be_bytes());
    }

    fn int(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }

    fn long(&mut self, v: i64) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }

    fn utf(&mut self, s: &str) -> Result<(), Fault> {
        write_utf(&mut self.0, s)
    }

    /// A string or null: whether it is there, then it.
    fn string(&mut self, s: Option<&str>) -> Result<(), Fault> {
        self.boolean(s.is_some());
        if let Some(s) = s {
            self.utf(s)?;
        }
        Ok(())
    }

    /// A string of any length, as UTF-8 bytes after their count: a listing's buyers grow past `writeUTF`'s 65,535.
    fn text(&mut self, s: &str) {
        self.int(s.len() as i32);
        self.0.extend_from_slice(s.as_bytes());
    }

    fn lines(&mut self, lines: &[String]) -> Result<(), Fault> {
        self.short(lines.len() as i32);
        for l in lines {
            self.utf(l)?;
        }
        Ok(())
    }

    fn longs(&mut self, v: &[i64]) {
        self.int(v.len() as i32);
        for &l in v {
            self.long(l);
        }
    }

    /// The user's flags: a byte of which are set (1 the mute's end, 2 the global mute's, 4 the shadow mute), then
    /// each.
    fn flags(&mut self, f: &UserFlags) {
        self.byte(
            i32::from(f.mute_expires.is_some())
                | if f.global_mute.is_some() { 2 } else { 0 }
                | if f.shadow_mute.is_some() { 4 } else { 0 },
        );
        if let Some(v) = f.mute_expires {
            self.long(v);
        }
        if let Some(v) = f.global_mute {
            self.long(v);
        }
        if let Some(v) = f.shadow_mute {
            self.boolean(v);
        }
        self.boolean(f.map_hidden);
    }
}

/// The stream's own failure (`IOException`) as `UncheckedIOException` wraps it; any other passes as it is.
fn unchecked(e: Fault) -> Fault {
    if !e.exception.starts_with("java.io.") {
        return e;
    }
    let message = match &e.message {
        Some(m) => format!("{}: {m}", e.exception),
        None => e.exception.to_string(),
    };
    Fault::new(Kind::Runtime, "java.io.UncheckedIOException", Some(message))
}

struct Read<'a>(In<'a>);

impl<'a> Read<'a> {
    fn byte(&mut self) -> Result<i32, Fault> {
        Ok(i32::from(self.0.byte()?))
    }

    fn boolean(&mut self) -> Result<bool, Fault> {
        self.0.boolean()
    }

    fn short(&mut self) -> Result<i32, Fault> {
        Ok(i32::from(self.0.short()?))
    }

    fn int(&mut self) -> Result<i32, Fault> {
        self.0.int()
    }

    fn long(&mut self) -> Result<i64, Fault> {
        self.0.long()
    }

    fn utf(&mut self) -> Result<String, Fault> {
        self.0.utf()
    }

    fn available(&self) -> usize {
        self.0.remaining()
    }

    fn string(&mut self) -> Result<Option<String>, Fault> {
        Ok(if self.boolean()? { Some(self.utf()?) } else { None })
    }

    fn text(&mut self) -> Result<String, Fault> {
        let n = self.int()?;
        let n = usize::try_from(n)
            .map_err(|_| Fault::new(Kind::Runtime, "java.lang.NegativeArraySizeException", Some(n.to_string())))?;
        Ok(java_utf8(self.0.bytes(n)?))
    }

    fn lines(&mut self) -> Result<Vec<String>, Fault> {
        let mut out = Vec::new();
        let mut n = self.short()?;
        while n > 0 {
            out.push(self.utf()?);
            n -= 1;
        }
        Ok(out)
    }

    fn longs(&mut self) -> Result<Vec<i64>, Fault> {
        let n = self.int()?;
        let n = usize::try_from(n)
            .map_err(|_| Fault::new(Kind::Runtime, "java.lang.NegativeArraySizeException", Some(n.to_string())))?;
        (0..n).map(|_| self.long()).collect()
    }

    fn flags(&mut self) -> Result<UserFlags, Fault> {
        let set = self.byte()?;
        let mute_expires = if set & 1 != 0 { Some(self.long()?) } else { None };
        let global_mute = if set & 2 != 0 { Some(self.long()?) } else { None };
        let shadow_mute = if set & 4 != 0 { Some(self.boolean()?) } else { None };
        Ok(UserFlags { mute_expires, global_mute, shadow_mute, map_hidden: self.boolean()? })
    }
}

/// `new String(b, UTF_8)`: bytes that do not decode are replaced as the JDK replaces them (`String.decodeUTF8_UTF16`),
/// which is not always as `String::from_utf8_lossy` does: a surrogate's three bytes are one U+FFFD, and so is a
/// sequence cut at the end.
fn java_utf8(src: &[u8]) -> String {
    const REPL: char = '\u{FFFD}';
    let cont = |b: u8| b & 0xc0 == 0x80;
    let at = |c: u32| char::from_u32(c).unwrap_or(REPL);
    let sl = src.len();
    let mut out = String::with_capacity(sl);
    let mut sp = 0;
    while sp < sl {
        let b1 = src[sp];
        sp += 1;
        match b1 {
            0x00..=0x7f => out.push(char::from(b1)),
            0xc2..=0xdf => {
                if sp < sl {
                    let b2 = src[sp];
                    if cont(b2) {
                        out.push(at(u32::from(b1 & 0x1f) << 6 | u32::from(b2 & 0x3f)));
                        sp += 1;
                    } else {
                        out.push(REPL);
                    }
                    continue;
                }
                out.push(REPL);
                break;
            }
            0xe0..=0xef => {
                let malformed_2 = |b2: u8| (b1 == 0xe0 && b2 & 0xe0 == 0x80) || !cont(b2);
                if sp + 1 < sl {
                    let (b2, b3) = (src[sp], src[sp + 1]);
                    if malformed_2(b2) {
                        out.push(REPL);
                    } else if !cont(b3) {
                        out.push(REPL);
                        sp += 1;
                    } else {
                        // a surrogate is no char: one U+FFFD for its three bytes
                        out.push(at(u32::from(b1 & 0x0f) << 12 | u32::from(b2 & 0x3f) << 6 | u32::from(b3 & 0x3f)));
                        sp += 2;
                    }
                    continue;
                }
                out.push(REPL);
                if sp < sl && malformed_2(src[sp]) {
                    continue;
                }
                break;
            }
            0xf0..=0xf7 => {
                let malformed_2 = |b2: u8| {
                    b1 > 0xf4
                        || (b1 == 0xf0 && !(0x90..=0xbf).contains(&b2))
                        || (b1 == 0xf4 && b2 & 0xf0 != 0x80)
                        || !cont(b2)
                };
                if sp + 2 < sl {
                    let (b2, b3, b4) = (src[sp], src[sp + 1], src[sp + 2]);
                    let uc = u32::from(b1 & 0x07) << 18
                        | u32::from(b2 & 0x3f) << 12
                        | u32::from(b3 & 0x3f) << 6
                        | u32::from(b4 & 0x3f);
                    if !cont(b2) || !cont(b3) || !cont(b4) || !(0x1_0000..=0x10_ffff).contains(&uc) {
                        out.push(REPL);
                        if !malformed_2(b2) {
                            sp += if cont(b3) { 2 } else { 1 };
                        }
                    } else {
                        out.push(at(uc));
                        sp += 3;
                    }
                    continue;
                }
                out.push(REPL);
                if b1 > 0xf4 || (sp < sl && malformed_2(src[sp])) {
                    continue;
                }
                sp += 1;
                if sp < sl && !cont(src[sp]) {
                    continue;
                }
                break;
            }
            _ => out.push(REPL),
        }
    }
    out
}

fn write(w: impl FnOnce(&mut Out) -> Result<(), Fault>) -> Result<Vec<u8>, Fault> {
    let mut out = Out(Vec::with_capacity(64));
    w(&mut out).map_err(unchecked)?;
    Ok(out.0)
}

fn read<T>(b: &[u8], r: impl FnOnce(&mut Read<'_>) -> Result<T, Fault>) -> Result<T, Unread> {
    r(&mut Read(In::new(b))).map_err(unchecked)
}

pub fn clan(c: &ClanMessage) -> Result<Vec<u8>, Fault> {
    write(|out| {
        match &c.op {
            ClanOp::Create { clan, name, tag, leader } => {
                out.byte(0);
                out.int(*clan);
                out.utf(name)?;
                out.utf(tag)?;
                out.utf(leader)?;
            }
            ClanOp::Join { clan, username, group, .. } => {
                out.byte(1);
                out.int(*clan);
                out.utf(username)?;
                out.int(*group);
            }
            ClanOp::Leave { clan, username } => {
                out.byte(2);
                out.int(*clan);
                out.utf(username)?;
            }
            ClanOp::Rank { clan, actor, username, rank } => {
                out.byte(3);
                out.int(*clan);
                out.utf(actor)?;
                out.utf(username)?;
                out.int(*rank);
            }
            ClanOp::Settings { clan, actor, setting, state } => {
                out.byte(4);
                out.int(*clan);
                out.utf(actor)?;
                out.int(*setting);
                out.int(*state);
            }
            ClanOp::Chat { clan, from, from_group, text, .. } => {
                out.byte(5);
                out.int(*clan);
                out.utf(from)?;
                out.int(*from_group);
                out.utf(text)?;
            }
        }
        out.boolean(c.accepted);
        out.int(c.clan);
        out.int(c.version);
        // After every field an older server reads, which passes over what follows.
        match &c.op {
            ClanOp::Join { preferred_icon, .. } => out.int(*preferred_icon),
            ClanOp::Chat { from_preferred_icon, .. } => out.int(*from_preferred_icon),
            _ => {}
        }
        Ok(())
    })
}

pub fn read_clan(b: &[u8]) -> Result<ClanMessage, Unread> {
    read(b, |r| {
        let mut op = match r.byte()? {
            0 => ClanOp::Create { clan: r.int()?, name: r.utf()?, tag: r.utf()?, leader: r.utf()? },
            1 => ClanOp::Join { clan: r.int()?, username: r.utf()?, group: r.int()?, preferred_icon: -1 },
            2 => ClanOp::Leave { clan: r.int()?, username: r.utf()? },
            3 => ClanOp::Rank { clan: r.int()?, actor: r.utf()?, username: r.utf()?, rank: r.int()? },
            4 => ClanOp::Settings { clan: r.int()?, actor: r.utf()?, setting: r.int()?, state: r.int()? },
            5 => ClanOp::Chat {
                clan: r.int()?,
                from: r.utf()?,
                from_group: r.int()?,
                from_preferred_icon: -1,
                text: r.utf()?,
            },
            _ => return Err(Fault::illegal_argument("not a clan op")),
        };
        let accepted = r.boolean()?;
        let clan = r.int()?;
        let version = r.int()?;
        // A join's or a line's chosen icon follows; an older server's has none.
        if r.available() > 0 {
            let icon = r.int()?;
            match &mut op {
                ClanOp::Join { preferred_icon, .. } => *preferred_icon = icon,
                ClanOp::Chat { from_preferred_icon, .. } => *from_preferred_icon = icon,
                _ => {}
            }
        }
        Ok(ClanMessage { op, accepted, clan, version })
    })
}

pub fn clan_invite(i: &ClanInvite) -> Result<Vec<u8>, Fault> {
    write(|out| {
        out.utf(&i.inviter)?;
        out.int(i.inviter_group);
        out.utf(&i.invited)
    })
}

pub fn read_clan_invite(b: &[u8]) -> Result<ClanInvite, Unread> {
    read(b, |r| Ok(ClanInvite { inviter: r.utf()?, inviter_group: r.int()?, invited: r.utf()? }))
}

pub fn clan_note(n: &ClanNote) -> Result<Vec<u8>, Fault> {
    write(|out| {
        out.utf(&n.to)?;
        out.byte(n.kind);
        out.utf(&n.text)
    })
}

pub fn read_clan_note(b: &[u8]) -> Result<ClanNote, Unread> {
    read(b, |r| Ok(ClanNote { to: r.utf()?, kind: r.byte()?, text: r.utf()? }))
}

fn listed_ordinal(l: Listed) -> i32 {
    match l {
        Listed::Added => 0,
        Listed::Removed => 1,
        Listed::Untouched => 2,
    }
}

fn words_ordinal(k: Words) -> i32 {
    match k {
        Words::Bad => 0,
        Words::Good => 1,
        Words::Alert => 2,
    }
}

pub fn staff(s: &Staff) -> Result<Vec<u8>, Fault> {
    write(|out| {
        out.utf(&s.realm)?;
        match &s.order {
            StaffOrder::CharacterMade(m) => {
                out.byte(2);
                out.long(m.id);
                out.utf(&m.username)?;
                out.int(m.group_id);
                out.string(Some(&m.login_ip))?;
                out.string(Some(&m.creation_ip))?;
                out.long(m.login_date);
                out.int(m.total_level);
            }
            StaffOrder::IpSanctioned(i) => {
                out.byte(4);
                out.boolean(i.mute);
                out.utf(&i.host)?;
                out.long(i.until);
                out.byte(listed_ordinal(i.list));
                out.long(i.version);
                out.int(i.world);
            }
            StaffOrder::IpSanctionsCleared(c) => {
                out.byte(5);
                out.boolean(c.mute);
                out.long(c.version);
            }
            StaffOrder::IpSanctionsReloaded(r) => {
                out.byte(6);
                out.boolean(r.mute);
                out.long(r.version);
            }
            StaffOrder::AccountChanged(a) => {
                out.byte(7);
                let st = &a.state;
                out.long(st.id);
                out.utf(&st.username)?;
                out.utf(&st.former_name)?;
                out.int(st.rank);
                out.long(st.version);
                out.long(st.banned);
                out.flags(&st.flags);
                out.string(a.previous_name.as_deref())?;
                // A kick's world and epoch where an older server reads them: a session read for anything else is
                // after them, which it does not read.
                out.int(if a.kick { a.held_world } else { 0 });
                out.long(if a.kick { a.held_epoch } else { 0 });
                out.int(a.held_world);
                out.long(a.held_epoch);
                out.int(a.world);
                out.lines(&a.lines)?;
                out.boolean(a.unregister_later);
                out.boolean(a.log_out);
                out.short(a.also_kicked.len() as i32);
                for h in &a.also_kicked {
                    out.int(h.world);
                    out.long(h.epoch);
                }
            }
            StaffOrder::RenameParked(p) => {
                out.byte(8);
                let r = &p.rename;
                out.long(r.character_id);
                out.utf(&r.old_name)?;
                out.utf(&r.new_name)?;
                out.utf(&r.former_name)?;
                out.long(r.former_hash);
                out.int(r.change_type);
                out.long(r.time_sec);
                out.string(Some(&r.who_changed))?;
                out.string(Some(&r.reason))?;
                out.int(p.held_world);
                out.long(p.held_epoch);
                out.lines(&p.lines)?;
                out.utf(&p.issuer)?;
            }
            StaffOrder::Told(t) => {
                out.byte(9);
                out.utf(&t.username)?;
                out.lines(&t.lines)?;
            }
            StaffOrder::FilterWordsChanged(f) => {
                out.byte(10);
                out.byte(words_ordinal(f.kind));
                out.lines(&f.removed)?;
                out.lines(&f.added)?;
                out.long(f.version);
                out.int(f.world);
            }
            StaffOrder::CharacterEdit(e) => {
                out.byte(11);
                out.utf(&e.request_id)?;
                out.int(e.attempt);
                out.int(e.world);
                out.long(e.epoch);
                out.long(e.character_id);
                out.utf(&e.username)?;
                out.utf(&e.issuer_name)?;
                out.int(e.issuer_group);
                out.boolean(e.own);
                e.edit.write(&mut out.0)?;
            }
            StaffOrder::AuctionDelete(d) => {
                out.byte(12);
                out.utf(&d.request_id)?;
                out.int(d.world);
                out.utf(&d.issuer_name)?;
                out.int(d.issuer_group);
                out.int(d.auction);
                out.int(d.version);
            }
        }
        Ok(())
    })
}

/// A string Java may write as null, which the engine's record has none of: "".
fn or_empty(s: Option<String>) -> String {
    s.unwrap_or_default()
}

pub fn read_staff(b: &[u8]) -> Result<Staff, Unread> {
    read(b, |r| {
        let realm = r.utf()?;
        let order = match r.byte()? {
            // Its realm is the envelope's.
            2 => StaffOrder::CharacterMade(CharacterMade {
                id: r.long()?,
                username: r.utf()?,
                group_id: r.int()?,
                login_ip: or_empty(r.string()?),
                creation_ip: or_empty(r.string()?),
                login_date: r.long()?,
                total_level: r.int()?,
                realm: realm.clone(),
            }),
            // An older server's IP orders end before the version and the world: none, applied as they come.
            4 => {
                let mute = r.boolean()?;
                let host = r.utf()?;
                let until = r.long()?;
                let list = match r.byte()? {
                    0 => Listed::Added,
                    1 => Listed::Removed,
                    2 => Listed::Untouched,
                    n => {
                        return Err(Fault::new(
                            Kind::Runtime,
                            "java.lang.ArrayIndexOutOfBoundsException",
                            Some(format!("Index {n} out of bounds for length 3")),
                        ));
                    }
                };
                let version = if r.available() > 0 { r.long()? } else { 0 };
                let world = if r.available() > 0 { r.int()? } else { 0 };
                StaffOrder::IpSanctioned(IpSanctioned { mute, host, until, list, version, world })
            }
            5 => {
                let mute = r.boolean()?;
                StaffOrder::IpSanctionsCleared(IpSanctionsCleared {
                    mute,
                    version: if r.available() > 0 { r.long()? } else { 0 },
                })
            }
            6 => {
                let mute = r.boolean()?;
                StaffOrder::IpSanctionsReloaded(IpSanctionsReloaded {
                    mute,
                    version: if r.available() > 0 { r.long()? } else { 0 },
                })
            }
            7 => {
                let id = r.long()?;
                let username = r.utf()?;
                let former_name = r.utf()?;
                let rank = r.int()?;
                let version = r.long()?;
                let banned = r.long()?;
                let state = AccountState { id, username, former_name, rank, version, banned, flags: r.flags()? };
                let previous_name = r.string()?;
                let kick_world = r.int()?;
                let kick_epoch = r.long()?;
                if r.available() == 0 {
                    // An older server's: a session read only for a kick, no lines, its world unknown.
                    return Ok(Staff {
                        realm,
                        order: StaffOrder::AccountChanged(AccountChanged {
                            state,
                            previous_name,
                            held_world: kick_world,
                            held_epoch: kick_epoch,
                            kick: kick_world != 0,
                            lines: Vec::new(),
                            world: -1,
                            unregister_later: false,
                            log_out: false,
                            also_kicked: Vec::new(),
                        }),
                    });
                }
                let held_world = r.int()?;
                let held_epoch = r.long()?;
                let world = r.int()?;
                let lines = r.lines()?;
                // A server from before the later unregister: none.
                let unregister_later = r.available() > 0 && r.boolean()?;
                // A server from before the self-service logout: a kick.
                let log_out = r.available() > 0 && r.boolean()?;
                let mut also_kicked = Vec::new();
                let mut n = if r.available() > 0 { r.short()? } else { 0 };
                while n > 0 {
                    also_kicked.push(Held { world: r.int()?, epoch: r.long()? });
                    n -= 1;
                }
                StaffOrder::AccountChanged(AccountChanged {
                    state,
                    previous_name,
                    held_world,
                    held_epoch,
                    kick: kick_world != 0,
                    lines,
                    world,
                    unregister_later,
                    log_out,
                    also_kicked,
                })
            }
            8 => {
                let rename = Rename {
                    character_id: r.long()?,
                    old_name: r.utf()?,
                    new_name: r.utf()?,
                    former_name: r.utf()?,
                    former_hash: r.long()?,
                    change_type: r.int()?,
                    time_sec: r.long()?,
                    who_changed: or_empty(r.string()?),
                    reason: or_empty(r.string()?),
                };
                let held_world = r.int()?;
                let held_epoch = r.long()?;
                let lines = r.lines()?;
                // An older server's: no issuer, who is told nothing.
                let issuer = if r.available() > 0 { r.utf()? } else { String::new() };
                StaffOrder::RenameParked(RenameParked { rename, held_world, held_epoch, lines, issuer })
            }
            9 => StaffOrder::Told(Told { username: r.utf()?, lines: r.lines()? }),
            10 => {
                let kind = r.byte()?;
                let kind = match kind {
                    0 => Words::Bad,
                    1 => Words::Good,
                    2 => Words::Alert,
                    _ => return Err(Fault::illegal_argument("not a word list")),
                };
                StaffOrder::FilterWordsChanged(FilterWordsChanged {
                    kind,
                    removed: r.lines()?,
                    added: r.lines()?,
                    version: r.long()?,
                    world: r.int()?,
                })
            }
            11 => StaffOrder::CharacterEdit(CharacterEdit {
                request_id: r.utf()?,
                attempt: r.int()?,
                world: r.int()?,
                epoch: r.long()?,
                character_id: r.long()?,
                username: r.utf()?,
                issuer_name: r.utf()?,
                issuer_group: r.int()?,
                own: r.boolean()?,
                edit: StaffEdit::read(&mut r.0)?,
            }),
            12 => StaffOrder::AuctionDelete(AuctionDelete {
                request_id: r.utf()?,
                world: r.int()?,
                issuer_name: r.utf()?,
                issuer_group: r.int()?,
                auction: r.int()?,
                version: r.int()?,
            }),
            _ => return Err(Fault::illegal_argument("not a staff order")),
        };
        Ok(Staff { realm, order })
    })
}

pub fn presence(p: &Presence) -> Result<Vec<u8>, Fault> {
    write(|out| {
        out.long(p.hash);
        out.long(p.epoch);
        out.int(p.world);
        out.long(p.instance);
        out.utf(&p.world_name)?;
        out.utf(&p.username)?;
        out.utf(&p.former_name)?;
        out.byte(p.block_private);
        out.boolean(p.r#mod);
        out.boolean(p.elevated);
        out.int(p.icon);
        out.int(p.index);
        out.longs(&p.friends);
        out.longs(&p.ignores);
        out.boolean(p.clans);
        out.short(p.realm);
        Ok(())
    })
}

pub fn read_presence(b: &[u8]) -> Result<Presence, Unread> {
    read(b, |r| {
        Ok(Presence {
            hash: r.long()?,
            epoch: r.long()?,
            world: r.int()?,
            instance: r.long()?,
            world_name: r.utf()?,
            username: r.utf()?,
            former_name: r.utf()?,
            block_private: r.byte()?,
            r#mod: r.boolean()?,
            elevated: r.boolean()?,
            icon: r.int()?,
            index: r.int()?,
            friends: r.longs()?,
            ignores: r.longs()?,
            clans: r.boolean()?,
            realm: r.short()?,
        })
    })
}

pub fn account(a: &Account) -> Result<Vec<u8>, Fault> {
    write(|out| {
        out.utf(&a.realm)?;
        out.utf(&a.username)?;
        out.utf(&a.former_name)?;
        out.int(a.group_id);
        Ok(())
    })
}

pub fn read_account(b: &[u8]) -> Result<Account, Unread> {
    read(b, |r| Ok(Account { realm: r.utf()?, username: r.utf()?, former_name: r.utf()?, group_id: r.int()? }))
}

/// `s` on the bus, to every world, the sender's among them: its process's links are ended too.
pub fn map_session(s: &MapSession) -> Result<Message, Fault> {
    Ok(Message::of(
        ALL_WORLDS,
        MAP_SESSION,
        write(|out| {
            out.utf(&s.key)?;
            out.boolean(s.ended);
            out.long(s.at_ms);
            Ok(())
        })?,
    ))
}

/// The name of a character world `world` holds for a map login, to that world alone.
pub fn map_yield(world: i32, name: &str) -> Result<Message, Fault> {
    Ok(Message::of(world, MAP_YIELD, write(|out| out.utf(name))?))
}

pub fn read_map_yield(b: &[u8]) -> Result<String, Unread> {
    read(b, |r| r.utf())
}

/// A change the sender's session numbered `session` made to the name's socials, for every world, the sender too.
pub fn socials(hash: i64, session: i64, change: &SocialChange) -> Result<Message, Fault> {
    let n = notice(hash, &Notice::Socials { username_hash: hash, change: change.clone() })?;
    let mut out = Out(Vec::with_capacity(16 + n.len()));
    out.long(hash);
    out.long(session);
    out.0.extend_from_slice(&n);
    Ok(Message::of(ALL_WORLDS, SOCIALS, out.0))
}

/// A change to a name's socials: the name's hash, the number of the sender's session that made it, the change.
pub fn read_socials(b: &[u8]) -> Result<(i64, i64, SocialChange), Unread> {
    let (hash, session) = read(b, |r| Ok((r.long()?, r.long()?)))?;
    match read_notice(&b[16..])? {
        Notice::Socials { change, .. } => Ok((hash, session, change)),
        _ => Err(unchecked(Fault::illegal_argument("not a social change"))),
    }
}

pub fn read_map_session(b: &[u8]) -> Result<MapSession, Unread> {
    read(b, |r| Ok(MapSession { key: r.utf()?, ended: r.boolean()?, at_ms: r.long()? }))
}

/// A notice, for `to` (0 for every player).
pub fn notice(to: i64, n: &Notice) -> Result<Vec<u8>, Fault> {
    write(|out| {
        out.long(to);
        match n {
            Notice::LoggedIn { username_hash } => {
                out.byte(0);
                out.long(*username_hash);
            }
            Notice::LoggedOut { username_hash, username, former_name } => {
                out.byte(1);
                out.long(*username_hash);
                out.string(Some(username))?;
                out.string(Some(former_name))?;
            }
            Notice::PrivateBlockChanged { username_hash, username, former_name, index } => {
                out.byte(2);
                out.long(*username_hash);
                out.string(Some(username))?;
                out.string(Some(former_name))?;
                out.int(*index);
            }
            Notice::FriendUpdate { about, name, former_name } => {
                out.byte(3);
                out.long(*about);
                out.string(name.as_deref())?;
                out.string(former_name.as_deref())?;
            }
            Notice::PrivateMessage { from, from_name, from_icon, message, from_icon_authentic, from_world } => {
                out.byte(4);
                out.long(*from);
                out.string(Some(from_name))?;
                out.int(*from_icon);
                out.string(Some(message))?;
                out.int(*from_icon_authentic);
                out.int(*from_world);
            }
            Notice::GlobalMessage { channel, from, from_name, from_group, from_preferred_icon, message, .. } => {
                out.byte(5);
                out.byte(match channel {
                    Channel::Global => 0,
                });
                out.long(*from);
                out.utf(from_name)?;
                out.int(*from_group);
                out.utf(message)?;
                // After every field an older server reads.
                out.int(*from_preferred_icon);
            }
            Notice::Socials { username_hash, change } => {
                out.byte(6);
                out.long(*username_hash);
                match change {
                    SocialChange::FriendAdded { hash, name, former_name } => {
                        out.byte(0);
                        out.long(*hash);
                        out.string(Some(name))?;
                        out.string(Some(former_name))?;
                    }
                    SocialChange::FriendRemoved { hash } => {
                        out.byte(1);
                        out.long(*hash);
                    }
                    SocialChange::IgnoreAdded { hash, former_hash } => {
                        out.byte(2);
                        out.long(*hash);
                        out.long(*former_hash);
                    }
                    SocialChange::DelayedIgnoreAdded { hash, expires } => {
                        out.byte(3);
                        out.long(*hash);
                        out.long(*expires);
                    }
                    SocialChange::IgnoreRemoved { hash } => {
                        out.byte(4);
                        out.long(*hash);
                    }
                    SocialChange::PrivacyChanged { setting, value } => {
                        out.byte(5);
                        out.byte(*setting);
                        out.byte(*value);
                    }
                }
            }
        }
        Ok(())
    })
}

/// The notice's recipient: 0 for every player.
pub fn notice_to(b: &[u8]) -> Result<i64, Unread> {
    read(b, |r| r.long())
}

pub fn read_notice(b: &[u8]) -> Result<Notice, Unread> {
    read(b, |r| {
        r.long()?;
        Ok(match r.byte()? {
            0 => Notice::LoggedIn { username_hash: r.long()? },
            1 => Notice::LoggedOut {
                username_hash: r.long()?,
                username: or_empty(r.string()?),
                former_name: or_empty(r.string()?),
            },
            2 => Notice::PrivateBlockChanged {
                username_hash: r.long()?,
                username: or_empty(r.string()?),
                former_name: or_empty(r.string()?),
                index: r.int()?,
            },
            3 => Notice::FriendUpdate { about: r.long()?, name: r.string()?, former_name: r.string()? },
            4 => Notice::PrivateMessage {
                from: r.long()?,
                from_name: or_empty(r.string()?),
                from_icon: r.int()?,
                message: or_empty(r.string()?),
                from_icon_authentic: r.int()?,
                from_world: r.int()?,
            },
            5 => {
                let channel = match r.byte()? {
                    0 => Channel::Global,
                    n => {
                        return Err(Fault::new(
                            Kind::Runtime,
                            "java.lang.ArrayIndexOutOfBoundsException",
                            Some(format!("Index {n} out of bounds for length 1")),
                        ));
                    }
                };
                let from = r.long()?;
                let from_name = r.utf()?;
                let from_group = r.int()?;
                let message = r.utf()?;
                // An older server's line has no chosen icon.
                let from_preferred_icon = if r.available() > 0 { r.int()? } else { -1 };
                Notice::GlobalMessage {
                    channel,
                    from,
                    from_name,
                    from_group,
                    from_preferred_icon,
                    message,
                    other_realm: false,
                }
            }
            6 => {
                let username_hash = r.long()?;
                let change = match r.byte()? {
                    0 => SocialChange::FriendAdded {
                        hash: r.long()?,
                        name: or_empty(r.string()?),
                        former_name: or_empty(r.string()?),
                    },
                    1 => SocialChange::FriendRemoved { hash: r.long()? },
                    2 => SocialChange::IgnoreAdded { hash: r.long()?, former_hash: r.long()? },
                    3 => SocialChange::DelayedIgnoreAdded { hash: r.long()?, expires: r.long()? },
                    4 => SocialChange::IgnoreRemoved { hash: r.long()? },
                    5 => SocialChange::PrivacyChanged { setting: r.byte()?, value: r.byte()? },
                    _ => return Err(Fault::illegal_argument("not a social change")),
                };
                Notice::Socials { username_hash, change }
            }
            _ => return Err(Fault::illegal_argument("not a notice")),
        })
    })
}

/// The player a notice is about ([`Notice::subject`]).
pub fn subject(n: &Notice) -> i64 {
    n.subject()
}

pub fn auction(n: &AuctionNews) -> Result<Vec<u8>, Fault> {
    write(|out| {
        match n {
            AuctionNews::Rows { realm, auctions, claims } => {
                out.utf(realm)?;
                out.byte(1);
                out.int(auctions.len() as i32);
                for a in auctions {
                    out.int(a.id);
                    out.int(a.item_id);
                    out.int(a.amount);
                    out.int(a.amount_left);
                    out.int(a.price);
                    out.int(a.seller);
                    out.text(&a.seller_name);
                    out.text(&a.buyers);
                    out.boolean(a.sold_out);
                    out.boolean(a.cancelled);
                    out.long(a.time);
                    out.int(a.version);
                }
                out.int(claims.len() as i32);
                for c in claims {
                    out.int(c.id);
                    out.int(c.player_id);
                    out.int(c.item_id);
                    out.int(c.amount);
                    out.long(c.time);
                    out.long(c.claim_time);
                    out.boolean(c.claimed);
                    out.text(&c.explanation);
                    out.int(c.version);
                }
            }
            AuctionNews::Sold { realm, seller, lines } => {
                out.utf(realm)?;
                out.byte(2);
                out.int(*seller);
                out.lines(lines)?;
            }
        }
        Ok(())
    })
}

pub fn read_auction(b: &[u8]) -> Result<AuctionNews, Unread> {
    read(b, |r| {
        let realm = r.utf()?;
        Ok(match r.byte()? {
            1 => {
                let mut auctions = Vec::new();
                let mut n = r.int()?;
                while n > 0 {
                    auctions.push(Auction {
                        id: r.int()?,
                        item_id: r.int()?,
                        amount: r.int()?,
                        amount_left: r.int()?,
                        price: r.int()?,
                        seller: r.int()?,
                        seller_name: r.text()?,
                        buyers: r.text()?,
                        sold_out: r.boolean()?,
                        cancelled: r.boolean()?,
                        time: r.long()?,
                        version: r.int()?,
                    });
                    n -= 1;
                }
                let mut claims = Vec::new();
                let mut n = r.int()?;
                while n > 0 {
                    claims.push(Claim {
                        id: r.int()?,
                        player_id: r.int()?,
                        item_id: r.int()?,
                        amount: r.int()?,
                        time: r.long()?,
                        claim_time: r.long()?,
                        claimed: r.boolean()?,
                        explanation: r.text()?,
                        version: r.int()?,
                    });
                    n -= 1;
                }
                AuctionNews::Rows { realm, auctions, claims }
            }
            2 => AuctionNews::Sold { realm, seller: r.int()?, lines: r.lines()? },
            _ => return Err(Fault::illegal_argument("not an auction message")),
        })
    })
}
