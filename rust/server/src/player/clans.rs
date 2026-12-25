//! Clans on a world with `want_clans` (`fastrsc.server.player.Clans`): the clan options of 199 (`handleClan`,
//! InterfaceOptionHandler.java:356-504), `Clan`, `ClanInvite` and `ClanManager`'s attach and unattach
//! (content/clan), and the packets that show them, over a [`ClanBook`]: this world's own, or the deployment's
//! (design §8).
//!
//! What a member's world does is upstream's, line for line. A member is this world's player when it is in the world
//! list (`playerReference` set from the login's attach, World.java:683, to the logout save's unattach,
//! PlayerSaveRequest.java:81), and online when that player is not unregistering (ClanPlayer.java:39-41); a member on
//! another clan world is online there. What another world's op does here is what upstream's method does to this
//! world's members: the clan's lines and lists to the members here, a removed member's own lines on the world it is
//! on.
//!
//! Content's clan commands (RegularPlayer.java:499-580, :767-776) reach the clans through [`clan_of`],
//! [`message_chat`], [`create_invite`], [`accept`], [`join_request`], [`remove_player`], [`by_name_or_tag`] and
//! [`allowed`].
//!
//! What a deployment's book brings from another world its host hands to [`arrived`], [`reconciled`], [`elsewhere`],
//! [`invited_from`] and [`noted`] (`ClanBook.Listener`), each at a tick boundary.

use super::items;
use super::packets::Cx;
use crate::event::{EventId, WorldEvent};
use crate::fault::Fault;
use crate::model::player::player::Force;
use crate::model::{GameWorld, Player, PlayerId};
use crate::npc::npc_ai::in_wilderness;
use crate::persist::clan_tables::ClanTables;
use crate::protocol::inbound;
use crate::protocol::outbound::{self, Outbound};
use crate::social::clan_book::{ClanBook, LocalClanBook, Log, Note, NoteKind, Refused};
use crate::social::clan_op::ClanOp;
use crate::social::clan_state::{self, Clan, ClanState, Effect, Member};
use crate::view;
use fastrsc_java::regex::Pattern;
use fastrsc_java::string as jstr;
use fastrsc_prelogin::usernames::username_to_hash;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::OnceLock;

/// `ClanOptions` (constants/custom/ClanOptions.java).
const CREATE: i32 = 0;
const LEAVE: i32 = 1;
const INVITE_PLAYER: i32 = 2;
const ACCEPT_INVITE: i32 = 3;
const DECLINE_INVITE: i32 = 4;
const KICK_PLAYER: i32 = 5;
const RANK_PLAYER: i32 = 6;
const CLAN_SETTINGS: i32 = 7;
const SEND_CLAN_INFO: i32 = 8;
/// `ClanRank.values()` by index, lower-cased as the rank lines name them (ClanRank.java:4-6).
const RANK_NAMES: [&str; 3] = ["normal", "leader", "general"];
/// `MessageType.CLAN_CHAT` (MessageType.java:13).
const CLAN_CHAT: i32 = 9;
/// InterfaceOptionHandler.java:31-33.
const BAD_WORDS: [&str; 18] = [
    "fuck",
    "ass",
    "bitch",
    "admin",
    "mod",
    "dev",
    "developer",
    "nigger",
    "niger",
    "whore",
    "pussy",
    "porn",
    "penis",
    "chink",
    "faggot",
    "cunt",
    "clit",
    "cock",
];
const NAME_SET: &str = "^[\\p{IsAlphabetic}\\p{IsDigit}\\p{Space}]+$";

/// Who invited: this world's player, or one of another world by its name and group. Its lines go to it here, or to
/// its world.
#[derive(Clone, Debug)]
struct Inviter {
    username: String,
    here: Option<PlayerId>,
    // The group an inviter of another world invites with, which its world's book carries.
    #[allow(dead_code)]
    group: i32,
}

/// `ClanInvite` (ClanInvite.java:8-16) with its time-out.
struct Invite {
    inviter: Inviter,
    invited: PlayerId,
    timeout: Option<EventId>,
    /// The inviter has logged out, here or on its world: its `getClan()` as the logout left it, which nothing
    /// changes after (ClanManager.java:95-104 unattaches only the member's `playerReference`).
    inviter_gone: bool,
    inviter_clan: Option<i32>,
}

type InviteRef = Rc<RefCell<Invite>>;

/// What the clans keep for a world.
pub struct Clans {
    book: Box<dyn ClanBook>,
    /// `ClanPlayer.playerReference`: the members in the world list, by lower-cased name.
    references: HashMap<String, PlayerId>,
    /// `Player.getClan()`, by clan id.
    pointers: HashMap<PlayerId, i32>,
    /// `Player.getActiveClanInvite()`. An invitation holds its invited and its inviter here while it stands.
    invites: HashMap<PlayerId, InviteRef>,
    /// The clan list and settings each player was last sent, which a settling compares against.
    shown_clan: HashMap<PlayerId, Outbound>,
    shown_settings: HashMap<PlayerId, Outbound>,
}

impl Default for Clans {
    fn default() -> Clans {
        Clans {
            book: Box::new(LocalClanBook::default()),
            references: HashMap::new(),
            pointers: HashMap::new(),
            invites: HashMap::new(),
            shown_clan: HashMap::new(),
            shown_settings: HashMap::new(),
        }
    }
}

