//! Friends, ignores and private messages for the custom client (`fastrsc.server.player.Friends`): `FriendHandler`
//! (FriendHandler.java:29-219), `Social` (Social.java), the private message in `processMessageQueue`
//! (GameStateUpdater.java:1328-1366), `sendFriendList`, `sendFriendUpdate` and `sendIgnoreList`
//! (ActionSender.java:510-637, :937-953), and the friend updates of a login, a logout and a privacy change. What
//! reaches a player other than the one acting goes through the backbone; this module applies what the backbone
//! hands back to this world's players.

use super::packets::Cx;
use super::{chat, items};
use crate::event::{Body, Dedup, EventId, GameEvent};
use crate::fault::Fault;
use crate::login::world_entry;
use crate::model::mob::Attribute;
use crate::model::player::CacheValue;
use crate::model::player::player::PrivateMessage;
use crate::model::{GameWorld, Player, PlayerId};
use crate::persist::game_log_row::Table;
use crate::protocol::inbound::Op;
use crate::protocol::outbound::{self, FriendList, FriendUpdate, Outbound};
use crate::social::backbone::{self, Account};
use crate::social::friend_index::Listers;
use crate::social::notice::{Notice, SocialChange};
use crate::social::peer::Peer;
use crate::view;
use fastrsc_java::string as jstr;
use fastrsc_prelogin::usernames::{hash_to_username, username_to_hash};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

const MAX_FRIENDS: i32 = 100;
const MEMBERS_MAX_FRIENDS: i32 = 200;
/// The global friend's hash (Social.java:152).
const GLOBAL: i64 = i64::MIN;
/// `MessageType.PRIVATE_SEND`.
const PRIVATE_SEND: i32 = 2;

fn send(world: &mut GameWorld, p: PlayerId, packet: impl Into<Outbound>) -> Result<(), Fault> {
    world.player_mut(p).send(&packet.into())
}

/// `world.socialsChanged`, the backbone's.
fn socials_changed(world: &mut GameWorld, hash: i64) {
    world.social.backbone.socials_changed(hash);
}

/// `Friends.entered`: `p` joined the world list, numbered for the changes it makes to its socials.
pub fn entered(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    world.social.sessions += 1;
    world.player_mut(p).socials_session = world.social.sessions;
    let player = world.player(p);
    let (index, friends): (i32, Vec<i64>) = (player.index, player.friends.keys().copied().collect());
    world.social.friend_index.entered(p, index, friends.into_iter())?;
    restore_delayed_ignores(world, p)
}

/// `Friends.left`: `p` left the world list.
pub fn left(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let player = world.player(p);
    let (index, friends): (i32, Vec<i64>) = (player.index, player.friends.keys().copied().collect());
    world.social.friend_index.left(p, index, friends.into_iter())
}

// ---- the packets ----

/// The friend and ignore packets: 195 add, 167 remove, 132 add ignore, 241 remove ignore, 194 delayed ignore.
pub fn handle(world: &mut GameWorld, p: PlayerId, op: Op, name: &str, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    let hash = username_to_hash(name);
    let global = jstr::equals_ignore_case(name, "Global$")
        || (jstr::equals_ignore_case(name, "Global") && !world.config.client.char_name_can_equal_global);
    // FriendHandler looks the other player up before it acts (FriendHandler.java:40).
    let affected = backbone::online(world, hash);
    match op {
        Op::SocialAddFriend => add_friend(world, p, name, hash, global, affected),
        Op::SocialRemoveFriend => remove_friend(world, p, hash, global, affected),
        Op::SocialAddIgnore => add_ignore(world, p, name, hash),
        Op::SocialRemoveIgnore => {
            remove_ignore(world, p, hash);
            twins(world, p, SocialChange::IgnoreRemoved { hash });
            Ok(())
        }
        Op::SocialAddDelayedIgnore => add_delayed_ignore(world, p, hash),
        _ => Err(Fault::illegal_argument(format!("not a friend packet: {}", op.name()))),
    }
}

/// `actualFriendListLimit` (FriendHandler.java:23-27): the client's limit, within the world's.
fn max_friends(world: &GameWorld, p: PlayerId) -> i32 {
    let limit = if world.config.game.member_world { MEMBERS_MAX_FRIENDS } else { MAX_FRIENDS };
    world.player(p).profile.max_friends.min(limit)
}

/// `Social.friendCount`: the global friend counts unless it is blocked (Social.java:94-96).
fn friend_count(world: &GameWorld, p: PlayerId) -> i32 {
    let player = world.player(p);
    let n = player.friends.len() as i32;
    if world_entry::block_global_friend(world, player) { n - 1 } else { n }
}

fn add_friend(
    world: &mut GameWorld,
    p: PlayerId,
    name: &str,
    hash: i64,
    global: bool,
    affected: Option<Peer>,
) -> Result<(), Fault> {
    if name.is_empty() {
        return Ok(());
    }
    if friend_count(world, p) >= max_friends(world, p) {
        items::message(world, p, "Friend list is full")?;
        return send_friend_list(world, p);
    }
    let custom = &world.config.custom;
    if global && (custom.want_global_chat || custom.want_global_friend) {
        let req = world.config.game.global_message_reading_total_level_req;
        let player = world.player(p);
        let total = player.total_level();
        if total < req && !player.is_player_mod() {
            let line = format!("You need at least {req} total level to read Global chat. Your total level is {total}.");
            items::message(world, p, &line)?;
        } else {
            add_global_friend(world, p, false)?;
        }
        return Ok(());
    }
    let mut account = None;
    if hash > 0 {
        account = world.social.backbone.account(name);
        if account.is_none() {
            items::message(world, p, "Unable to add friend - unknown player.")?;
            return send_friend_list(world, p);
        }
    }
    let Some(account) = account else { return Ok(()) };
    list_friend(world, p, hash, &account.username, &account.former_name);
    send_friend_update(world, p, hash, &account.username, &account.former_name)?;
    let me = world.player(p);
    let (my_hash, my_name, my_former) = (me.username_hash, me.username.clone(), me.former_name.clone());
    if let Some(affected) = affected {
        let block_all = affected.block_private(world) == 2;
        let block_none = affected.block_private(world) == 0;
        let friends = affected.friends_with(world, my_hash);
        if !block_all && friends {
            let n = Notice::FriendUpdate { about: my_hash, name: Some(my_name), former_name: Some(my_former) };
            send_notice(world, hash, &n)?;
            send_friend_update(world, p, hash, &account.username, &account.former_name)?;
        } else if block_none && !friends {
            send_friend_update(world, p, hash, &account.username, &account.former_name)?;
        }
    }
    twins(world, p, SocialChange::FriendAdded { hash, name: account.username, former_name: account.former_name });
    Ok(())
}

fn list_friend(world: &mut GameWorld, p: PlayerId, hash: i64, name: &str, former_name: &str) {
    let player = world.player_mut(p);
    let (index, own) = (player.index, player.username_hash);
    if player.friends.insert(hash, name.to_string()).is_none() {
        world.social.friend_index.added(p, index, hash);
        admit(world.player_mut(p), hash);
    }
    socials_changed(world, own);
    world.player_mut(p).friend_former_names.insert(hash, former_name.to_string());
}

