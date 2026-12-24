//! Global chat on a world with the global friend (`fastrsc.server.player.GlobalChat`): a private message to
//! `Global$` (`FriendHandler`'s `SOCIAL_SEND_PRIVATE_MESSAGE`, reference FriendHandler.java:161-206), queued and
//! delivered in the global-message phase (`World.processGlobalMessageQueue`, reference World.java:1081-1112) as a
//! QUEST line to everyone who reads global chat, or a private message from `Global$<sender>` to one with
//! `private_message_global`. A recipient who blocks all private messages does not get it. A private message to a
//! player goes to [`super::friends`].
//!
//! Global chat is the whole deployment's (design §8): a line queued here goes to every other world through the
//! backbone, and one from another world is queued at this world's tick boundary, ahead of what this tick's packets
//! queue, then shown in the global-message phase as a line of this world's would be. A world without the global
//! friend neither sends nor shows one.

use super::packets::Cx;
use super::{chat, friends, items, mutes};
use crate::fault::Fault;
use crate::login::world_entry;
use crate::model::player::CacheValue;
use crate::model::{GameWorld, Player, PlayerId};
use crate::persist::game_log_row::Table;
use crate::protocol::outbound;
use crate::social::notice::{Channel, Notice};
use crate::view;
use fastrsc_java::regex::Pattern;
use fastrsc_java::string as jstr;
use fastrsc_prelogin::usernames::username_to_hash;
use std::sync::OnceLock;

/// `ServerConfiguration.MESSAGE_PREFIX` (ServerConfiguration.java:34).
const MESSAGE_PREFIX: &str = "@gre@System message:@whi@ ";

/// A queued line: its sender, this world's player, or for another world's line what stands in for it, and whether
/// that world is of another realm. The phase reads a sender's name, hash, group and icons, as they stood when the
/// line was queued in the same tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlobalMessage {
    /// This world's player; none for another world's line.
    pub sender: Option<PlayerId>,
    pub username_hash: i64,
    pub username: String,
    pub group_id: i32,
    pub is_mod: bool,
    pub icon: i32,
    pub icon_authentic: i32,
    pub message: String,
    pub elsewhere: bool,
    pub other_realm: bool,
}

/// `FriendHandler.process`'s private message to `friend_name`, its line deciphered by the parser.
pub fn private_message(
    world: &mut GameWorld,
    p: PlayerId,
    friend_name: &str,
    encoded: &str,
    _cx: &mut Cx<'_>,
) -> Result<(), Fault> {
    let player = world.player(p);
    if player.in_bounds(190, 720, 240, 770) && !player.is_mod() {
        return items::message(
            world,
            p,
            "@cya@Once you finish the tutorial, this lets you send messages to your friends",
        );
    }
    if mutes::is_muted(world, player) && !friends::elevated_online(world, username_to_hash(friend_name)) {
        if !mutes::is_shadow_muted(player) {
            chat::tell_mute(world, p)?;
        }
        return Ok(());
    }
    let global = (jstr::to_lower_case(friend_name).starts_with("global$")
        || jstr::equals_ignore_case(friend_name, "global"))
        && world.config.custom.want_global_friend;
    // FriendHandler.java:178-184, a speaker of tongues' draws on its tongues stream (reference
    // FriendHandler.java:187).
    let context = if global { "global chat".to_string() } else { format!("{friend_name}'s private messages") };
    let filtered = chat::filter(world, p, encoded, &context);
    let message = if world.player(p).speak_tongues {
        let hash = world.player(p).username_hash;
        let s = world.streams.stream(chat::TONGUES, hash);
        chat::speak_tongues(world, &filtered, s)?
    } else {
        chat::upper_case_all_first(&chat::strip_bad_characters(&filtered))?
    };
    if !global {
        return friends::queue_private_message(world, p, &message, username_to_hash(friend_name));
    }
    if eligible(world, p)? {
        add(world, p, &message);
        let username = world.player(p).username.clone();
        let now = world.wall_time();
        world.snapshots.add(&username, Some(&format!("(Global) {message}")), now);
    }
    Ok(())
}

/// `World.addGlobalMessage(new GlobalMessage(p, message))`: queued for this world's phase, and sent to every other
/// world's. Content's `::g` queues through here too (RegularPlayer.java:668-673).
pub fn add(world: &mut GameWorld, p: PlayerId, line: &str) {
    // Content's ::g text too: a client types no longer line (D-chat-line-length).
    let message = chat::client_line(line);
    let sender = world.player(p);
    let gm = GlobalMessage {
        sender: Some(p),
        username_hash: sender.username_hash,
        username: sender.username.clone(),
        group_id: sender.group_id,
        is_mod: sender.is_mod(),
        icon: view::icon(world, sender),
        icon_authentic: view::icon_authentic(sender),
        message: message.clone(),
        elsewhere: false,
        other_realm: false,
    };
    let n = Notice::GlobalMessage {
        channel: Channel::Global,
        from: sender.username_hash,
        from_name: sender.username.clone(),
        from_group: sender.group_id,
        from_preferred_icon: sender.preferred_icon,
        message,
        other_realm: false,
    };
    world.social.global_chat.push_back(gm);
    world.social.backbone.elsewhere(n);
}

