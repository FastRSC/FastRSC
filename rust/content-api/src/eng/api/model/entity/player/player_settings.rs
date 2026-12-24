//! `PlayerSettings` (model/entity/player/PlayerSettings.java): a player's appearance and privacy, the engine's.

use crate::api::model::entity::player::player::Player;
use crate::api::model::entity::player::player_settings::{BlockingMode, PlayerSettings};
use crate::api::model::player_appearance::PlayerAppearance;
use crate::api::util::rsc::message_type::MessageType;
use crate::cx::Cx;
use crate::eng::api::model::entity::player::player::server_message;
use crate::eng::api::model::player_appearance;
use crate::eng::{engine, handles, world};
use crate::fault::{Fault, Result, Throwable};
use fastrsc_server::login::world_entry;
use fastrsc_server::model::GameWorld;
use fastrsc_server::model::player::CacheValue;

const BLOCK_ALL_CACHES: [&str; 5] = [
    "setting_block_all_chat",
    "setting_block_all_private",
    "setting_block_all_trade",
    "setting_block_all_duel",
    "setting_hide_all_status",
];

/// `PlayerSettings.getAppearance` (PlayerSettings.java:27-29): the player's, as it is now.
pub fn player_settings_get_appearance(cx: &Cx, this: PlayerSettings) -> Result<PlayerAppearance> {
    Ok(player_appearance::of(cx, handles::part_owner(this.0)))
}

/// `PlayerSettings.setAppearance` (PlayerSettings.java:86-88).
pub fn player_settings_set_appearance(cx: &Cx, this: PlayerSettings, pa: PlayerAppearance) -> Result<()> {
    player_appearance::apply_to(cx, pa, handles::part_owner(this.0))
}

/// A slot of the five settings, as a Java array takes an index.
fn slot(i: i32) -> Result<usize> {
    usize::try_from(i).ok().filter(|i| *i < BLOCK_ALL_CACHES.len()).ok_or_else(|| {
        Fault::with(Throwable::ArrayIndexOutOfBoundsException, format!("Index {i} out of bounds for length 5"))
    })
}

/// `Cache.getBoolean` of a block-all key as `flag` reads it: unset is none.
fn stored(w: &GameWorld, p: fastrsc_server::model::PlayerId, i: usize) -> Result<Option<bool>> {
    match w.player(p).cache.get(BLOCK_ALL_CACHES[i]) {
        None => Ok(None),
        Some(CacheValue::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(Fault::with(Throwable::ClassCastException, "the block-all flag is no boolean")),
    }
}

/// `PlayerSettings.getPrivacySetting(i, customClient)` (PlayerSettings.java:70-84): a custom client's setting as
/// stored; an authentic client's 0 none, else 2 all when its block-all flag is set and 1 non-friends when not.
pub fn player_settings_get_privacy_setting(cx: &Cx, this: PlayerSettings, i: i32, custom_client: bool) -> Result<i8> {
    let p = handles::part_owner(this.0);
    let i = slot(i)?;
    world(cx, |w: &mut GameWorld| {
        let held = w.player(p).privacy[i];
        if custom_client || held == 0 {
            return Ok(held as i8);
        }
        Ok(if stored(w, p, i)?.unwrap_or(false) { 2 } else { 1 })
    })
}

/// `toggleBlock` (PlayerSettings.java:112-126): the setting told as it was, then turned, the engine's, and sent.
fn toggle(cx: &Cx, player: Player, i: usize, lifted: &str, set: &str) -> Result<()> {
    let p = handles::player_id(player)?;
    let current =
        world(cx, |w: &mut GameWorld| Ok::<_, Fault>(stored(w, p, i)?.unwrap_or(w.player(p).privacy[i] == 2)))?;
    engine(cx, |w| {
        server_message(w, p, MessageType::QUEST, if current { lifted } else { set })?;
        world_entry::set_privacy_setting(w, p, i, if current { 0 } else { 2 }, &mut world_entry::OfWorld)?;
        world_entry::send_privacy_settings(w, p)
    })
}

pub fn player_settings_toggle_block_chat(cx: &Cx, _this: PlayerSettings, player: Player) -> Result<()> {
    toggle(cx, player, 0, "You will now see all chat messages", "You will no longer see any chat messages from players")
}

pub fn player_settings_toggle_block_private(cx: &Cx, _this: PlayerSettings, player: Player) -> Result<()> {
    toggle(
        cx,
        player,
        1,
        "You will now see all private messages",
        "You will no longer see any private messages from players",
    )
}

pub fn player_settings_toggle_block_trade(cx: &Cx, _this: PlayerSettings, player: Player) -> Result<()> {
    toggle(
        cx,
        player,
        2,
        "You will now receive trade requests",
        "You will no longer receive trade requests from players",
    )
}

/// `PlayerSettings.toggleBlockDuel` (PlayerSettings.java:102-110): a members' world's alone.
pub fn player_settings_toggle_block_duel(cx: &Cx, _this: PlayerSettings, player: Player) -> Result<()> {
    let p = handles::player_id(player)?;
    if !world(cx, |w: &mut GameWorld| w.config.game.member_world) {
        return engine(cx, |w| {
            server_message(w, p, MessageType::QUEST, "Please log into a members world to do this toggle")
        });
    }
    toggle(cx, player, 3, "You will now receive duel requests", "You will no longer receive duel requests from players")
}

/// `BlockingMode.id` (PlayerSettings.java:128-142).
pub fn blocking_mode_id(_cx: &Cx, this: BlockingMode) -> Result<i32> {
    Ok(match this {
        BlockingMode::None => 0,
        BlockingMode::NonFriends => 1,
        BlockingMode::All => 2,
    })
}
