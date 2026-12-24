//! A world's players' account state against the account's row (`fastrsc.server.AccountPlay`,
//! docs/account-changes.md §4.2, §4.6), on the game thread. The play's group and user flags are compared with what
//! the world last knew stored (`Player.account_flags`), and what differs is written as an account change; a state
//! from the store or another world is taken into the play only once every change of the play's own is written, so
//! the latest version applies and no change of the play is lost to an earlier state.

use crate::game_server::GameServer;
use crate::handoff::Handoff;
use crate::model::PlayerId;
use crate::model::player::player::UserFlags;
use crate::model::player::player_cache::CacheValue;
use crate::persist::character_store::{AccountChange, AccountState, Changed, Flag, FlagChange, FlagMode};
use crate::persist::completion::Completion;
use crate::persist::errors::StoreError;
use std::sync::{Arc, Mutex};

/// `UserFlags.get` (CharacterStore.java:648-655): the flag's value, null for none (`map_hidden` false).
fn get(flags: &UserFlags, f: Flag) -> CacheValue {
    match f {
        Flag::MuteExpires => flags.mute_expires.map_or(CacheValue::Null, CacheValue::Long),
        Flag::GlobalMute => flags.global_mute.map_or(CacheValue::Null, CacheValue::Long),
        Flag::ShadowMute => flags.shadow_mute.map_or(CacheValue::Null, CacheValue::Bool),
        Flag::MapHidden => {
            if flags.map_hidden {
                CacheValue::Bool(true)
            } else {
                CacheValue::Null
            }
        }
    }
}

/// The store's flags as the model reads them.
fn model(f: &crate::persist::character_store::UserFlags) -> UserFlags {
    UserFlags {
        mute_expires: f.mute_expires,
        global_mute: f.global_mute,
        shadow_mute: f.shadow_mute,
        map_hidden: f.map_hidden,
    }
}

const FLAGS: [Flag; 4] = [Flag::MuteExpires, Flag::GlobalMute, Flag::ShadowMute, Flag::MapHidden];

/// `AccountPlay.change`: `p`'s play's account state written where it differs from what this world last knew
/// stored.
pub fn change(server: &mut GameServer, p: PlayerId) {
    let player = server.world.player(p);
    let rank = player.group_id != player.account_rank;
    let flags = player.flags.clone();
    let was = player.account_flags.clone();
    let flagged = flags != was;
    if !rank && !flagged {
        return;
    }
    let mut changed = Vec::new();
    if flagged {
        for f in FLAGS {
            if get(&flags, f) != get(&was, f) {
                changed.push(FlagChange {
                    flag: f,
                    value: get(&flags, f),
                    mode: FlagMode::Set,
                    expected: CacheValue::Null,
                });
            }
        }
    }
    let player = server.world.player_mut(p);
    let group = player.group_id;
    player.account_rank = group;
    player.account_flags = flags;
    let change = AccountChange {
        username: player.username.clone(),
        rank: rank.then_some(group),
        banned: None,
        flags: changed,
        kick: false,
        issuer: None,
        action: "in play".to_string(),
        password_of: None,
        command: None,
    };
    write(server, p, change);
}

/// `AccountPlay.lift`: `::ipmute`'s lift of a player's mutes on a world other than the one that lifted the IP's
/// (SuperModerator.java:666-668), as `setMuteExpires` stores it (Player.java:1358-1361): each end set to 0 in
/// play, and written only where the account still holds what this world last knew, so a mute made elsewhere after
/// the lift is not undone.
pub fn lift(server: &mut GameServer, p: PlayerId) {
    change(server, p);
    let player = server.world.player_mut(p);
    let was = player.account_flags.clone();
    let changes = [Flag::GlobalMute, Flag::MuteExpires]
        .into_iter()
        .map(|f| FlagChange { flag: f, value: CacheValue::Long(0), mode: FlagMode::SetIf, expected: get(&was, f) })
        .collect();
    player.flags.global_mute = Some(0);
    player.flags.mute_expires = Some(0);
    player.account_flags = player.flags.clone();
    let change = AccountChange {
        username: player.username.clone(),
        rank: None,
        banned: None,
        flags: changes,
        kick: false,
        issuer: None,
        action: "ip unmute".to_string(),
        password_of: None,
        command: None,
    };
    write(server, p, change);
}