impl Clans {
    /// The clans as the book has them.
    pub fn state(&self) -> &ClanState {
        self.book.state()
    }

    /// The book, for the host that drives a deployment's.
    pub fn book_mut(&mut self) -> &mut dyn ClanBook {
        self.book.as_mut()
    }
}

/// A world on its own with clans keeps them in its store, as upstream's `ClanManager` keeps them in its database:
/// loaded now, as `World.load` loads them at boot (World.java:409-411), and written as they change. Called before
/// [`wire`], which a deployment's clans replace this with.
pub fn keep_in(world: &mut GameWorld, tables: Box<dyn ClanTables>, log: Log) -> Result<(), crate::persist::StoreError> {
    if enabled(world) {
        world.social.clans.book = Box::new(LocalClanBook::kept_in(tables, log)?);
    }
    Ok(())
}

/// The shutdown's save of every clan, before the market's last pass and the players' saves (World.java:439-452).
pub fn shutdown(world: &mut GameWorld) {
    if enabled(world) {
        world.social.clans.book.shutdown();
    }
}

/// The deployment's clans, when its backbone has them; a world on its own keeps its own.
pub fn wire(world: &mut GameWorld, shared: Option<Box<dyn ClanBook>>) {
    if let Some(shared) = shared
        && enabled(world)
    {
        world.social.clans.book = shared;
    }
}

fn enabled(world: &GameWorld) -> bool {
    world.config.custom.want_clans
}

fn state(world: &GameWorld) -> &ClanState {
    world.social.clans.book.state()
}

fn lower(username: &str) -> String {
    jstr::to_lower_case(username)
}

fn send(world: &mut GameWorld, p: PlayerId, packet: impl Into<Outbound>) -> Result<(), Fault> {
    world.player_mut(p).send(&packet.into())
}

fn submit(world: &mut GameWorld, op: ClanOp) -> Result<Effect, Fault> {
    world.social.clans.book.submit(op)
}

// ---- what content reaches ----

/// `Player.getClan()`. A clan this world made and the deployment has since numbered is found again by the player's
/// membership.
pub fn clan_of(world: &GameWorld, p: PlayerId) -> Option<Rc<Clan>> {
    let id = *world.social.clans.pointers.get(&p)?;
    state(world).clan(id).or_else(|| state(world).clan_of(&world.player(p).username))
}

/// `GameWorld.clanTag`: the tag a player's appearance shows.
pub fn clan_tag(world: &GameWorld, p: PlayerId) -> Option<String> {
    clan_of(world, p).map(|c| c.tag.clone())
}

/// `ClanManager.getClan` (ClanManager.java:72-80).
pub fn by_name_or_tag(world: &GameWorld, s: &str) -> Option<Rc<Clan>> {
    state(world).by_name_or_tag(s)
}

/// `Clan.isAllowed(setting, player)` (Clan.java:217-228): false for one in no clan; a setting past 2 throws.
pub fn allowed(world: &GameWorld, setting: i32, p: PlayerId) -> Result<bool, Fault> {
    match clan_of(world, p) {
        None => Ok(false),
        Some(c) => c.allowed(setting, &world.player(p).username),
    }
}

/// `Player.getActiveClanInvite() != null`.
pub fn invited(world: &GameWorld, p: PlayerId) -> bool {
    world.social.clans.invites.contains_key(&p)
}

// ---- 199, option 11 ----

/// `handleClan` on a world with clans. What throws in it fails `PayloadProcessorManager.processed`, which asks the
/// player to leave once any fight ends (Player.java:2516-2524); what it sent before stays sent.
pub fn handle(world: &mut GameWorld, p: PlayerId, o: &inbound::Options, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    match option(world, p, o) {
        Err(e) if e.is_runtime() => {
            world.player_mut(p).unregister_with(
                Force::WaitUntilCombatEnds,
                Some(crate::persist::login_history::End::Error),
                Some("malformed packet".to_string()),
            );
            Ok(())
        }
        done => done,
    }
}