fn remove_friend(
    world: &mut GameWorld,
    p: PlayerId,
    hash: i64,
    global: bool,
    affected: Option<Peer>,
) -> Result<(), Fault> {
    if global {
        return remove_global_friend(world, p);
    }
    unlist_friend(world, p, hash)?;
    dropped(world, p, hash)?;
    told_of_removal(world, p, hash, affected)?;
    twins(world, p, SocialChange::FriendRemoved { hash });
    Ok(())
}

/// The player's own block-all decides, and the other side's names for it (FriendHandler.java:104-112).
fn told_of_removal(world: &mut GameWorld, p: PlayerId, hash: i64, affected: Option<Peer>) -> Result<(), Fault> {
    let me = world.player(p);
    let own = me.username_hash;
    if let Some(affected) = affected
        && me.privacy_setting(1, me.profile.custom_privacy_options) != 2
        && affected.friends_with(world, own)
    {
        send_notice(world, hash, &Notice::FriendUpdate { about: own, name: None, former_name: None })?;
    }
    Ok(())
}

fn unlist_friend(world: &mut GameWorld, p: PlayerId, hash: i64) -> Result<(), Fault> {
    let player = world.player_mut(p);
    let (index, own) = (player.index, player.username_hash);
    if player.friends.remove(&hash).is_some() {
        world.social.friend_index.removed(p, index, hash)?;
    }
    socials_changed(world, own);
    world.player_mut(p).friend_former_names.remove(&hash);
    Ok(())
}

fn remove_ignore(world: &mut GameWorld, p: PlayerId, hash: i64) {
    let player = world.player_mut(p);
    player.ignores.remove_hash(hash);
    let own = player.username_hash;
    socials_changed(world, own);
    if !world.player(p).ignores.contains(hash) {
        drop_delayed_ignore(world, p, hash);
    }
}

fn add_ignore(world: &mut GameWorld, p: PlayerId, name: &str, hash: i64) -> Result<(), Fault> {
    if name.is_empty() {
        return Ok(());
    }
    let player = world.player(p);
    if player.ignores.len() as i32 >= player.profile.max_ignore {
        items::message(world, p, "Ignore list full")?;
        return world_entry::send_ignore_list(world, p);
    }
    let mut enemy: Option<Account> = None;
    if hash > 0 {
        enemy = world.social.backbone.account(name);
        let Some(e) = &enemy else {
            items::message(world, p, "Unable to add name - unknown player.")?;
            return world_entry::send_ignore_list(world, p);
        };
        if (0..=3).contains(&e.group_id) {
            items::message(world, p, "Staff may not be added to ignore list")?;
            return world_entry::send_ignore_list(world, p);
        }
    }
    let Some(enemy) = enemy else { return Ok(()) };
    // Social.addIgnore appends, so a name ignored twice is listed twice (Social.java:39-42).
    let former_hash = username_to_hash(&enemy.former_name);
    let player = world.player_mut(p);
    player.ignores.push(hash);
    let own = player.username_hash;
    socials_changed(world, own);
    world.player_mut(p).ignore_former_hashes.insert(hash, former_hash);
    world_entry::send_ignore_list(world, p)?;
    twins(world, p, SocialChange::IgnoreAdded { hash, former_hash });
    Ok(())
}

/// The attribute holding the player's waiting delayed ignores, by the ignored name's hash.
const DELAYED_IGNORES: &str = "delayed_ignores";
/// The cache key that keeps them across sessions.
pub use crate::persist::socials::DELAYED_IGNORES_KEPT;
const DELAYED_IGNORE_MS: i64 = 150_000;

/// A waiting delayed ignore: its event, how many adds of the name it takes off, and when, in wall time.
#[derive(Clone, Copy, Default)]
struct DelayedIgnore {
    event: Option<EventId>,
    adds: i32,
    expires: i64,
}

type Waiting = RefCell<BTreeMap<i64, DelayedIgnore>>;

fn waiting(world: &mut GameWorld, p: PlayerId) -> Rc<dyn std::any::Any> {
    let attributes = &mut world.player_mut(p).mob.attributes;
    let key = DELAYED_IGNORES.to_string();
    if let Some(w) = attributes.get(&key) {
        return w.clone();
    }
    let w: Attribute = Rc::new(Waiting::default());
    attributes.put(key, w.clone());
    w
}

fn with_waiting<T>(world: &mut GameWorld, p: PlayerId, f: impl FnOnce(&mut BTreeMap<i64, DelayedIgnore>) -> T) -> T {
    let w = waiting(world, p);
    let w = w.downcast_ref::<Waiting>().expect("the delayed ignores' attribute holds them");
    f(&mut w.borrow_mut())
}

/// The waiting delayed ignores as the row's cache of the player's last save keeps them, at its logout or at a
/// stop, when one waits; none for none. The next login takes each off once it is due
/// ([`restore_delayed_ignores`]). Online they are kept in memory alone.
/// A deliberate deviation (design §2, D-delayed-ignore-expires).
pub fn kept_delayed_ignores(p: &crate::model::Player) -> Option<String> {
    let w = p.mob.attributes.get(&DELAYED_IGNORES.to_string())?;
    let w = w.downcast_ref::<Waiting>()?.borrow();
    if w.is_empty() {
        return None;
    }
    let entries: Vec<String> = w.iter().map(|(hash, d)| format!("{hash}:{}:{}", d.expires, d.adds)).collect();
    Some(entries.join(";"))
}

/// At admission, before the ignore list is sent: the cache's kept delayed ignores leave it, each one due coming
/// off, one listing for each add it stood for, and one still waiting waiting again, in memory, for what is left of
/// its 150 s (D-delayed-ignore-expires).
fn restore_delayed_ignores(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let Some(CacheValue::Str(kept)) = world.player_mut(p).cache.remove(DELAYED_IGNORES_KEPT) else {
        return Ok(());
    };
    let now = world.wall_time();
    for entry in jstr::split(&kept, ';') {
        let f = jstr::split(entry, ':');
        // A value set by hand (::setcache) that is not one of these: nothing waits for it.
        let (Some(hash), Some(expires), Some(adds)) = (
            f.first().and_then(|s| fastrsc_java::number::parse_long(s, 10).ok()),
            f.get(1).and_then(|s| fastrsc_java::number::parse_long(s, 10).ok()),
            f.get(2).and_then(|s| fastrsc_java::number::parse_int(s, 10).ok()),
        ) else {
            continue;
        };
        if expires <= now {
            let player = world.player_mut(p);
            for _ in 0..adds {
                player.ignores.remove_hash(hash);
            }
            let own = player.username_hash;
            socials_changed(world, own);
        } else if world.player(p).ignores.contains(hash) {
            let d = DelayedIgnore { event: None, adds, expires };
            let ticks = ((expires - now) as f64 / f64::from(world.game_tick)).ceil() as i64;
            arm(world, p, hash, d, ticks);
        }
    }
    Ok(())
}