/// Another world's line, at this world's tick boundary: its sender stands in as a player of its name, hash, group
/// and chosen icon, which is all the phase reads of a sender.
pub fn arrived(world: &mut GameWorld, n: &Notice) -> Result<(), Fault> {
    let Notice::GlobalMessage { from, from_name, from_group, from_preferred_icon, message, other_realm, .. } = n else {
        return Err(Fault::illegal_argument("not a global chat line"));
    };
    if !world.config.custom.want_global_friend {
        return Ok(());
    }
    let (icon, icon_authentic) = stand_in_icons(world, *from_group, *from_preferred_icon);
    world.social.global_chat.push_back(GlobalMessage {
        sender: None,
        username_hash: *from,
        username: from_name.clone(),
        group_id: *from_group,
        is_mod: crate::model::player::player::is_mod(*from_group),
        icon,
        icon_authentic,
        message: chat::client_line(message),
        elsewhere: true,
        other_realm: *other_realm,
    });
    Ok(())
}

/// [`view::icon`] and [`view::icon_authentic`] of a sender that is no player here, from its group and chosen icon.
fn stand_in_icons(world: &GameWorld, g: i32, preferred: i32) -> (i32, i32) {
    let admin = g == 0 || g == 1;
    let moderator = crate::model::player::player::is_mod(g);
    let player_mod = g == 8 || moderator;
    let icon = if preferred != -1 && admin {
        preferred
    } else if world.config.custom.want_custom_rank_display {
        match g {
            _ if admin => 0x0100_FF00,
            _ if moderator => 0x0100_00FF,
            5 => 0x01FF_0000,
            7 => 0x014D_33BD,
            _ if player_mod => 0x03FF_FFFF,
            _ => 0,
        }
    } else if admin {
        0x02FF_FFFF
    } else if player_mod {
        0x03FF_FFFF
    } else {
        0
    };
    let staff = moderator || g == 5 || g == 7;
    let chosen = i32::from((preferred & 0xFF) as u8 as i8);
    let authentic = if preferred != -1 && (staff || g == 8 && chosen != 2) {
        chosen
    } else if staff {
        2
    } else if g == 8 {
        1
    } else {
        0
    };
    (icon, authentic)
}

fn system(world: &mut GameWorld, p: PlayerId, text: &str) -> Result<(), Fault> {
    items::message(world, p, &format!("{MESSAGE_PREFIX}{text}"))
}

/// `Player.isElligibleToGlobalChat` (reference Player.java:4485-4541), content's `::g`'s too.
pub fn eligible(world: &mut GameWorld, p: PlayerId) -> Result<bool, Fault> {
    let player = world.player(p);
    let now = world.wall_time();
    if mutes::is_muted(world, player) {
        if !mutes::is_shadow_muted(player) {
            let delay = mutes::mute_expires(player);
            let how = if delay == -1 {
                "permanently muted".to_string()
            } else {
                format!("temporarily muted for {} minutes", (delay.wrapping_sub(now) / 60000) as i32)
            };
            system(world, p, &format!("You are {how}."))?;
        }
        return Ok(false);
    }
    if mutes::is_global_muted(world, player) {
        let g = player.flags.global_mute.ok_or_else(Fault::null_pointer)?;
        if !mutes::is_shadow_muted(player) {
            let how = if g == -1 {
                "permanently muted".to_string()
            } else {
                format!("temporarily muted for {} minutes", (g.wrapping_sub(now) / 1000 / 60) as i32)
            };
            system(world, p, &format!("You are {how} from global chat."))?;
        }
        return Ok(false);
    }
    let say_delay = match player.cache.get("say_delay") {
        None => 0,
        Some(CacheValue::Long(l)) => *l,
        Some(_) => return Err(Fault::illegal_argument("Object found, but not a Long: say_delay")),
    };
    let player_mod = player.is_player_mod();
    let wait_time = if player_mod { 0 } else { i64::from(world.social.global_message_cooldown(&world.config)) };
    if now - say_delay < wait_time {
        let line = format!("You can only send a message to global every {} seconds", wait_time / 1000);
        system(world, p, &line)?;
        return Ok(false);
    }
    let required = world.social.global_message_total_level_req(&world.config);
    if player.total_level() < required && !player_mod {
        let line = format!("You can only send a message to global chat if you have at least {required} total level.");
        items::message(world, p, &line)?;
        items::message(world, p, "Type @gre@::globalchat@whi@ or @gre@::gc@whi@ for more information.")?;
        return Ok(false);
    }
    if player.in_bounds(190, 720, 240, 770) && !player.is_mod() {
        items::message(
            world,
            p,
            "@cya@Once you finish the tutorial, this lets you send messages to everyone on the server",
        )?;
        return Ok(false);
    }
    let threshold = world.social.baby_mode_level_threshold(&world.config);
    if player.total_level() < threshold {
        chat::tell_baby_mode(world, p)?;
        return Ok(false);
    }
    if world.config.custom.want_global_rules_agreement
        && !player.cache.contains_key("accepted_global_rules")
        && !player_mod
    {
        items::message(world, p, "@cya@You must agree to the global chat rules before using global chat")?;
        items::message(world, p, "@cya@Use the ::globalrules command to view them.")?;
        return Ok(false);
    }
    world.player_mut(p).cache.put("say_delay", CacheValue::Long(now));
    Ok(true)
}