fn option(world: &mut GameWorld, p: PlayerId, o: &inbound::Options) -> Result<(), Fault> {
    match o.value {
        CREATE => {
            let name = o.name.as_deref().ok_or_else(Fault::null_pointer)?;
            let tag = o.tag.as_deref();
            create(world, p, name, tag)
        }
        LEAVE => match clan_of(world, p) {
            Some(c) => {
                let username = world.player(p).username.clone();
                remove_player(world, &c, Some(&username))
            }
            None => Ok(()),
        },
        INVITE_PLAYER => {
            let name = o.player.as_deref().ok_or_else(Fault::null_pointer)?;
            if let Some(other) = world.online_player(username_to_hash(name)) {
                create_invite(world, p, other)
            } else {
                let (username, group) = (world.player(p).username.clone(), world.player(p).group_id);
                if !world.social.clans.book.invite(&username, group, name) {
                    box_(world, p, false, "Player is not online or could not be found!")?;
                }
                Ok(())
            }
        }
        ACCEPT_INVITE => {
            if invited(world, p) {
                accept(world, p)?;
            }
            Ok(())
        }
        DECLINE_INVITE => {
            if let Some(invite) = world.social.clans.invites.get(&p).cloned() {
                let invited = world.player(invite.borrow().invited).username.clone();
                invite_line(world, &invite, NoteKind::Message, format!("{invited} has declined your invitation"))?;
                world.social.clans.invites.remove(&p);
                stop(world, &invite);
                release(world, &invite);
            }
            Ok(())
        }
        KICK_PLAYER => {
            let Some(c) = clan_of(world, p) else { return Ok(()) };
            if !allowed(world, 0, p)? {
                return items::message(world, p, "You are not allowed to kick.");
            }
            if o.player.as_deref() == Some(c.leader_or_throw()?.username.as_str()) {
                return items::message(world, p, "You can't kick the leader.");
            }
            remove_player(world, &c, o.player.as_deref())
        }
        RANK_PLAYER => {
            let Some(c) = clan_of(world, p) else { return Ok(()) };
            let rank = if o.value2 >= 3 { 0 } else { o.value2 };
            let leader = &c.leader_or_throw()?.username;
            if *leader != world.player(p).username.replace('_', " ") {
                return items::message(world, p, "You are not the leader of this clan");
            }
            // Ignoring case, as updateRankPlayer finds the member, a deliberate deviation (design §2, U14).
            if o.player.as_deref().is_some_and(|name| jstr::equals_ignore_case(leader, name)) {
                return items::message(world, p, clan_state::ALREADY_THE_LEADER);
            }
            update_rank(world, &c, p, o.player.as_deref(), rank)
        }
        CLAN_SETTINGS => {
            let Some(c) = clan_of(world, p) else { return Ok(()) };
            let setting = o.value2;
            if setting > 3 {
                return Ok(());
            }
            let state = if o.value3 >= 3 { 0 } else { o.value3 };
            let username = world.player(p).username.clone();
            if c.leader_or_throw()?.username != username {
                return items::message(world, p, "You are not the leader of this clan");
            }
            if (0..=2).contains(&setting) && c.settings[setting as usize] == state {
                return Ok(());
            }
            let id = c.id;
            drop(c);
            let c = submit(world, ClanOp::Settings { clan: id, actor: username, setting, state })?.clan;
            items::message(world, p, "[CLAN]: You have updated clan settings")?;
            update_settings(world, &c)
        }
        SEND_CLAN_INFO => send_clans(world, p),
        _ => Ok(()),
    }
}

fn name_set() -> &'static Pattern {
    static P: OnceLock<Pattern> = OnceLock::new();
    P.get_or_init(|| Pattern::compile(NAME_SET).expect("a constant pattern"))
}

fn in_name_set(s: &str) -> Result<bool, Fault> {
    name_set().matches(s).map_err(|e| Fault::illegal_state(e.to_string()))
}

/// `CREATE` (InterfaceOptionHandler.java:360-404). A tag of none is read once the name's lengths pass.
fn create(world: &mut GameWorld, p: PlayerId, name: &str, tag: Option<&str>) -> Result<(), Fault> {
    if jstr::length(name) < 2 {
        return box_(world, p, false, "Clan name must be at least 2 characters in length");
    } else if jstr::length(name) > 16 {
        return box_(world, p, false, "Clan name length cannot exceed 16 characters in length");
    }
    let tag = tag.ok_or_else(Fault::null_pointer)?;
    if jstr::length(tag) < 2 {
        return box_(world, p, false, "Clan tag need to be minimum 2 characters");
    } else if jstr::length(tag) > 5 {
        return box_(world, p, false, "Clan tag maximum length is 5 characters");
    } else if !in_name_set(name)? || !in_name_set(tag)? {
        return box_(world, p, false, "Clan name and Clan tag can only contain regular letters and numbers");
    }
    for s in BAD_WORDS {
        if name.contains(s) || tag.contains(s) {
            return box_(world, p, false, "Bad clan name or clan tag, try with something else");
        }
    }
    if clan_of(world, p).is_some() {
        return box_(world, p, false, "You are already in a clan");
    }
    if state(world).by_name_or_tag(name).is_none() && state(world).by_name_or_tag(tag).is_none() {
        // Clan.addPlayer's first member, the leader (Clan.java:27-51), then ClanManager.createClan.
        let username = world.player(p).username.clone();
        let op = ClanOp::Create {
            clan: state(world).next_id(),
            name: name.to_string(),
            tag: tag.to_string(),
            leader: username,
        };
        let c = submit(world, op)?.clan;
        attach_to(world, p, &c);
        world.player_mut(p).appearance_changed = true;
        joined(world, &c, p)?;
        update_gui(world, &c)?;
        send_setting(world, &c, p)?;
        items::message(world, p, &format!("You have created clan: {name}"))
    } else {
        box_(world, p, false, "There is already a clan with this Clan Name or Clan Tag")
    }
}

/// The line a new member's clan hears, from it, under its icon.
fn joined(world: &mut GameWorld, c: &Clan, p: PlayerId) -> Result<(), Fault> {
    let q = world.player(p);
    let (username, icon) = (q.username.clone(), view::icon(world, q));
    chat_line(world, c, &username, icon, &format!("{username} has joined the clan!"))
}

// ---- Clan ----

/// `Clan.addPlayer` for a clan with a leader (Clan.java:27-51).
fn add_player(world: &mut GameWorld, c: Rc<Clan>, p: PlayerId) -> Result<(), Fault> {
    if c.members.len() >= clan_state::MAX_SIZE {
        return Ok(());
    }
    let q = world.player(p);
    let op =
        ClanOp::Join { clan: c.id, username: q.username.clone(), group: q.group_id, preferred_icon: q.preferred_icon };
    drop(c);
    let c = submit(world, op)?.clan;
    attach_to(world, p, &c);
    world.player_mut(p).appearance_changed = true;
    joined(world, &c, p)?;
    update_gui(world, &c)?;
    send_setting(world, &c, p)
}