/// A name no longer listed: its waiting delayed ignore stops, with nothing to take off.
/// A deliberate deviation (design §2, D-delayed-ignore-once).
fn drop_delayed_ignore(world: &mut GameWorld, p: PlayerId, hash: i64) {
    if let Some(DelayedIgnore { event: Some(e), .. }) = with_waiting(world, p, |w| w.remove(&hash)) {
        disarm(world, p, e);
    }
}

/// A waiting delayed ignore's event stopped before its run: the hold on its player that its run would have let go
/// ([`arm`]) is let go here, a stopped event never running.
fn disarm(world: &mut GameWorld, p: PlayerId, e: EventId) {
    world.stop_event(e);
    world.events.release(e);
    world.release_player(p);
}

/// 194: ignored at once, and a "Delayed ignore" with no owner 150 s later that takes the name off and sends the
/// list again. It runs once and stops, a second 194 of the name while one waits replaces it, the new one taking
/// off every add of the name it stands for, and a 241 that leaves the name unlisted stops it: one waiting per name
/// listed, at most the ignore list's size. A deliberate deviation (design §2, D-delayed-ignore-once). Once its
/// player has logged out it stops without a run, a deliberate deviation (design §2, U251).
fn add_delayed_ignore(world: &mut GameWorld, p: PlayerId, hash: i64) -> Result<(), Fault> {
    let player = world.player(p);
    if player.ignores.len() as i32 >= player.profile.max_ignore {
        return items::message(world, p, "Ignore list full");
    }
    let expires = world.wall_time() + DELAYED_IGNORE_MS;
    let ticks = (DELAYED_IGNORE_MS as f64 / f64::from(world.game_tick)).ceil() as i64;
    delay_ignore(world, p, hash, expires, ticks)?;
    twins(world, p, SocialChange::DelayedIgnoreAdded { hash, expires });
    Ok(())
}

fn delay_ignore(world: &mut GameWorld, p: PlayerId, hash: i64, expires: i64, ticks: i64) -> Result<(), Fault> {
    let player = world.player_mut(p);
    player.ignores.push(hash);
    let own = player.username_hash;
    socials_changed(world, own);
    world.player_mut(p).ignore_former_hashes.insert(hash, 0);
    world_entry::send_ignore_list(world, p)?;
    let mut d = with_waiting(world, p, |w| w.get(&hash).copied()).unwrap_or_default();
    if let Some(e) = d.event.take() {
        disarm(world, p, e);
    }
    d.adds += 1;
    d.expires = expires;
    arm(world, p, hash, d, ticks);
    Ok(())
}

/// The event of `d`, made and added, and `d` waiting under `hash` with it. The event holds its player's object,
/// which it reads when it runs.
fn arm(world: &mut GameWorld, p: PlayerId, hash: i64, mut d: DelayedIgnore, ticks: i64) {
    world.hold_player(p);
    let body = Box::new(DelayedIgnoreEvent { player: p, hash, adds: d.adds, held: true });
    let id = world.events.make(GameEvent::new(None, "Delayed ignore", Dedup::AllowMultiple, ticks, body));
    d.event = Some(id);
    with_waiting(world, p, |w| w.insert(hash, d));
    world.add_made_event(id);
}

struct DelayedIgnoreEvent {
    player: PlayerId,
    hash: i64,
    adds: i32,
    held: bool,
}

impl Body for DelayedIgnoreEvent {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        world.stop_event(id);
        let p = self.player;
        let done = self.taken_off(id, world);
        if std::mem::take(&mut self.held) {
            world.release_player(p);
        }
        done
    }
}

impl DelayedIgnoreEvent {
    fn taken_off(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        let p = self.player;
        if world.player(p).mob.removed {
            return Ok(());
        }
        let hash = self.hash;
        let mine = with_waiting(world, p, |w| {
            let mine = w.get(&hash).is_some_and(|d| d.event == Some(id));
            if mine {
                w.remove(&hash);
            }
            mine
        });
        if mine {
            world.events.release(id);
        }
        let player = world.player_mut(p);
        for _ in 0..self.adds {
            player.ignores.remove_hash(hash);
        }
        let own = player.username_hash;
        socials_changed(world, own);
        // Each session of the name takes its own listing off at the same wall time.
        world_entry::send_ignore_list(world, p)
    }
}

/// `Player.addPrivateMessage`: a private message for the player's message queue, at most two waiting
/// (Player.java:2364-2368), and none past baby mode (FriendHandler.java:193-199).
pub fn queue_private_message(world: &mut GameWorld, p: PlayerId, message: &str, friend: i64) -> Result<(), Fault> {
    let threshold = world.social.baby_mode_level_threshold(&world.config);
    if world.player(p).total_level() < threshold {
        return chat::tell_baby_mode(world, p);
    }
    let player = world.player_mut(p);
    if player.private_messages.len() < 2 {
        player.private_messages.push_back(PrivateMessage { message: message.to_string(), friend });
    }
    let username = player.username.clone();
    let now = world.wall_time();
    world.snapshots.add(&username, Some(&format!("(Private) {message}")), now);
    Ok(())
}

/// Whether the player with this hash is online and elevated: a muted player may still message staff
/// (FriendHandler.java:163-164).
pub fn elevated_online(world: &GameWorld, hash: i64) -> bool {
    backbone::online(world, hash).is_some_and(|f| f.has_elevated_privileges(world))
}

/// `processMessageQueue`'s private message: one a tick, delivered or refused (GameStateUpdater.java:1331-1366).
pub fn process_message_queue(world: &mut GameWorld, p: PlayerId, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    let player = world.player_mut(p);
    if player.mob.attributes.remove(&BLOCK_PENDING.to_string()).is_some() {
        let told = player.mob.attributes.get(&BLOCK_TOLD.to_string()).and_then(|v| v.downcast_ref::<i32>()).copied();
        if told != Some(player.privacy[1]) {
            let (index, tick) = (player.index, world.tick());
            tell_private_block(world, p, index, tick)?;
        }
    }
    let Some(pm) = world.player_mut(p).private_messages.pop_front() else { return Ok(()) };
    let affected = backbone::online(world, pm.friend);
    let friend_name = hash_to_username(pm.friend);
    if let Some(affected) = affected {
        // Sent to the name: each of its sessions, one a realm, tests the message as its own and has it once; the
        // sender is told it went once. A deliberate deviation (design §2, D-pm-every-realm).
        let mut reached = Vec::with_capacity(2);
        let mut outcome = delivery(world, p, &affected);
        for session in backbone::sessions(world, pm.friend) {
            if delivery(world, p, &session) == Delivery::Delivered {
                reached.push(session);
                outcome = Delivery::Delivered;
            }
        }
        match outcome {
            Delivery::NotAFriend => {
                items::message(world, p, "Unable to send message - player not on your friendlist.")?;
            }
            Delivery::Delivered => {
                let name = hash_to_username(affected.username_hash(world));
                send(world, p, outbound::PrivateMessageSent { name, message: pm.message.clone() })?;
                let me = world.player(p);
                let message = Notice::PrivateMessage {
                    from: me.username_hash,
                    from_name: me.username.clone(),
                    from_icon: view::icon(world, me),
                    message: pm.message.clone(),
                    from_icon_authentic: view::icon_authentic(me),
                    from_world: world.config.game.world_number,
                };
                for session in &reached {
                    send_notice_to(world, session, &message)?;
                }
                if let Some(here) = world.online_player(pm.friend) {
                    let (from, to) = (world.player(p).username.clone(), hash_to_username(pm.friend));
                    crate::feed::FeedRecorder::with(world, |feed, world| {
                        feed.heard_private(world, here, &from, &to, &pm.message)
                    });
                }
            }
            // A client of 204 or below is told the friend is offline or private; a custom client is not
            // (:1345-1346).
            Delivery::Blocked => {
                if world.player(p).profile.legacy_private_message_feedback {
                    offline_or_private(world, p, pm.friend)?;
                }
            }
        }
        let username = world.player(p).username.clone();
        let target = world.online_player(pm.friend);
        world.game_log(Table::PrivateMessageLogs, Some(p), target, &[&username, &pm.message, &friend_name]);
    } else if pm.friend >= 0 && world.social.backbone.account(&friend_name).is_some() {
        // An account offline: a client of 204 or below is told so, another that the player is unavailable
        // (:1359-1363).
        if world.player(p).profile.legacy_private_message_feedback {
            offline_or_private(world, p, pm.friend)?;
        } else {
            items::message(world, p, "Unable to send message - player unavailable.")?;
        }
    }
    Ok(())
}