/// `AccountPlay.taken`: a state another world or a tool wrote, taken once the play's own changes, the one made
/// since the last boundary among them, are written.
pub fn taken(server: &mut GameServer, p: PlayerId, s: AccountState) {
    later(server, p, s);
    settle(server, p);
}

/// The player is held for as long as the change is being written, as the Java completion holds its `Player`.
fn write(server: &mut GameServer, p: PlayerId, change: AccountChange) {
    server.world.player_mut(p).account_pending += 1;
    server.world.players.hold(p.0);
    let work = server.logins.store().change_account(change, None);
    then(server, work, move |server, done| {
        server.world.player_mut(p).account_pending -= 1;
        match done {
            Err(e) => {
                let name = server.world.player_name(p);
                server.world.log_line(&format!("ALERT: an account change of {name} was not written: {e}"));
            }
            // `ChangeOutcome.made` (CharacterStore.java:749-751).
            Ok(o) => {
                if o.changed == Changed::Made
                    && let Some(s) = o.state
                {
                    later(server, p, s);
                }
            }
        }
        settle(server, p);
        server.world.players.release(p.0);
    });
}

/// `Handoff.then` for the store's answer: here and now where the game thread waits for its work (lockstep, test
/// mode), else once the answer has come through the world's inbox.
fn then<T: Send + 'static>(
    server: &mut GameServer,
    work: Completion<T>,
    k: impl FnOnce(&mut GameServer, Result<T, StoreError>) + Send + 'static,
) {
    match server.logins.handoff() {
        Handoff::Waiting { .. } => {
            let done = work.join();
            k(server, done);
        }
        Handoff::Queued { inbox, .. } => {
            let inbox = inbox.clone();
            let cell = Arc::new(Mutex::new(Some(work)));
            let taken = cell.clone();
            let held = cell.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            held.as_ref().expect("put above").when_done(move || {
                inbox(Box::new(move |server: &mut GameServer| {
                    let work = taken.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
                    k(server, work.expect("taken once").join());
                }));
            });
        }
    }
}

fn later(server: &mut GameServer, p: PlayerId, s: AccountState) {
    let player = server.world.player_mut(p);
    if player.account_later.as_ref().is_none_or(|l| s.version > l.version) {
        player.account_later = Some(s);
    }
}

/// The latest state taken once nothing of the play's is being written, the play's change since written first.
fn settle(server: &mut GameServer, p: PlayerId) {
    let waiting = |server: &GameServer| {
        let player = server.world.player(p);
        player.account_pending > 0 || player.account_later.is_none()
    };
    if waiting(server) {
        return;
    }
    change(server, p);
    if waiting(server) {
        return;
    }
    if let Some(s) = server.world.player_mut(p).account_later.take() {
        take(server, p, s);
    }
}

/// The account's state `s` into `p`'s play when it is later than what the play holds.
fn take(server: &mut GameServer, p: PlayerId, s: AccountState) {
    let player = server.world.player_mut(p);
    if s.version <= player.account_version {
        return;
    }
    player.account_version = s.version;
    let regrouped = player.group_id != s.rank;
    if regrouped {
        // setGroupID (Player.java:1985-1988), as GameServer.java:258-262 gives it: the appearance flag and the
        // socials' update.
        player.group_id = s.rank;
        player.appearance_changed = true;
    }
    player.flags = model(&s.flags);
    player.account_rank = s.rank;
    player.account_flags = model(&s.flags);
    if regrouped {
        let hash = player.username_hash;
        server.world.social.backbone.socials_changed(hash);
    }
}