/// `Clan.removePlayer` (Clan.java:53-80): a leave, or a kick by the name as given, which may be none.
pub fn remove_player(world: &mut GameWorld, c: &Clan, username: Option<&str>) -> Result<(), Fault> {
    let Some(username) = username.filter(|name| c.member(name).is_some()) else { return Ok(()) };
    let e = submit(world, ClanOp::Leave { clan: c.id, username: username.to_string() })?;
    removed(world, &e)
}

/// What a leave does to this world's players, made here or elsewhere.
fn removed(world: &mut GameWorld, e: &Effect) -> Result<(), Fault> {
    let c = &e.clan;
    let ClanOp::Leave { username, .. } = &e.op else {
        return Err(Fault::new(crate::fault::Kind::Runtime, "java.lang.ClassCastException", None));
    };
    let gone = e.removed.as_ref().ok_or_else(Fault::null_pointer)?;
    let reference = world.social.clans.references.remove(&lower(&gone.username));
    if let Some(r) = reference.filter(|r| !world.player(*r).unregistering) {
        send_leave(world, r)?;
        world.social.clans.pointers.remove(&r);
        world.player_mut(r).appearance_changed = true;
        items::message(world, r, &format!("You have left clan: {}", c.name))?;
    }
    info(world, c, &format!("{username} left {}", c.name))?;
    if !e.deleted && e.leader_left {
        info(world, c, "@red@Your clan leader has left the clan!")?;
        info(world, c, &format!("@yel@{} is the new clan leader!", c.leader_or_throw()?.username))?;
    }
    update_gui(world, c)
}

/// `Clan.updateRankPlayer` (Clan.java:82-116).
fn update_rank(
    world: &mut GameWorld,
    c: &Rc<Clan>,
    p: PlayerId,
    username: Option<&str>,
    new_rank: i32,
) -> Result<(), Fault> {
    let Some((username, m)) = username.and_then(|name| c.member(name).map(|m| (name, m))) else { return Ok(()) };
    let rank_name = *usize::try_from(new_rank)
        .ok()
        .and_then(|i| RANK_NAMES.get(i))
        .ok_or_else(|| Fault::index_out_of_bounds(format!("Index {new_rank} out of bounds for length 3")))?;
    if m.rank == new_rank {
        return Ok(());
    }
    let actor = world.player(p).username.clone();
    if jstr::equals_ignore_case(&c.leader_or_throw()?.username, &actor) {
        if new_rank != clan_state::LEADER {
            let line = if new_rank == clan_state::GENERAL {
                format!("Congratulations! {} has been promoted to {rank_name} rank.", m.username)
            } else {
                format!("{} has been put back to {rank_name} rank.", m.username)
            };
            info(world, c, &line)?;
        }
        let op = ClanOp::Rank { clan: c.id, actor, username: username.to_string(), rank: new_rank };
        let c = submit(world, op)?.clan;
        if new_rank == clan_state::LEADER {
            info(world, &c, "@red@Your clan leader has passed the leadership!")?;
            info(world, &c, &format!("@yel@{} is the new clan leader!", c.leader_or_throw()?.username))?;
            send_setting(world, &c, p)?;
        }
        update_gui(world, &c)?;
        let member = c.member(username).ok_or_else(Fault::null_pointer)?;
        if let Some(member) = online(world, member) {
            send_setting(world, &c, member)?;
        }
    }
    Ok(())
}

/// `Clan.messageChat` (Clan.java:151-158): to every member here, from `from`, under `icon`, each line the world
/// feed's heard line of the member.
fn chat_line(world: &mut GameWorld, c: &Clan, from: &str, icon: i32, text: &str) -> Result<(), Fault> {
    for m in &c.members {
        if let Some(to) = world.social.clans.references.get(&lower(&m.username)).copied() {
            let line = outbound::ServerMessageFrom {
                icon,
                r#type: CLAN_CHAT,
                message: format!("@whi@[@cla@{}@whi@] {text}", c.name),
                sender: from.to_string(),
            };
            send(world, to, line)?;
            crate::feed::FeedRecorder::with(world, |feed, world| feed.heard_clan(world, to, from, &c.name, text));
        }
    }
    Ok(())
}

/// `Clan.messageChat(player, string)` for content's `::c`: here, and on every other clan world.
pub fn message_chat(world: &mut GameWorld, p: PlayerId, text: &str) -> Result<(), Fault> {
    let c = clan_of(world, p).ok_or_else(Fault::null_pointer)?;
    let q = world.player(p);
    let (from, icon, group, preferred) = (q.username.clone(), view::icon(world, q), q.group_id, q.preferred_icon);
    chat_line(world, &c, &from, icon, text)?;
    crate::restore::lent(world, |w| &mut w.feed, |feed, w| feed.clan_chat(w, p, &c.name, text));
    let op =
        ClanOp::Chat { clan: c.id, from, from_group: group, from_preferred_icon: preferred, text: text.to_string() };
    drop(c);
    submit(world, op)?;
    Ok(())
}