/// `playerServerMessage(PRIVATE_SEND, …)` (GameStateUpdater.java:1346, :1360): the friend offline or private.
fn offline_or_private(world: &mut GameWorld, p: PlayerId, friend: i64) -> Result<(), Fault> {
    let message = format!("@cya@{} is offline or has privacy mode enabled", hash_to_username(friend));
    send(world, p, outbound::ServerMessage { icon: 0, r#type: PRIVATE_SEND, message })
}

/// `sendPrivateMessageReceived(player, sender, message, true)` (ActionSender.java:1291-1320), counted like any
/// private message: the sender's name and its two icons.
pub fn global_as_private(
    world: &mut GameWorld,
    p: PlayerId,
    sender: &str,
    icon: i32,
    icon_authentic: i32,
    message: &str,
) -> Result<(), Fault> {
    if world_entry::block_global_friend(world, world.player(p)) {
        return Ok(());
    }
    let sent_count = world.social.backbone.next_private_message();
    let world_number = world.config.game.world_number;
    let packet = outbound::GlobalPrivateMessage {
        sender: sender.to_string(),
        icon,
        icon_authentic,
        message: message.to_string(),
        world_number,
        sent_count,
    };
    send(world, p, packet)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    NotAFriend,
    Delivered,
    Blocked,
}

/// Whether a private message from `p` reaches `to` (GameStateUpdater.java:1339-1343): the sender must have it as a
/// friend unless a player mod; it then arrives when the recipient blocks none, or has the sender as a friend and
/// blocks only non-friends, and does not ignore it; a mod's always arrives.
pub fn delivery(world: &GameWorld, p: PlayerId, to: &Peer) -> Delivery {
    let me = world.player(p);
    let block_all = to.block_private(world) == 2;
    let block_none = to.block_private(world) == 0;
    if !me.friends.contains_key(&to.username_hash(world)) && !me.is_player_mod() {
        return Delivery::NotAFriend;
    }
    let own = me.username_hash;
    if ((to.friends_with(world, own) && !block_all) || block_none) && !to.ignoring(world, own) || me.is_mod() {
        return Delivery::Delivered;
    }
    Delivery::Blocked
}

// ---- the global friend (Social.java:141-204) ----

/// `Social.addGlobalFriend`, which content's `Social` calls too (Social.java:141-157).
pub fn add_global_friend(world: &mut GameWorld, p: PlayerId, green: bool) -> Result<(), Fault> {
    if !world.config.custom.want_global_friend {
        return Ok(());
    }
    world.player_mut(p).cache.put("setting_block_global_friend", CacheValue::Bool(false));
    let colour = if green { "@gre@" } else { "@whi@" };
    let req = world.social.global_message_total_level_req(&world.config);
    if world.config.game.global_message_reading_total_level_req == req {
        let line = format!("{colour}You are now able to see & participate in Global chat features!");
        items::quest_message(world, p, &line)?;
    } else {
        items::quest_message(world, p, &format!("{colour}You are now able to read \"Global chat\"."))?;
        let line = format!(
            "@whi@When you reach a total level of {req}, you will be able to send messages to global chat as well."
        );
        items::quest_message(world, p, &line)?;
    }
    items::quest_message(world, p, "@whi@Type @gre@::globalchat@whi@ or @gre@::gc@whi@ for more information.")?;
    admit(world.player_mut(p), GLOBAL);
    send_friend_update(world, p, GLOBAL, "Global$", "")
}

/// `Social.removeGlobalFriend`.
fn remove_global_friend(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    if !world.config.custom.want_global_friend {
        return Ok(());
    }
    world.player_mut(p).cache.put("setting_block_global_friend", CacheValue::Bool(true));
    items::quest_message(world, p, "@whi@You will no longer see any Global chat.")?;
    items::quest_message(world, p, "@whi@Add @gre@Global$@whi@ as a friend if this was a mistake.")?;
    admit(world.player_mut(p), GLOBAL);
    send_friend_update(world, p, GLOBAL, "Global$", "")
}

/// `Social.messagePlayerTheyJustBecameEligibleForGlobalChat` (Social.java:190-204), after a level that lifts the
/// total past the reading requirement of a player neither muted nor muted from global chat (Skills.java:278-285).
pub fn became_eligible_for_global_chat(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let player = world.player(p);
    if super::mutes::is_muted(world, player) || super::mutes::is_global_muted(world, player) {
        return Ok(());
    }
    if !world.config.custom.want_global_friend {
        items::message(world, p, "@gre@You have now met the total level requirement to participate in Global chat!")?;
        return items::message(
            world,
            p,
            "@whi@Use the @gre@::g@whi@ command to send a message to everyone on the server.",
        );
    }
    if world.config.game.global_message_reading_total_level_req > 0 {
        add_global_friend(world, p, true)
    } else {
        items::message(world, p, "@gre@You have now met the total level requirement to participate in Global chat!")
    }
}

// ---- the lists ----

/// `sendFriendList` (ActionSender.java:510-573): each friend as its update has it, in hash order, the global
/// friend left out while blocked; one packet up to 204, an update per friend past it, which is the generator's.
pub fn send_friend_list(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    listing(world.player_mut(p));
    let list = friend_list(world, p);
    send(world, p, list)
}

/// The friends the client holds, as [`send_friend_list`] sends them.
pub fn friend_list(world: &GameWorld, p: PlayerId) -> FriendList {
    let player = world.player(p);
    let held = held(player);
    let mut friends = Vec::with_capacity(player.friends.len().min(held.len()));
    for (hash, name) in &player.friends {
        if !held.contains(hash) {
            continue;
        }
        let former = player.friend_former_names.get(hash).map_or("", String::as_str);
        if let Some(u) = friend_update(world, p, *hash, name, former) {
            friends.push(u);
        }
    }
    FriendList { friends }
}

/// `sendFriendUpdate(player, usernameHash, username, formerName)` (ActionSender.java:597-637): the global friend
/// as online here unless blocked; another as `getPlayerOnlineStatus` has it, with this world's name when it shows.
/// A friend online on another world of the deployment, which upstream never reaches (ActionSender.java:620), shows
/// online there (4) with that world's name (design §8).
pub fn send_friend_update(
    world: &mut GameWorld,
    p: PlayerId,
    hash: i64,
    username: &str,
    former_name: &str,
) -> Result<(), Fault> {
    if !shown_friends(world.player_mut(p)).contains(&hash) {
        return Ok(());
    }
    match friend_update(world, p, hash, username, former_name) {
        Some(u) => send(world, p, u),
        None => Ok(()),
    }
}

/// `UsernameChange.doChangeUsername`'s socials (UsernameChange.java:46-73): each player online here with the old
/// name as a friend has it moved to the new one, a released name's former name shown with "$", and is sent the
/// change (ActionSender.java:908-914); each ignoring it has its ignore moved to the end under the new name, the old
/// kept as its former, and is sent the change (:920-932). A client before 233 is told in a line too.
pub fn renamed(world: &mut GameWorld, former_name: &str, new_name: &str, released: bool) -> Result<(), Fault> {
    let old_hash = username_to_hash(former_name);
    let new_hash = username_to_hash(new_name);
    for other in world.roster.by_index_now() {
        let o = world.player_mut(other);
        if let Some(ordered) = &mut o.ordered {
            ordered.socials.renamed(former_name, new_name, old_hash, new_hash, released);
        }
        let o = world.player_mut(other);
        let (index, own) = (o.index, o.username_hash);
        let held = o.friends.contains_key(&old_hash) && shown_friends(o).contains(&old_hash);
        if o.friends.remove(&old_hash).is_some() {
            let fresh = o.friends.insert(new_hash, new_name.to_string()).is_none();
            o.friend_former_names.remove(&old_hash);
            world.social.friend_index.removed(other, index, old_hash)?;
            if fresh {
                world.social.friend_index.added(other, index, new_hash);
            }
            socials_changed(world, own);
            let kept = if released { format!("${former_name}") } else { former_name.to_string() };
            world.player_mut(other).friend_former_names.insert(new_hash, kept);
            let u = friend_update(world, other, new_hash, new_name, former_name).ok_or_else(Fault::null_pointer)?;
            // sendFriendUpdate's name-change form (ActionSender.java:600-635): the former name tested with its
            // case, the status's lowest bit set.
            let update = FriendUpdate {
                name: u.name,
                former_name: if former_name == new_name { String::new() } else { former_name.to_string() },
                online_status: u.online_status | 1,
                world_name: u.world_name,
                world_number: u.world_number,
            };
            if held && rename_held(world.player_mut(other), old_hash, new_hash) {
                send(world, other, update)?;
            } else if held {
                send_friend_list(world, other)?;
            }
            if world.player(other).client_version < 233 {
                let line = format!("@whi@Your friend @red@\"{former_name}\"@whi@ was renamed to @cya@\"{new_name}\"");
                items::message(world, other, &line)?;
            }
        }
        if world.player(other).ignores.contains(old_hash) {
            let o = world.player_mut(other);
            let held = shown_ignores(o).contains(&old_hash);
            o.ignores.remove_hash(old_hash);
            o.ignores.push(new_hash);
            socials_changed(world, own);
            world.player_mut(other).ignore_former_hashes.insert(new_hash, old_hash);
            let name = hash_to_username(new_hash);
            let former = hash_to_username(old_hash);
            if held {
                let o = world.player_mut(other);
                if o.profile.friend_renames && !shown_ignores(o).contains(&new_hash) {
                    let shown = shown_ignores(o);
                    shown.push(new_hash);
                    shown.retain(|h| *h != old_hash);
                }
                let packet =
                    outbound::IgnoreRenamed { name: name.clone(), former_name: former.clone(), update_existing: true };
                send(world, other, packet)?;
            }
            if world.player(other).client_version < 233 {
                let line = format!("@red@\"{former}\"@whi@ on your ignore list was renamed to @red@\"{name}\"");
                items::message(world, other, &line)?;
            }
        }
    }
    if world.social.check_index {
        check_listers(world, old_hash, &world.social.friend_index.of(old_hash))?;
        check_listers(world, new_hash, &world.social.friend_index.of(new_hash))?;
    }
    Ok(())
}

/// The update [`send_friend_update`] sends; none for the global friend while it is blocked.
fn friend_update(world: &GameWorld, p: PlayerId, hash: i64, username: &str, former_name: &str) -> Option<FriendUpdate> {
    let viewer = world.player(p);
    let mut status = 0;
    let mut world_name = String::new();
    let mut world_number = 0;
    let mut username = username;
    if hash == GLOBAL && world.config.custom.want_global_friend {
        if world_entry::block_global_friend(world, viewer) {
            return None;
        }
        status = 6;
        username = "Global$";
    } else if let Some(other) = backbone::online(world, hash) {
        status = online_status(world, p, &other);
        if status != 0
            && let Some(w) = other.world()
        {
            status = 4;
            world_name = w.name.clone();
            world_number = w.number;
        }
    }
    if (status & 4) != 0 && world_name.is_empty() {
        world_name = world.config.game.server_name.clone();
    }
    let former = if jstr::equals_ignore_case(former_name, username) { "" } else { former_name };
    Some(FriendUpdate {
        name: username.to_string(),
        former_name: former.to_string(),
        online_status: status,
        world_name,
        world_number,
    })
}

/// `getPlayerOnlineStatus` (ActionSender.java:575-590): online and on this world, 4 and 2, or 0.
fn online_status(world: &GameWorld, viewer: PlayerId, other: &Peer) -> i32 {
    let v = world.player(viewer);
    let block_all = other.block_private(world) == 2;
    let block_none = other.block_private(world) == 0;
    if block_none || (other.friends_with(world, v.username_hash) && !block_all) || v.is_mod() { 6 } else { 0 }
}

// ---- what a login, a logout and a privacy change tell others ----

/// `Backbone.publish`: every player of this world told, then the deployment's other worlds.
fn publish(world: &mut GameWorld, n: &Notice) -> Result<(), Fault> {
    let subject = subject_here(world, n);
    everyone(world, n)?;
    world.social.backbone.publish_elsewhere(n, subject);
    Ok(())
}

/// The notice's subject, this world's player as it stands, for its presence to go before the notice
/// (`SharedBackbone.refresh`); none when it is not here.
fn subject_here(world: &GameWorld, n: &Notice) -> Option<crate::social::peer::Presence> {
    let hash = n.subject();
    world.online_player(hash).map(|p| backbone::local_presence(world, p))
}

/// `Backbone.send`: the notice to the player with the hash, wherever it is online.
fn send_notice(world: &mut GameWorld, to: i64, n: &Notice) -> Result<(), Fault> {
    match backbone::online(world, to) {
        Some(session) => send_notice_to(world, &session, n),
        None => Ok(()),
    }
}

/// `Backbone.sendTo`: the notice to one session.
fn send_notice_to(world: &mut GameWorld, session: &Peer, n: &Notice) -> Result<(), Fault> {
    match session {
        Peer::Here(other) => {
            let hash = world.player(*other).username_hash;
            // Online here: no bus place to tell it by.
            one(world, hash, n)
        }
        Peer::Elsewhere(presence) => {
            let subject = subject_here(world, n);
            world.social.backbone.send_elsewhere(presence, n, subject);
            Ok(())
        }
    }
}

/// `World.registerPlayer`: every player alerted of the login, the new one among them (World.java:680-682).
pub fn logged_in(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let username_hash = world.player(p).username_hash;
    publish(world, &Notice::LoggedIn { username_hash })?;
    super::clans::attach(world, p)
}

/// `PlayerSaveRequest.updateFriendsLists`, once the player is out of the world list
/// (PlayerSaveRequest.java:75-79).
pub fn logged_out(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let player = world.player(p);
    let n = Notice::LoggedOut {
        username_hash: player.username_hash,
        username: player.username.clone(),
        former_name: player.former_name.clone(),
    };
    publish(world, &n)?;
    super::clans::unattach(world, p)
}

/// The attributes holding the tick of the player's last private-block notice and its value, and a change since.
const BLOCK_TOLD_TICK: &str = "private_block_told_tick";
const BLOCK_TOLD: &str = "private_block_told";
const BLOCK_PENDING: &str = "private_block_pending";

/// A private-block change's friend updates; `index` the player's as it stands. The first change in a tick is told
/// at once; one more in the same tick waits for the player's message pass, which tells the setting it then has if
/// it is not the one told. A deliberate deviation (design §2, D-privacy-notices).
pub fn private_block_changed(world: &mut GameWorld, p: PlayerId, index: i32) -> Result<(), Fault> {
    let tick = world.tick();
    let attributes = &mut world.player_mut(p).mob.attributes;
    let told = attributes.get(&BLOCK_TOLD_TICK.to_string()).and_then(|v| v.downcast_ref::<i64>()).copied();
    if told == Some(tick) {
        attributes.put(BLOCK_PENDING.to_string(), Rc::new(true));
        return Ok(());
    }
    tell_private_block(world, p, index, tick)
}

fn tell_private_block(world: &mut GameWorld, p: PlayerId, index: i32, tick: i64) -> Result<(), Fault> {
    let player = world.player_mut(p);
    let block = player.privacy[1];
    player.mob.attributes.put(BLOCK_TOLD_TICK.to_string(), Rc::new(tick));
    player.mob.attributes.put(BLOCK_TOLD.to_string(), Rc::new(block));
    let n = Notice::PrivateBlockChanged {
        username_hash: player.username_hash,
        username: player.username.clone(),
        former_name: player.former_name.clone(),
        index,
    };
    publish(world, &n)
}

// ---- Notice.Receiver ----

/// `Notice.Receiver.everyone`: a notice for every player of this world.
pub fn everyone(world: &mut GameWorld, n: &Notice) -> Result<(), Fault> {
    let about = match n {
        Notice::GlobalMessage { .. } => return super::global_chat::arrived(world, n),
        Notice::LoggedIn { username_hash }
        | Notice::LoggedOut { username_hash, .. }
        | Notice::PrivateBlockChanged { username_hash, .. } => *username_hash,
        _ => {
            for other in world.roster.by_index_now() {
                apply(world, other, n, None)?;
            }
            return Ok(());
        }
    };
    // Applying a notice only queues packets, so who is online stands while it runs: the subject is looked up once.
    let mut subject = None;
    if matches!(n, Notice::LoggedIn { .. }) {
        subject = backbone::online(world, about);
        // alerted() reads the subject before the player it alerts, so the walk's first player throws on none.
        if subject.is_none() && world.social.friend_index.count() > 0 {
            return Err(Fault::null_pointer());
        }
    }
    // Each case tests the player's friends first, so only the players who list the subject can be reached; each
    // gets its own packet, so visiting them in world-list order sends what the walk of the whole list sent.
    let listers = world.social.friend_index.of(about);
    if world.social.check_index {
        check_listers(world, about, &listers)?;
    }
    for i in 0..listers.len() {
        apply(world, listers.get(i), n, subject.as_ref())?;
    }
    Ok(())
}

/// The listers are the world list's players with `about` as a friend, in its order.
fn check_listers(world: &GameWorld, about: i64, listers: &Listers) -> Result<(), Fault> {
    let mut i = 0;
    for other in world.roster.by_index_now() {
        let o = world.player(other);
        if o.friends.contains_key(&about) {
            if i >= listers.len() || listers.get(i) != other {
                return Err(Fault::illegal_state(format!("the friend index of {about} lacks {} at {i}", o.username)));
            }
            i += 1;
        }
    }
    if i != listers.len() {
        return Err(Fault::illegal_state(format!(
            "the friend index of {about} holds {} players, the list {i}",
            listers.len()
        )));
    }
    Ok(())
}

/// `Notice.Receiver.one`: a notice for the player with the hash, if it is online here.
pub fn one(world: &mut GameWorld, to: i64, n: &Notice) -> Result<(), Fault> {
    let Some(other) = world.online_player(to) else {
        return Ok(());
    };
    let subject = match n {
        Notice::LoggedIn { username_hash } => backbone::online(world, *username_hash),
        _ => None,
    };
    apply(world, other, n, subject.as_ref())
}

/// `subject`: for a login, its player as [`backbone::online`] reads it.
fn apply(world: &mut GameWorld, other: PlayerId, n: &Notice, subject: Option<&Peer>) -> Result<(), Fault> {
    match n {
        Notice::LoggedIn { .. } => alert_of_login(world, other, subject.ok_or_else(Fault::null_pointer)?),
        Notice::LoggedOut { username_hash, username, former_name } => {
            if world.player(other).friends.contains_key(username_hash) {
                send_friend_update(world, other, *username_hash, username, former_name)?;
            }
            Ok(())
        }
        Notice::PrivateBlockChanged { username_hash, username, former_name, index } => {
            let o = world.player(other);
            if o.friends.contains_key(username_hash) && o.index != *index {
                send_friend_update(world, other, *username_hash, username, former_name)?;
            }
            Ok(())
        }
        Notice::FriendUpdate { about, name, former_name } => {
            // A remove names the friend as the other side's own list does (FriendHandler.java:108-110).
            let o = world.player(other);
            let (name, former) = match name {
                Some(name) => (Some(name.clone()), former_name.clone()),
                None => (o.friends.get(about).cloned(), o.friend_former_names.get(about).cloned()),
            };
            let name = name.ok_or_else(Fault::null_pointer)?;
            let former = former.ok_or_else(Fault::null_pointer)?;
            send_friend_update(world, other, *about, &name, &former)
        }
        Notice::PrivateMessage { from_name, from_icon, message, from_icon_authentic, from_world, .. } => {
            let sent_count = world.social.backbone.next_private_message();
            let packet = outbound::PrivateMessage {
                name: from_name.clone(),
                former_name: from_name.clone(),
                icon: *from_icon,
                icon_authentic: *from_icon_authentic,
                message: message.clone(),
                world_number: *from_world,
                sent_count,
            };
            send(world, other, packet)
        }
        Notice::GlobalMessage { .. } => Err(Fault::illegal_state("a global chat line is queued once, not per player")),
        Notice::Socials { change, .. } => twin_changed(world, other, change),
    }
}

// ---- the name's sessions in the other realms (D-socials-every-realm) ----

/// A login of the name is about to read its socials, on a world whose bus keeps them: each change to them this world
/// applies from now is kept for its join ([`joined`]). A deliberate deviation (design §2, D-socials-every-realm).
pub fn keep(world: &mut GameWorld, hash: i64) {
    if world.social.backbone.read_through().is_none() {
        return;
    }
    let now = world.wall_time();
    world.social.keeping.entry(hash).or_insert_with(|| crate::social::Keeping { since_ms: now, changes: Vec::new() });
}

/// The login of the name let go before its join.
pub fn not_joining(world: &mut GameWorld, hash: i64) {
    if !world.social.keeping.is_empty() {
        world.social.keeping.remove(&hash);
    }
}

/// The logins kept past [`crate::social::KEEPING_MS`]: not coming.
pub fn sweep_keeping(world: &mut GameWorld) {
    if world.social.keeping.is_empty() {
        return;
    }
    let now = world.wall_time();
    world.social.keeping.retain(|_, k| now - k.since_ms < crate::social::KEEPING_MS);
}

/// `p` has joined: the changes to its socials kept since its claim read them that they do not hold, made now, in the
/// bus's order. A deliberate deviation (design §2, D-socials-every-realm).
pub fn joined(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    if world.social.keeping.is_empty() {
        return Ok(());
    }
    let hash = world.player(p).username_hash;
    let Some(k) = world.social.keeping.remove(&hash) else { return Ok(()) };
    for (at, change) in &k.changes {
        changed_elsewhere(world, p, *at, change)?;
    }
    Ok(())
}

/// A change to the name's socials at `at` on the bus, which `session` of this world's made, none for another world's:
/// kept for a login of the name here, and made by its player here where its own session did not make it already.
/// A deliberate deviation (design §2, D-socials-every-realm).
pub fn social(
    world: &mut GameWorld,
    hash: i64,
    at: i64,
    session: Option<i64>,
    change: &SocialChange,
) -> Result<(), Fault> {
    if let Some(k) = world.social.keeping.get_mut(&hash) {
        k.changes.push((at, change.clone()));
    }
    let Some(p) = world.online_player(hash) else { return Ok(()) };
    if session != Some(world.player(p).socials_session) {
        return changed_elsewhere(world, p, at, change);
    }
    let now = world.wall_time();
    if let Some(o) = &mut world.player_mut(p).ordered
        && at > o.at
    {
        o.socials.apply(change, now);
        o.at = at;
    }
    Ok(())
}

/// Another session's change at `at`, made by `p` unless its socials hold it already.
fn changed_elsewhere(world: &mut GameWorld, p: PlayerId, at: i64, change: &SocialChange) -> Result<(), Fault> {
    let now = world.wall_time();
    if let Some(o) = &mut world.player_mut(p).ordered {
        if at <= o.at {
            return Ok(());
        }
        o.socials.apply(change, now);
        o.at = at;
    }
    twin_changed(world, p, change)
}

/// The bus lost changes this world had yet to read: no player here stores its socials again, the bus keeping every
/// change for its next login. A deliberate deviation (design §2, D-socials-every-realm).
pub fn socials_lost(world: &mut GameWorld) {
    world
        .log_line("the bus lost changes to the socials of this world's players: none of them stores its socials again");
    world.social.keeping.clear();
    for p in world.roster.by_index_now() {
        world.player_mut(p).ordered = None;
    }
}

/// A change `p` made to its socials, to every world, the name's sessions in the other realms making it; its own
/// socials as the bus orders them make it once it comes back. It is saved with the player.
fn twins(world: &mut GameWorld, p: PlayerId, change: SocialChange) {
    let player = world.player(p);
    let (username_hash, session) = (player.username_hash, player.socials_session);
    let subject = Some(backbone::local_presence(world, p));
    if !world.social.backbone.twins(username_hash, session, &change, subject) {
        let now = world.wall_time();
        if let Some(o) = &mut world.player_mut(p).ordered {
            o.socials.apply(&change, now);
        }
    }
}

/// `p`'s privacy setting `setting` changed, which every session of the name has.
pub fn privacy_changed(world: &mut GameWorld, p: PlayerId, setting: i32, value: i32) {
    twins(world, p, SocialChange::PrivacyChanged { setting, value });
}

/// A change the name's session in another realm made, made here too, without its limits or lines: what the
/// player's own packet would have done to its lists, its client sent them, and each other player told as that
/// session's world tells those that see it there. A deliberate deviation (design §2, D-socials-every-realm).
fn twin_changed(world: &mut GameWorld, p: PlayerId, change: &SocialChange) -> Result<(), Fault> {
    match change {
        SocialChange::FriendAdded { hash, name, former_name } => {
            list_friend(world, p, *hash, name, former_name);
            send_friend_update(world, p, *hash, name, former_name)?;
            let me = world.player(p);
            let (own, my_name, my_former) = (me.username_hash, me.username.clone(), me.former_name.clone());
            if let Some(affected) = backbone::online(world, *hash)
                && affected.block_private(world) != 2
                && affected.friends_with(world, own)
            {
                let n = Notice::FriendUpdate { about: own, name: Some(my_name), former_name: Some(my_former) };
                send_notice(world, *hash, &n)?;
            }
        }
        SocialChange::FriendRemoved { hash } => {
            let affected = backbone::online(world, *hash);
            unlist_friend(world, p, *hash)?;
            // A client before 205 takes the whole list in place of its own; a later one has no packet that
            // unlists.
            send_friend_list(world, p)?;
            told_of_removal(world, p, *hash, affected)?;
        }
        SocialChange::IgnoreAdded { hash, former_hash } => {
            let player = world.player_mut(p);
            player.ignores.push(*hash);
            let own = player.username_hash;
            socials_changed(world, own);
            world.player_mut(p).ignore_former_hashes.insert(*hash, *former_hash);
            world_entry::send_ignore_list(world, p)?;
        }
        SocialChange::DelayedIgnoreAdded { hash, expires } => {
            let left = (*expires - world.wall_time()) as f64 / f64::from(world.game_tick);
            delay_ignore(world, p, *hash, *expires, (left.ceil() as i64).max(1))?;
        }
        SocialChange::IgnoreRemoved { hash } => {
            remove_ignore(world, p, *hash);
            world_entry::send_ignore_list(world, p)?;
        }
        SocialChange::PrivacyChanged { setting, value } => {
            twin_privacy(world, p, *setting, *value)?;
        }
    }
    Ok(())
}

/// `WorldEntry.twinPrivacy` with the socials' own seams.
fn twin_privacy(world: &mut GameWorld, p: PlayerId, setting: i32, value: i32) -> Result<(), Fault> {
    world_entry::twin_privacy(world, p, setting as usize, value, &mut SocialSeams)
}

/// The world entry's seams the socials answer themselves.
pub struct SocialSeams;

impl world_entry::Seams for SocialSeams {
    fn online(&mut self, world: &GameWorld, viewer: PlayerId, hash: i64) -> Result<Option<world_entry::Peer>, Fault> {
        Ok(entry_peer(world, viewer, hash))
    }

    fn socials_changed(&mut self, world: &mut GameWorld, hash: i64) -> Result<(), Fault> {
        socials_changed(world, hash);
        Ok(())
    }

    fn privacy_changed(&mut self, world: &mut GameWorld, p: PlayerId, i: usize, value: i32) -> Result<(), Fault> {
        privacy_changed(world, p, i as i32, value);
        Ok(())
    }

    fn private_block_changed(&mut self, world: &mut GameWorld, p: PlayerId, index: i32) -> Result<(), Fault> {
        private_block_changed(world, p, index)
    }
}

/// A friend as the world entry's lists read it ([`backbone::online`]).
pub fn entry_peer(world: &GameWorld, viewer: PlayerId, hash: i64) -> Option<world_entry::Peer> {
    let other = backbone::online(world, hash)?;
    Some(world_entry::Peer {
        block_private: other.block_private(world),
        friends_with_viewer: other.friends_with(world, world.player(viewer).username_hash),
        world: other.world().map(|w| (w.name.clone(), w.number)),
    })
}

/// `Social.alertOfLogin` (Social.java:121-133), for `other` as the one alerted.
fn alert_of_login(world: &mut GameWorld, other: PlayerId, p: &Peer) -> Result<(), Fault> {
    if alerted(world, other, p) {
        let (hash, name, former) = (p.username_hash(world), p.username(world), p.former_name(world));
        send_friend_update(world, other, hash, &name, &former)?;
    }
    Ok(())
}

/// Whether `other` hears of `p`'s login: a friend of it that `p` does not hide from (Social.java:126-128).
pub fn alerted(world: &GameWorld, other: PlayerId, p: &Peer) -> bool {
    let block_all = p.block_private(world) == 2;
    let block_none = p.block_private(world) == 0;
    let o = world.player(other);
    o.friends.contains_key(&p.username_hash(world))
        && (block_none || p.friends_with(world, o.username_hash) && !block_all)
}

// ---- what the client holds ----

/// The friends `player`'s client holds, by hash, never more than its profile's `max_friends`. Its login's list is the
/// first in the stored order that fit; a later list keeps those it holds, only those still stored where it takes the
/// list in place of its own, and fills the room with the first it lacks. A friend stored past them stays stored and
/// comes back on a client that holds it; no update about it is sent, which the client would add to its list.
/// A deliberate deviation (design §2, U259).
fn shown_friends(player: &mut Player) -> &mut BTreeSet<i64> {
    if player.shown_friends.is_none() {
        player.shown_friends = Some(held(player));
    }
    player.shown_friends.get_or_insert_with(BTreeSet::new)
}

/// [`shown_friends`], or before the client's first list, the friends it would be sent.
pub fn held(player: &Player) -> BTreeSet<i64> {
    if let Some(shown) = &player.shown_friends {
        return shown.clone();
    }
    let mut first = BTreeSet::new();
    fill(player, &mut first);
    first
}

/// The stored friends `shown` lacks, in the stored order, added while it has room: those added.
fn fill(player: &Player, shown: &mut BTreeSet<i64>) -> Vec<i64> {
    let mut added = Vec::new();
    for hash in player.friends.keys() {
        if shown.len() as i32 >= player.profile.max_friends {
            break;
        }
        if shown.insert(*hash) {
            added.push(*hash);
        }
    }
    added
}

/// A friend newly stored, held when the client's list has room.
fn admit(player: &mut Player, hash: i64) {
    let max = player.profile.max_friends;
    let shown = shown_friends(player);
    if (shown.len() as i32) < max {
        shown.insert(hash);
    }
}

/// What a friend list about to be sent leaves the client holding: those it holds, only those still stored where it
/// takes the list in place of its own, and the room filled with the first it lacks.
pub fn listing(player: &mut Player) {
    let mut shown = std::mem::take(shown_friends(player));
    if player.profile.friend_list_whole {
        shown.retain(|hash| player.friends.contains_key(hash));
    }
    fill(player, &mut shown);
    player.shown_friends = Some(shown);
}

/// A client that logs in holds no list before its login's.
pub fn new_client(player: &mut Player) {
    player.shown_friends = None;
    player.shown_ignores = None;
}

/// The client dropped `hash` from its list itself, as every client does before it asks for the remove. Its room goes
/// to the first stored friend it lacks: by the whole list where it takes one in place of its own, else by that
/// friend's update, which it adds at its list's end.
fn dropped(world: &mut GameWorld, p: PlayerId, hash: i64) -> Result<(), Fault> {
    let player = world.player_mut(p);
    if !shown_friends(player).remove(&hash) {
        return Ok(());
    }
    if player.profile.friend_list_whole {
        let lacking = match &player.shown_friends {
            Some(shown) => player.friends.keys().any(|stored| !shown.contains(stored)),
            None => false,
        };
        return if lacking { send_friend_list(world, p) } else { Ok(()) };
    }
    let mut shown = std::mem::take(shown_friends(player));
    let added = fill(player, &mut shown);
    player.shown_friends = Some(shown);
    for hash in added {
        let player = world.player(p);
        let name = player.friends.get(&hash).cloned().ok_or_else(Fault::null_pointer)?;
        let former = player.friend_former_names.get(&hash).cloned().unwrap_or_default();
        send_friend_update(world, p, hash, &name, &former)?;
    }
    Ok(())
}

/// A held friend renamed, the client then holding the new name: whether its rename is sent. A client that applies a
/// rename itself holds it in the old one's place; another adds it and keeps the old one until its next whole list, so
/// with no room left it is sent the whole list, the new name in the old one's place, instead of the rename.
fn rename_held(player: &mut Player, old_hash: i64, new_hash: i64) -> bool {
    let (renames, max) = (player.profile.friend_renames, player.profile.max_friends);
    let shown = shown_friends(player);
    if renames {
        if shown.insert(new_hash) {
            shown.remove(&old_hash);
        }
        return true;
    }
    if shown.contains(&new_hash) || (shown.len() as i32) < max {
        shown.insert(new_hash);
        return true;
    }
    shown.remove(&old_hash);
    shown.insert(new_hash);
    false
}

/// The ignores the client holds, by hash: those of its last list, as many of the first as its profile's
/// `max_ignore`, with the renames it applied; before its first list, those it would be sent. An ignore stored past
/// them stays stored and ignored, and its rename is not sent.
fn shown_ignores(player: &mut Player) -> &mut Vec<i64> {
    if player.shown_ignores.is_none() {
        player.shown_ignores = Some(first_ignores(player));
    }
    player.shown_ignores.get_or_insert_with(Vec::new)
}

/// How many of the stored ignores, the first, the client is sent.
pub fn ignores_sent(player: &Player) -> usize {
    player.ignores.len().min(usize::try_from(player.profile.max_ignore).unwrap_or(0))
}

/// An ignore list about to be sent: the client then holds its names.
pub fn ignore_listing(player: &mut Player) {
    player.shown_ignores = Some(first_ignores(player));
}

fn first_ignores(player: &Player) -> Vec<i64> {
    player.ignores.iter().take(ignores_sent(player)).copied().collect()
}
