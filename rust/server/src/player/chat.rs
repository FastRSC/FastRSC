//! Public chat (`fastrsc.server.player.Chat`), upstream's `ChatHandler` (handlers/ChatHandler.java): a player's
//! public chat, filtered and cased, set as its chat message for the view to carry in this tick's appearance
//! updates. Mutes, tutorial island and baby mode leave the line unfiltered and mark it muted, which only elevated
//! players see. Its filter and casing are content's too (`MessageFilter.filter`, `DataConversions`).

use super::packets::Cx;
use super::{items, mutes, word_filter};
use crate::fault::Fault;
use crate::model::mob::ChatLine;
use crate::model::player::player::Force;
use crate::model::{GameWorld, MobRef, PlayerId};
use crate::persist::game_log_row::Table;
use crate::rng::StreamId;
use fastrsc_java::character;

/// `Chat.MAX_LINE`.
pub const MAX_LINE: usize = 80;

/// `DataConversions.characters`: a character outside it becomes a space (DataConversions.java:33-40).
const CHARACTERS: &str =
    " etaoihnsrdlumwcyfgpbvkxjqz0123456789 !?.,:;()-&*\\'@#+=£$%\"[]{}~ABCDEFGHIJKLMNOPQRSTUVWXYZ<>^_|/";

/// The stream a speaker of tongues garbles its lines on, its own (reference Streams.TONGUES).
pub const TONGUES: &str = "tongues";

/// A chat line, public, private or global, cut to [`MAX_LINE`] chars. A client never sends a longer one.
/// A deliberate deviation (design §2, D-chat-line-length).
pub fn client_line(line: &str) -> String {
    let units: Vec<u16> = line.encode_utf16().collect();
    if units.len() > MAX_LINE { String::from_utf16_lossy(&units[..MAX_LINE]) } else { line.to_string() }
}

/// What a muted player is told of its mute, at a chat line (`Chat.handle`) or a private message
/// (`GlobalChat.privateMessage`).
pub(super) fn tell_mute(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let expires = mutes::mute_expires(world.player(p));
    let how = if expires == -1 { "permanently" } else { "temporarily" };
    items::message(world, p, &format!("You have been {how} muted."))?;
    if expires != -1 {
        let minutes = (expires.wrapping_sub(world.wall_time()) / 60000) as i32;
        items::message(world, p, &format!("This mute will expire in {minutes} minutes."))?;
        items::message(world, p, "To prevent further mutes please read the rules")?;
    }
    Ok(())
}

/// What a player under the baby mode threshold is told (ChatHandler.java:36-43).
pub(super) fn tell_baby_mode(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let threshold = world.social.baby_mode_level_threshold(&world.config);
    items::message(
        world,
        p,
        "Sorry, but someone we banned for breaking our rules is actively throwing a tantrum right now.",
    )?;
    let line = format!(
        "New accounts are not allowed to speak until they've reached {threshold} total level during this time."
    );
    items::message(world, p, &line)
}

/// `ChatHandler.process` (ChatHandler.java:16-85).
pub fn handle(world: &mut GameWorld, p: PlayerId, message: &str, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    let muted = mutes::is_muted(world, world.player(p));
    if muted && !mutes::is_shadow_muted(world.player(p)) {
        tell_mute(world, p)?;
    }
    let sender = world.player(p);
    let elevated = sender.has_elevated_privileges();
    let tutorial = sender.in_bounds(190, 720, 240, 770);
    if !elevated && tutorial {
        items::message(world, p, "Once you finish the tutorial, typing here sends messages to nearby players")?;
    }
    let threshold = world.social.baby_mode_level_threshold(&world.config);
    let baby_mode = world.player(p).total_level() < threshold;
    let muted_chat = (tutorial || muted || baby_mode) && !elevated;
    let mut message = message.to_string();
    if !muted_chat {
        message = filter(world, p, &message, "public chat");
    }
    if baby_mode {
        tell_baby_mode(world, p)?;
        // With no Discord service the line goes on as it does with one, a deliberate deviation (design §2, U108).
        let sender = world.player(p);
        let event = crate::ops::ops_event::OpsEvent::BabyModeFiltered {
            at: world.wall_time(),
            world: world.config.game.server_name.clone(),
            player: sender.username.clone(),
            x: sender.mob.x,
            y: sender.mob.y,
            context: "public chat".to_string(),
            typed: message.clone(),
        };
        world.ops_events.accept(event);
    }
    let cased = if world.player(p).speak_tongues {
        // ChatHandler.java:46-50, its draws on the speaker's tongues stream (reference ChatHandler.java:53).
        let hash = world.player(p).username_hash;
        let s = world.streams.stream(TONGUES, hash);
        speak_tongues(world, &message, s)?
    } else {
        match upper_case_all_first(&strip_bad_characters(&message)) {
            Ok(cased) => cased,
            Err(_) => {
                // An empty line: PayloadProcessorManager.processed fails, and the player is asked to leave
                // (Player.java:2520-2523).
                world.player_mut(p).unregister_with(
                    Force::WaitUntilCombatEnds,
                    Some(crate::persist::login_history::End::Error),
                    Some("malformed packet".to_string()),
                );
                return Ok(());
            }
        }
    };
    // ChatHandler.java:55-73: a moderator's line is said by what it possesses, a player only for an admin and a
    // line that is no command; UpdateFlags.setChatMessage: a second line in one tick replaces the first.
    let sender = world.player(p);
    match sender.mob.possessing {
        Some(MobRef::Player(possessed)) if sender.is_admin() => {
            if !fastrsc_java::string::trim(&cased).starts_with("::") {
                world.player_mut(possessed).mob.chat = Some(ChatLine::typed(cased.clone(), None, muted_chat));
            }
        }
        Some(MobRef::Npc(possessed)) => {
            world.npc_mut(possessed).mob.chat = Some(ChatLine::typed(cased.clone(), None, false));
        }
        _ => world.player_mut(p).mob.chat = Some(ChatLine::typed(cased.clone(), None, muted_chat)),
    }
    // ChatHandler.java:76-84, whoever said the line: a muted player's logged as muted; the tutorial's and baby
    // mode's not at all.
    let username = world.player(p).username.clone();
    if muted_chat {
        if muted {
            world.game_log(Table::ChatLogs, Some(p), None, &[&username, &format!("(MUTED) {cased}")]);
        }
        return Ok(());
    }
    world.game_log(Table::ChatLogs, Some(p), None, &[&username, &cased]);
    let now = world.wall_time();
    world.snapshots.add(&username, Some(&cased), now);
    Ok(())
}