/// `Clan.messageClanInfo` (Clan.java:160-167).
fn info(world: &mut GameWorld, c: &Clan, text: &str) -> Result<(), Fault> {
    for m in &c.members {
        if let Some(to) = world.social.clans.references.get(&lower(&m.username)).copied() {
            let line = outbound::ServerMessage {
                icon: 0,
                r#type: CLAN_CHAT,
                message: format!("@whi@[@cla@{}@whi@] {text}", c.name),
            };
            send(world, to, line)?;
        }
    }
    Ok(())
}

/// `Clan.updateClanGUI` (Clan.java:118-124): the list to every member online here.
fn update_gui(world: &mut GameWorld, c: &Clan) -> Result<(), Fault> {
    for m in &c.members {
        if let Some(to) = online(world, m) {
            send_clan(world, c, to)?;
        }
    }
    Ok(())
}

/// `Clan.updateClanSettings` (Clan.java:126-132).
fn update_settings(world: &mut GameWorld, c: &Clan) -> Result<(), Fault> {
    for m in &c.members {
        if let Some(to) = online(world, m) {
            send_setting(world, c, to)?;
        }
    }
    Ok(())
}

/// The member's player here, when it is online here: referenced and not unregistering (ClanPlayer.java:39-41).
fn online(world: &GameWorld, m: &Member) -> Option<PlayerId> {
    let p = *world.social.clans.references.get(&lower(&m.username))?;
    (!world.player(p).unregistering).then_some(p)
}

fn is_online(world: &GameWorld, m: &Member) -> bool {
    online(world, m).is_some() || world.social.clans.book.online_elsewhere(&m.username)
}

// ---- the packets ----

/// `ActionSender.sendClan` (ActionSender.java:2299-2320) for a member of `c`, its `getClan()`.
fn send_clan(world: &mut GameWorld, c: &Clan, p: PlayerId) -> Result<(), Fault> {
    let packet = clan_packet(world, c, p)?;
    send(world, p, packet)
}

fn clan_packet(world: &mut GameWorld, c: &Clan, p: PlayerId) -> Result<Outbound, Fault> {
    let rows = c
        .members
        .iter()
        .map(|m| outbound::ClanRow { username: m.username.clone(), rank: m.rank, online: is_online(world, m) })
        .collect();
    let leader = c.leader_or_throw()?.username.clone();
    let is_leader = jstr::equals_ignore_case(&leader, &world.player(p).username);
    let out: Outbound = outbound::ClanInfo { name: c.name.clone(), tag: c.tag.clone(), leader, is_leader, rows }.into();
    world.social.clans.shown_clan.insert(p, out.clone());
    Ok(out)
}

fn send_leave(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let out: Outbound = outbound::ClanLeave {}.into();
    world.social.clans.shown_clan.insert(p, out.clone());
    world.social.clans.shown_settings.remove(&p);
    world.player_mut(p).send(&out)
}

/// `ActionSender.sendClanSetting` (ActionSender.java:2437-2446) for a member of `c`, its `getClan()`.
fn send_setting(world: &mut GameWorld, c: &Clan, p: PlayerId) -> Result<(), Fault> {
    let packet = setting_packet(world, c, p)?;
    send(world, p, packet)
}

fn setting_packet(world: &mut GameWorld, c: &Clan, p: PlayerId) -> Result<Outbound, Fault> {
    let username = &world.player(p).username;
    let out: Outbound = outbound::ClanSettings {
        kick: c.settings[0],
        invite: c.settings[1],
        search_join: c.settings[2],
        allowed0: c.allowed(0, username)?,
        allowed1: c.allowed(1, username)?,
    }
    .into();
    world.social.clans.shown_settings.insert(p, out.clone());
    Ok(out)
}

/// `ActionSender.sendClans` (ActionSender.java:2363-2385): every clan, by points then name.
fn send_clans(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let mut sorted: Vec<Rc<Clan>> = state(world).clans().to_vec();
    sorted.sort_by(|a, b| {
        if a.points == b.points { jstr::compare_to(&a.name, &b.name).cmp(&0) } else { b.points.cmp(&a.points) }
    });
    let clans = sorted
        .iter()
        .map(|c| outbound::ClanListed {
            id: c.id,
            name: c.name.clone(),
            tag: c.tag.clone(),
            size: c.members.len() as i32,
            allow_search_join: c.settings[2],
            points: c.points,
        })
        .collect();
    send(world, p, outbound::ClanList { clans })
}

fn box_(world: &mut GameWorld, p: PlayerId, big: bool, message: &str) -> Result<(), Fault> {
    send(world, p, outbound::Box { big, message: message.to_string() })
}

// ---- ClanInvite ----

/// `ClanInvite.createClanInvite` (ClanInvite.java:18-70) by this world's player.
pub fn create_invite(world: &mut GameWorld, inviter: PlayerId, invited: PlayerId) -> Result<(), Fault> {
    let q = world.player(inviter);
    let inviter = Inviter { username: q.username.clone(), here: Some(inviter), group: q.group_id };
    invite(world, inviter, invited)
}

fn inviter_clan(world: &GameWorld, i: &Inviter) -> Option<Rc<Clan>> {
    match i.here {
        Some(here) => clan_of(world, here),
        None => state(world).clan_of(&i.username),
    }
}

