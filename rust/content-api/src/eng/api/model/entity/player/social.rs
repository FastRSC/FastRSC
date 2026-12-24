//! `Social` (model/entity/player/Social.java): a player's friends and ignores, the engine's, and the Global$ friend.

use crate::api::model::entity::player::player::Player;
use crate::api::model::entity::player::social::Social;
use crate::api::util::rsc::message_type::MessageType;
use crate::cx::Cx;
use crate::eng::api::model::entity::player::player::{self as players, server_message};
use crate::eng::{engine, handles, world};
use crate::fault::Result;
use fastrsc_server::action::actions;
use fastrsc_server::login::world_entry;
use fastrsc_server::model::{GameWorld, PlayerId};
use fastrsc_server::protocol::outbound;

pub fn social_is_friends_with(cx: &Cx, this: Social, username_hash: i64) -> Result<bool> {
    let p = handles::part_owner(this.0);
    Ok(world(cx, |w: &mut GameWorld| w.player(p).friends.contains_key(&username_hash)))
}

pub fn social_is_ignoring(cx: &Cx, this: Social, username_hash: i64) -> Result<bool> {
    let p = handles::part_owner(this.0);
    Ok(world(cx, |w: &mut GameWorld| w.player(p).ignores.contains(username_hash)))
}

/// The Global$ friend, shown online on this world, unless the player blocks it (Social.java:38-41).
fn show_global_friend(w: &mut GameWorld, p: PlayerId) -> std::result::Result<(), fastrsc_server::Fault> {
    if world_entry::block_global_friend(w, w.player(p)) {
        return Ok(());
    }
    let world_name = w.config.game.server_name.clone();
    actions::send(
        w,
        p,
        outbound::FriendUpdate {
            name: "Global$".to_string(),
            former_name: String::new(),
            online_status: 6,
            world_name,
            world_number: 0,
        },
    )
}

/// `Social.addGlobalFriend` (Social.java:24-42).
fn add_global_friend(cx: &Cx, player: Player, green: bool) -> Result<()> {
    let p = handles::player_id(player)?;
    if !world(cx, |w: &mut GameWorld| w.config.custom.want_global_friend) {
        return Ok(());
    }
    players::player_get_cache(cx, player)?.store(cx, Some("setting_block_global_friend"), false)?;
    engine(cx, |w| {
        let colour = if green { "@gre@" } else { "@whi@" };
        let (reading, sending) =
            (w.config.game.global_message_reading_total_level_req, w.config.game.global_message_total_level_req);
        if reading == sending {
            let line = format!("{colour}You are now able to see & participate in Global chat features!");
            server_message(w, p, MessageType::QUEST, &line)?;
        } else {
            server_message(w, p, MessageType::QUEST, &format!("{colour}You are now able to read \"Global chat\"."))?;
            let line = format!(
                "@whi@When you reach a total level of {sending}, you will be able to send messages to global chat as well."
            );
            server_message(w, p, MessageType::QUEST, &line)?;
        }
        let line = "@whi@Type @gre@::globalchat@whi@ or @gre@::gc@whi@ for more information.";
        server_message(w, p, MessageType::QUEST, line)?;
        show_global_friend(w, p)
    })
}

/// `Social.toggleGlobalFriend` (Social.java:52-72).
pub fn social_toggle_global_friend(cx: &Cx, _this: Social, player: Player) -> Result<()> {
    let p = handles::player_id(player)?;
    if !world(cx, |w: &mut GameWorld| w.config.custom.want_global_friend) {
        return Ok(());
    }
    let cache = players::player_get_cache(cx, player)?;
    let current = cache.has_key(cx, Some("setting_block_global_friend"))?
        && cache.get_boolean(cx, Some("setting_block_global_friend"))?;
    engine(cx, |w| {
        if current {
            let line = "You will now be able to see & participate in Global chat features.";
            server_message(w, p, MessageType::QUEST, line)
        } else {
            server_message(w, p, MessageType::QUEST, "You will no longer see any Global chat.")?;
            server_message(w, p, MessageType::QUEST, "Manually remove the Global$ friend or relog.")
        }
    })?;
    cache.store(cx, Some("setting_block_global_friend"), !current)?;
    engine(cx, |w| show_global_friend(w, p))
}

/// `Social.messagePlayerOffTutorialIfTheyAreEligibleForGlobalChat` (Social.java:74-94).
pub fn social_message_player_off_tutorial_if_they_are_eligible_for_global_chat(
    cx: &Cx,
    _this: Social,
    player: Option<Player>,
) -> Result<()> {
    let Some(player) = player else { return Ok(()) };
    handles::player_id(player)?;
    let (chat, friend, reading, sending) = world(cx, |w: &mut GameWorld| {
        let c = &w.config;
        (
            c.custom.want_global_chat,
            c.custom.want_global_friend,
            c.game.global_message_reading_total_level_req,
            c.game.global_message_total_level_req,
        )
    });
    if !chat && !friend {
        return Ok(());
    }
    let total = players::player_get_total_level(cx, player)?;
    if total < reading {
        return Ok(());
    }
    if !friend {
        if total >= sending {
            let line = "@whi@Use the @gre@::g@whi@ command to send a message to everyone on the server.";
            players::player_message(cx, player, Some(line))?;
        } else {
            players::player_message(cx, player, Some(&format!("@whi@Once you reach a skill total of {reading},")))?;
            let line = "you will be able to use the @gre@::g@whi@ command to send a message to everyone on the server.";
            players::player_message(cx, player, Some(line))?;
        }
        return Ok(());
    }
    add_global_friend(cx, player, true)
}