/// `MessageFilter.filter` (MessageFilter.java:128-283): the world's word lists; `context` names the line in an
/// alert.
pub fn filter(world: &mut GameWorld, sender: PlayerId, message: &str, context: &str) -> String {
    word_filter::filter(world, sender, message, context)
}

/// `DataConversions.random(low, high)` (DataConversions.java:493-495).
fn random(world: &mut GameWorld, s: StreamId, low: i32, high: i32) -> Result<i32, Fault> {
    Ok(low + world.streams.next_int_below(s, high - low + 1)?)
}

/// `DataConversions.speakTongues` (DataConversions.java:294-337), its draws on `s`: past each colour code's five
/// characters, a character may become an apostrophe, a vowel becomes another of its case, and another letter but A
/// or a becomes one of its case one time in six.
pub fn speak_tongues(world: &mut GameWorld, common_tongue: &str, s: StreamId) -> Result<String, Fault> {
    const VOWELS: [u8; 5] = *b"aeiou";
    const VOWELS_UPPER: [u8; 5] = *b"AEIOU";
    let mut babble: Vec<u16> = common_tongue.encode_utf16().collect();
    let mut idx = 0usize;
    while idx < babble.len() {
        if babble[idx] == u16::from(b'@') {
            idx += 5;
            if idx >= babble.len() {
                break;
            }
        }
        let high = random(world, s, 7, 13)?;
        if random(world, s, 0, high)? == 0 {
            babble[idx] = u16::from(b'\'');
        }
        let c = babble[idx];
        if let Some(b) = u8::try_from(c).ok().filter(u8::is_ascii) {
            if VOWELS_UPPER.contains(&b) {
                babble[idx] = u16::from(VOWELS_UPPER[random(world, s, 0, 4)? as usize]);
            } else if VOWELS.contains(&b) {
                babble[idx] = u16::from(VOWELS[random(world, s, 0, 4)? as usize]);
            } else if b > b'A' && b <= b'Z' {
                if random(world, s, 0, 5)? == 0 {
                    babble[idx] = random(world, s, i32::from(b'A'), i32::from(b'Z'))? as u16;
                }
            } else if b > b'a' && b <= b'z' && random(world, s, 0, 5)? == 0 {
                babble[idx] = random(world, s, i32::from(b'a'), i32::from(b'z'))? as u16;
            }
        }
        idx += 1;
    }
    Ok(String::from_utf16_lossy(&babble))
}

/// `DataConversions.stripBadCharacters` (DataConversions.java:232-242): a space for code 0 too.
pub fn strip_bad_characters(value: &str) -> String {
    let allowed: Vec<u16> = CHARACTERS.encode_utf16().collect();
    let space = u16::from(b' ');
    let out: Vec<u16> = value.encode_utf16().map(|c| if allowed.contains(&c) { c } else { space }).collect();
    String::from_utf16_lossy(&out)
}

/// `DataConversions.upperCaseAllFirst` (DataConversions.java:244-291): the first letter upper, a letter after a
/// full stop, '!' or '?' upper, one after a space or a mark kept upper if typed so, every other lower. Throws on
/// an empty string, as upstream does.
pub fn upper_case_all_first(value: &str) -> Result<String, Fault> {
    let a: Vec<u16> = value.encode_utf16().collect();
    let upper = |c: u16| character::to_upper_case(u32::from(c)) as u16;
    let lower = |c: u16| character::to_lower_case(u32::from(c)) as u16;
    let is_upper = |c: u16| character::is_upper_case(u32::from(c));
    let at = |i: usize| -> Result<u16, Fault> {
        a.get(i)
            .copied()
            .ok_or_else(|| Fault::index_out_of_bounds(format!("Index {i} out of bounds for length {}", a.len())))
    };
    let mut s: Vec<u16> = Vec::with_capacity(a.len());
    let mut i = 0usize;
    while !character::is_letter(u32::from(at(i)?)) {
        s.push(a[i]);
        i += 1;
        if s.len() == a.len() {
            return Ok(String::from_utf16_lossy(&s));
        }
    }
    s.push(if is_upper(a[i]) { a[i] } else { upper(a[i]) });
    i += 1;
    while i < a.len() {
        let c = a[i - 1];
        let mark = character::is_whitespace(u32::from(c)) || u8::try_from(c).is_ok_and(|b| b"':_#@-/\\|".contains(&b));
        let ends = u8::try_from(c).is_ok_and(|b| b".!?".contains(&b));
        if ends || (mark && is_upper(a[i])) {
            s.push(upper(a[i]));
        } else {
            s.push(lower(a[i]));
        }
        i += 1;
    }
    Ok(String::from_utf16_lossy(&s))
}