fn invite(world: &mut GameWorld, inviter: Inviter, invited: PlayerId) -> Result<(), Fault> {
    let Some(c) = inviter_clan(world, &inviter) else { return Ok(()) };
    let name = world.player(invited).username.clone();
    if world.social.clans.invites.contains_key(&invited) {
        let line = format!("{name} has already and active clan invitation, please try again later.");
        return inviter_line(world, &inviter, NoteKind::Message, line);
    }
    if clan_of(world, invited).is_some() {
        return inviter_line(world, &inviter, NoteKind::Message, format!("{name} is already in a clan"));
    }
    if world.player(invited).cache.contains_key("p_block_invites") {
        if world.player(invited).cache_bool("p_block_invites", false) {
            inviter_line(world, &inviter, NoteKind::Message, "This player has clan invitations blocked".to_string())?;
            let line =
                format!("{} tried to send you an invite, you have clans invite setting blocked", inviter.username);
            return items::message(world, invited, &line);
        }
    } else if enabled(world) {
        // getClanInviteSetting is true with no key on a clan world (Player.java:3462-3471): blocked.
        let line = format!("@lre@Clan: % %{name} has clan invitations blocked %");
        return inviter_line(world, &inviter, NoteKind::BigBox, line);
    }
    if c.members.len() >= clan_state::MAX_SIZE {
        let line = "Your clan has reached the maximum clan members limit".to_string();
        return inviter_line(world, &inviter, NoteKind::Message, line);
    }
    if username_to_hash(&inviter.username) == world.player(invited).username_hash {
        let line = "You can't send an invite to yourself..".to_string();
        return inviter_line(world, &inviter, NoteKind::Message, line);
    }
    let made = Rc::new(RefCell::new(Invite {
        inviter: inviter.clone(),
        invited,
        timeout: None,
        inviter_gone: false,
        inviter_clan: None,
    }));
    start_timeout(world, &made);
    inviter_line(world, &inviter, NoteKind::Message, format!("You have invited {name} to your clan"))?;
    world.hold_player(invited);
    if let Some(here) = inviter.here {
        world.hold_player(here);
    }
    world.social.clans.invites.insert(invited, made);
    let line = format!("{} has invited you to join clan: [@cla@{}@whi@]", inviter.username, c.name);
    items::message(world, invited, &line)?;
    let at = &world.player(invited).mob;
    if in_wilderness(at.x, at.y) {
        items::message(world, invited, "Type ::clanaccept to accept your invitation")
    } else {
        send(world, invited, outbound::ClanInvitation { inviter: inviter.username, clan_name: c.name.clone() })
    }
}

/// `startTimeoutCounter` (ClanInvite.java:86-97): a SingleEvent of 60 s with no owner.
fn start_timeout(world: &mut GameWorld, invite: &InviteRef) {
    let ticks = (world.scaled_game_ms(60000) as f64 / f64::from(world.game_tick)).ceil() as i64;
    let timed = invite.clone();
    let id = world.events.make(WorldEvent::of("Clan Invite", ticks, move |w: &mut GameWorld| {
        let invited = timed.borrow().invited;
        let name = w.player(invited).username.clone();
        invite_line(w, &timed, NoteKind::Message, format!("{name} did not respond to your invitation"))?;
        w.social.clans.invites.remove(&invited);
        items::message(w, invited, "You did not respond to your Clan invite in time")?;
        invite_line(w, &timed, NoteKind::Message, format!("{name}'s Clan invitation is no longer active"))?;
        release(w, &timed);
        Ok(())
    }));
    invite.borrow_mut().timeout = Some(id);
    world.add_made_event(id);
    world.events.release(id);
}

/// `invite.timeout.stop()`: nothing once the event has run and gone.
fn stop(world: &mut GameWorld, invite: &InviteRef) {
    if let Some(id) = invite.borrow().timeout {
        world.stop_event(id);
    }
}

/// An invitation out of the list has said its last: its holds on its players are let go.
fn release(world: &mut GameWorld, invite: &InviteRef) {
    let (invited, here) = (invite.borrow().invited, invite.borrow().inviter.here);
    world.release_player(invited);
    if let Some(here) = here {
        world.release_player(here);
    }
}

/// `ClanInvite.accept` (ClanInvite.java:99-108): one already in a clan keeps the invitation. An inviter that has
/// logged out still holds its clan (ClanManager.java:95-104 unattaches only its `playerReference`).
pub fn accept(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let invite = world.social.clans.invites.get(&p).cloned().ok_or_else(Fault::null_pointer)?;
    let c = if invite.borrow().inviter_gone {
        clan_at_logout(world, &invite.borrow())
    } else {
        inviter_clan(world, &invite.borrow().inviter)
    };
    if let Some(c) = c {
        if clan_of(world, p).is_some() {
            return Ok(());
        }
        add_player(world, c, p)?;
    }
    world.social.clans.invites.remove(&p);
    stop(world, &invite);
    release(world, &invite);
    Ok(())
}

/// The clan a logged-out inviter held at its logout, while it stands; a clan this world made and the deployment has
/// numbered since is found by the inviter's membership. One gone since, its last member left, is joined by nobody,
/// a deliberate deviation (design §2, U186); and never the clan the inviter is in now.
fn clan_at_logout(world: &GameWorld, invite: &Invite) -> Option<Rc<Clan>> {
    let id = invite.inviter_clan?;
    let c = state(world).clan(id);
    if c.is_some() || id > 0 { c } else { state(world).clan_of(&invite.inviter.username) }
}

