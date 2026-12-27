//! A character's sessions on one world (docs/hosted-engine.md §11), `GameServer`'s: its first, by
//! [`PreLogin::session_of`], and those attached beside it ([`Player::attached`]). One closing while another stays leaves
//! the character in the world, played from the rest. A deliberate deviation (design §2, D-attach).

use super::pre_login::PreLogin;
use crate::model::player::player::Player;
use crate::model::{GameWorld, PlayerId};
use crate::protocol::outbox::Outbox;

/// `p`'s sessions: its first, then those attached beside it.
pub fn sessions(world: &GameWorld, pre: &PreLogin, p: PlayerId) -> Vec<u32> {
    let player = world.player(p);
    let mut out = Vec::with_capacity(1 + player.attached.len());
    if let Some(&s) = pre.session_of.get(&p)
        && pre.session(s).is_some()
    {
        out.push(s);
    }
    out.extend(player.attached.iter().map(|a| a.session));
    out
}

/// `p`'s hosted seat: its first session where that is one, else the first attached; none for none.
pub fn hosted_session(world: &GameWorld, pre: &PreLogin, p: PlayerId) -> Option<u32> {
    sessions(world, pre, p).into_iter().find(|&s| pre.session(s).is_some_and(|s| s.connection.hosted()))
}

/// The outbox of session `s`, one of `p`'s; none for a session not `p`'s.
pub fn outbox_of<'a>(player: &'a mut Player, pre: &PreLogin, p: PlayerId, s: u32) -> Option<&'a mut Outbox> {
    if pre.session_of.get(&p) == Some(&s) {
        return Some(&mut player.out);
    }
    player.attached.iter_mut().find(|a| a.session == s).map(|a| &mut a.out)
}

/// How many sessions `p` has, its first counted while its connection stands (a silent one too, a lost link's), or -1
/// where none may attach: not in the world, leaving, played from the map (whose direct login takes it over), or its
/// session another world's.
pub fn session_count(world: &GameWorld, pre: &PreLogin, p: PlayerId) -> i32 {
    let player = world.player(p);
    if !player.membership.in_world()
        || !player.logged_in
        || player.mob.removed
        || player.unregistering
        || player.logout_queued
        || player.session_lost
        || player.map_controlled
    {
        return -1;
    }
    let standing =
        pre.session_of.get(&p).and_then(|&s| pre.session(s)).is_some_and(|s| !s.closed && !player.connection_closed);
    i32::from(standing) + player.attached.len() as i32
}

/// The memory of `p`'s first seat, which its saves write; none for none.
pub fn hosted_memory(
    world: &GameWorld,
    pre: &PreLogin,
    p: PlayerId,
) -> Option<std::sync::Arc<dyn crate::persist::hosted_memory::Source>> {
    #[cfg(feature = "host")]
    for s in sessions(world, pre, p) {
        if let Some(session) = pre.session(s)
            && session.connection.trusted()
            && let Some(m) = session.connection.hosted_memory()
        {
            return Some(m);
        }
    }
    #[cfg(not(feature = "host"))]
    let _ = (world, pre, p);
    None
}

/// `p`'s session `s` is its first now: the player is a seat's, its view kept of its NPCs and its zone alone, or a
/// client's, its view whole.
pub fn first_session(world: &mut GameWorld, pre: &PreLogin, p: PlayerId, s: u32) {
    let (hosted, trusted, checked, linked) = match pre.session(s) {
        Some(s) => {
            (s.connection.hosted(), s.connection.trusted(), s.connection.views_checked(), s.connection.bot_channel())
        }
        None => (false, false, false, false),
    };
    let memory = hosted_memory(world, pre, p);
    let player = world.player_mut(p);
    player.hosted = hosted;
    player.view_npcs_only = trusted && !checked;
    player.linked = linked;
    player.hosted_memory = memory;
    player.view_out = view_out(hosted && !trusted, player.profile.max_packet_length);
}

/// Where the view updates of a hosted-family channel's player are made, as its custom client's within that client's
/// buffer of `limit`, for the update to write as VIEW records (docs/self-hosted-bots.md §3.3, D-hosted-family); none
/// for any other connection.
pub fn view_out(family: bool, limit: i32) -> Option<Box<crate::protocol::outbox::Outbox>> {
    family.then(|| {
        let mut o = Box::new(crate::protocol::outbox::Outbox::new());
        o.bound(limit);
        o
    })
}

/// `s`, one of its player's sessions, closed: one attached beside the first is let go of; the first, with others
/// standing, is followed by the one attached first, which brings its outbox and its view (a seat keeps the player's,
/// which moves as a seat's from now on). False where the close is the character's last session's, which leaves as a
/// lost connection does, or the player is leaving already.
pub fn detached(world: &mut GameWorld, pre: &mut PreLogin, p: PlayerId, s: u32) -> bool {
    if let Some(i) = world.player(p).attached.iter().position(|a| a.session == s) {
        let gone = world.player_mut(p).attached.remove(i);
        if let Some(mut view) = gone.view {
            world.release_view(&mut view);
        }
        if !world.player(p).logout_queued {
            let memory = hosted_memory(world, pre, p);
            world.player_mut(p).hosted_memory = memory;
            left(world, pre, p, s);
        }
        return true;
    }
    let player = world.player(p);
    if pre.session_of.get(&p) != Some(&s)
        || player.attached.is_empty()
        || player.logout_queued
        || player.unregistering
        || player.connection_closed
    {
        return false;
    }
    let player = world.player_mut(p);
    let mut next = player.attached.remove(0);
    next.out.recorder = player.out.recorder.take();
    pre.session_of.insert(p, next.session);
    std::mem::swap(&mut player.out, &mut next.out);
    match next.view.take() {
        Some(mut view) => {
            std::mem::swap(&mut player.view, &mut view);
            // The first session's view, let go of with it.
            world.release_view(&mut view);
        }
        None if pre.session(next.session).is_none_or(|n| n.connection.trusted()) => world.keep_npcs_only_view(p),
        // A hosted-family channel was written no view while attached: its VIEW begins empty, as a join's.
        None => world.reset_view(p),
    }
    first_session(world, pre, p, next.session);
    left(world, pre, p, s);
    true
}

fn left(world: &mut GameWorld, pre: &mut PreLogin, p: PlayerId, s: u32) {
    pre.filter().remove_player_connection(s);
    world.inbound_session(p, false, i64::from(s));
    let host = pre.session(s).map(|s| s.connection.host_address()).unwrap_or_default();
    let player = world.player(p);
    let line = format!(
        "detach name={} ip={host} index={} sessions={}",
        player.username,
        player.index,
        player.attached.len() + 1
    );
    world.log_line(&line);
}