/// `World.processGlobalMessageQueue`: each message, then every player in world-list order.
pub fn process(world: &mut GameWorld, players: &[PlayerId]) -> Result<(), Fault> {
    while let Some(gm) = world.social.global_chat.pop_front() {
        let body = codes().replace_all(&gm.message, "").map_err(|e| Fault::illegal_state(e.to_string()))?;
        for &p in players {
            let reader = world.player(p);
            // A player with private_message_global reads global chat as private messages
            // (World.java:1089-1104).
            let as_private = reader.cache.contains_key("private_message_global");
            if gm.elsewhere && !gm.other_realm && reader.username_hash == gm.username_hash {
                // The sender, hopped here since it sent the line: its own world showed it the line already. The
                // name's session in another realm is another player, who reads the line as anyone does:
                // a deliberate deviation (design §2, D-pm-every-realm).
                continue;
            }
            if gm.sender == Some(p) {
                let username = reader.username.clone();
                world.game_log(Table::PrivateMessageLogs, Some(p), None, &[&username, &gm.message, "Global$"]);
                if as_private {
                    let sent =
                        outbound::PrivateMessageSent { name: "Global$".to_string(), message: gm.message.clone() };
                    world.player_mut(p).send(&sent.into())?;
                } else {
                    let line = line(world.player(p), &gm, &body)?;
                    items::quest_message(world, p, &line)?;
                }
            } else if !world_entry::block_global_friend(world, reader) {
                // PRIVACY_BLOCK_PRIVATE_MESSAGES: none or non-friends reads it, all does not.
                let block = reader.privacy_setting(1, reader.profile.custom_privacy_options);
                let reads = block == 0 || block == 1;
                if reads && !reader.ignores.contains(gm.username_hash) || gm.is_mod {
                    if as_private {
                        friends::global_as_private(world, p, &gm.username, gm.icon, gm.icon_authentic, &gm.message)?;
                    } else {
                        let line = line(world.player(p), &gm, &body)?;
                        items::quest_message(world, p, &line)?;
                    }
                    crate::feed::FeedRecorder::with(world, |feed, world| {
                        feed.heard_global(world, p, &gm.username, &gm.message)
                    });
                }
            }
        }
    }
    Ok(())
}

fn codes() -> &'static Pattern {
    static P: OnceLock<Pattern> = OnceLock::new();
    P.get_or_init(|| Pattern::compile("~...~").expect("a constant pattern"))
}

/// The reader's line colour; a colour of another type throws each time, as upstream's does (World.java:1118-1119).
fn colour(to: &Player) -> Result<&str, Fault> {
    match to.cache.get("global_message_color") {
        None => Ok("@cya@"),
        Some(CacheValue::Str(s)) => Ok(s),
        Some(_) => Err(Fault::illegal_argument("Object found, but not an String: global_message_color")),
    }
}

/// `World.formatGlobalQuestMessage` (reference World.java:1142-1177) of one message for one of its readers; `body`
/// is the message less its `~...~` codes.
fn line(to: &Player, gm: &GlobalMessage, body: &str) -> Result<String, Fault> {
    let colour = colour(to)?;
    let mut s = format!("{colour}Global$");
    let group = gm.group_id;
    let prefix = match group {
        0 | 1 => "Admin",
        2 | 3 => "Mod",
        5 | 7 => "Event",
        8 => "Pmod",
        _ => "",
    };
    if prefix.is_empty() {
        s.push_str("@ora@");
    } else {
        s.push_str("@ora@[");
        s.push_str(if group == 8 { "@whi@" } else { "@yel@" });
        s.push_str(prefix);
        s.push_str("@ora@]");
    }
    s.push_str("[@gre@");
    s.push_str(&gm.username);
    s.push_str("@ora@]: ");
    s.push_str(colour);
    s.push_str(body);
    Ok(s)
}