/// `ClanInvite.createClanJoinRequest` (ClanInvite.java:71-84), content's `::joinclan`.
pub fn join_request(world: &mut GameWorld, c: Rc<Clan>, requestor: PlayerId) -> Result<(), Fault> {
    if clan_of(world, requestor).is_some() {
        return Ok(());
    }
    if c.members.len() >= clan_state::MAX_SIZE {
        return items::message(world, requestor, "This clan has reached the maximum clan members limit");
    }
    items::message(world, requestor, &format!("You have joined {}", c.name))?;
    add_player(world, c, requestor)
}

/// A line about an invitation for its inviter. One that has logged out on another world is told nothing, as
/// upstream's line goes to its logged-out `Player` (ClanInvite.java:90-93, :112), which is not the one that may log
/// in again.
fn invite_line(world: &mut GameWorld, invite: &InviteRef, kind: NoteKind, text: String) -> Result<(), Fault> {
    let (gone, inviter) = (invite.borrow().inviter_gone, invite.borrow().inviter.clone());
    if !gone || inviter.here.is_some() {
        inviter_line(world, &inviter, kind, text)?;
    }
    Ok(())
}

/// A line for the inviter: here as upstream's, or carried to its world.
fn inviter_line(world: &mut GameWorld, i: &Inviter, kind: NoteKind, text: String) -> Result<(), Fault> {
    match i.here {
        Some(here) => note(world, here, &Note { kind, text }),
        None => {
            world.social.clans.book.note(&i.username, Note { kind, text });
            Ok(())
        }
    }
}

fn note(world: &mut GameWorld, p: PlayerId, line: &Note) -> Result<(), Fault> {
    match line.kind {
        NoteKind::Box => box_(world, p, false, &line.text),
        NoteKind::BigBox => box_(world, p, true, &line.text),
        NoteKind::Message => items::message(world, p, &line.text),
    }
}

// ---- ClanManager's attach and unattach ----

/// Where upstream calls `Player.setClan`, its caller flags the appearance changed too (Player.java:3639-3642).
fn attach_to(world: &mut GameWorld, p: PlayerId, c: &Clan) {
    let key = lower(&world.player(p).username);
    world.social.clans.references.insert(key, p);
    world.social.clans.pointers.insert(p, c.id);
}

/// `checkAndAttachToClan` at `World.registerPlayer` (ClanManager.java:82-93, World.java:683).
pub fn attach(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    if !enabled(world) {
        return Ok(());
    }
    if let Some(c) = state(world).clan_of(&world.player(p).username) {
        attach_to(world, p, &c);
        world.player_mut(p).appearance_changed = true;
        update_gui(world, &c)?;
        update_settings(world, &c)?;
    }
    Ok(())
}

/// `checkAndUnattachFromClan` after the logout's save (ClanManager.java:95-104, PlayerSaveRequest.java:81).
pub fn unattach(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let clans = &mut world.social.clans;
    for invite in clans.invites.values() {
        let mut invite = invite.borrow_mut();
        if invite.inviter.here == Some(p) && !invite.inviter_gone {
            invite.inviter_gone = true;
            invite.inviter_clan = clans.pointers.get(&p).copied();
        }
    }
    clans.pointers.remove(&p);
    clans.shown_clan.remove(&p);
    clans.shown_settings.remove(&p);
    if !enabled(world) {
        return Ok(());
    }
    if let Some(c) = state(world).clan_of(&world.player(p).username) {
        forget_reference(world, p);
        update_gui(world, &c)?;
    }
    Ok(())
}

/// `references.remove(name, p)`: the reference under the player's name, when it is this player's.
fn forget_reference(world: &mut GameWorld, p: PlayerId) {
    let key = lower(&world.player(p).username);
    if world.social.clans.references.get(&key) == Some(&p) {
        world.social.clans.references.remove(&key);
    }
}

// ---- ClanBook.Listener: what another world did ----

/// `Listener.arrived`: another world's op, applied to the book's state: its messages to this world's players.
pub fn arrived(world: &mut GameWorld, e: &Effect) -> Result<(), Fault> {
    let c = &e.clan;
    match &e.op {
        ClanOp::Create { .. } => Ok(()),
        ClanOp::Join { username, group, preferred_icon, .. } => {
            let icon = elsewhere_icon(world, username, *group, *preferred_icon);
            chat_line(world, c, username, icon, &format!("{username} has joined the clan!"))?;
            update_gui(world, c)
        }
        ClanOp::Leave { .. } => removed(world, e),
        ClanOp::Rank { username, rank, .. } => {
            if *rank == clan_state::LEADER {
                info(world, c, "@red@Your clan leader has passed the leadership!")?;
                info(world, c, &format!("@yel@{} is the new clan leader!", c.leader_or_throw()?.username))?;
            } else {
                let m = c.member(username).ok_or_else(Fault::null_pointer)?;
                let rank_name = *usize::try_from(*rank)
                    .ok()
                    .and_then(|i| RANK_NAMES.get(i))
                    .ok_or_else(|| Fault::index_out_of_bounds(format!("Index {rank} out of bounds for length 3")))?;
                let line = if *rank == clan_state::GENERAL {
                    format!("Congratulations! {} has been promoted to {rank_name} rank.", m.username)
                } else {
                    format!("{} has been put back to {rank_name} rank.", m.username)
                };
                info(world, c, &line)?;
            }
            update_gui(world, c)?;
            let member = c.member(username).ok_or_else(Fault::null_pointer)?;
            if let Some(member) = online(world, member) {
                send_setting(world, c, member)?;
            }
            Ok(())
        }
        ClanOp::Settings { .. } => update_settings(world, c),
        ClanOp::Chat { from, from_group, from_preferred_icon, text, .. } => {
            let icon = elsewhere_icon(world, from, *from_group, *from_preferred_icon);
            chat_line(world, c, from, icon, text)
        }
    }
}

/// `Listener.reconciled`: what this world's players were shown is put right against the clans as they now stand: a
/// pointer, a list or settings that differ sent again, a clan no longer held left. An op the deployment refused
/// (another world's came first) gets the refusal upstream's own check would have given, where upstream has one: a
/// create's box (InterfaceOptionHandler.java:385-403), a rank or settings change's line (:455-462, :476-479). The
/// others upstream passes over without a word (Clan.java:28, :55-57, :84-91).
pub fn reconciled(world: &mut GameWorld, refused: &[Refused]) -> Result<(), Fault> {
    for r in refused {
        let Some(reason) = r.reason else { continue };
        match &r.op {
            ClanOp::Create { leader, .. } if reason == clan_state::NAME_TAKEN || reason == clan_state::IN_A_CLAN => {
                if let Some(maker) = world.online_player(username_to_hash(leader)) {
                    box_(world, maker, false, reason)?;
                }
            }
            ClanOp::Rank { actor, .. }
                if reason == clan_state::NOT_THE_LEADER || reason == clan_state::ALREADY_THE_LEADER =>
            {
                if let Some(actor) = world.online_player(username_to_hash(actor)) {
                    items::message(world, actor, reason)?;
                }
            }
            ClanOp::Settings { actor, .. } if reason == clan_state::NOT_THE_LEADER => {
                if let Some(actor) = world.online_player(username_to_hash(actor)) {
                    items::message(world, actor, reason)?;
                }
            }
            _ => {}
        }
    }
    // Only a player that is, or was shown to be, a member here can have been shown otherwise.
    let clans = &world.social.clans;
    let members: HashSet<PlayerId> = clans.pointers.keys().chain(clans.references.values()).copied().collect();
    for p in world.roster.by_index_now() {
        if !members.contains(&p) {
            continue;
        }
        let Some(c) = state(world).clan_of(&world.player(p).username) else {
            forget_reference(world, p);
            if world.social.clans.pointers.remove(&p).is_some() && !world.player(p).unregistering {
                send_leave(world, p)?;
                world.player_mut(p).appearance_changed = true;
            }
            continue;
        };
        attach_to(world, p, &c);
        if world.player(p).unregistering {
            continue;
        }
        let was = world.social.clans.shown_clan.get(&p).cloned();
        let list = clan_packet(world, &c, p)?;
        if Some(&list) != was.as_ref() {
            world.player_mut(p).send(&list)?;
        }
        let settings_were = world.social.clans.shown_settings.get(&p).cloned();
        let settings = setting_packet(world, &c, p)?;
        if Some(&settings) != settings_were.as_ref() {
            world.player_mut(p).send(&settings)?;
        }
    }
    Ok(())
}

/// `Listener.elsewhere`: `updateClanGUI` for a member that came online or went offline on another world, and its
/// settings at a login. An inviter of another world that logs out keeps its clan for its invitations here, as
/// [`unattach`] keeps one of this world's.
pub fn elsewhere(world: &mut GameWorld, username: &str, online: bool) -> Result<(), Fault> {
    if !online {
        let hash = username_to_hash(username);
        let held = state(world).clan_of(username).map(|c| c.id);
        for invite in world.social.clans.invites.values() {
            let mut invite = invite.borrow_mut();
            if invite.inviter.here.is_none()
                && !invite.inviter_gone
                && username_to_hash(&invite.inviter.username) == hash
            {
                invite.inviter_gone = true;
                invite.inviter_clan = held;
            }
        }
    }
    if let Some(c) = state(world).clan_of(username) {
        update_gui(world, &c)?;
        if online {
            update_settings(world, &c)?;
        }
    }
    Ok(())
}

/// `Listener.invited`: an invitation from a player of another world, to this world's `invited`.
pub fn invited_from(world: &mut GameWorld, inviter: &str, inviter_group: i32, invited: &str) -> Result<(), Fault> {
    match world.online_player(username_to_hash(invited)) {
        Some(p) => invite(world, Inviter { username: inviter.to_string(), here: None, group: inviter_group }, p),
        None => Ok(()),
    }
}

/// `Listener.noted`: a line for this world's player `to`.
pub fn noted(world: &mut GameWorld, to: &str, line: &Note) -> Result<(), Fault> {
    match world.online_player(username_to_hash(to)) {
        Some(p) => note(world, p, line),
        None => Ok(()),
    }
}

// ----

/// The icon of a member on another world, as `getIcon` gives it here (Player.java:3519-3554): from its group and the
/// icon it chose (`::set_icon`), which the op carries, under this world's rank display, as for its own players.
fn elsewhere_icon(world: &GameWorld, username: &str, group: i32, preferred_icon: i32) -> i32 {
    let mut p = Player::new(username, username_to_hash(username), world.skills.count(), 0);
    p.group_id = group;
    p.preferred_icon = preferred_icon;
    view::icon(world, &p)
}
