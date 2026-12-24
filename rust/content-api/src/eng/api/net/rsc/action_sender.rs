//! `ActionSender` (net/rsc/ActionSender.java): what content sends a player.

use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
use crate::api::model::shop::Shop;
use crate::api::util::rsc::message_type::MessageType;
use crate::cx::Cx;
use crate::eng::api::model::entity::player::player as players;
use crate::eng::handles;
use crate::eng::objects;
use crate::eng::{engine, world};
use crate::fault::{Fault, Result, Throwable};
use crate::lang::List;
use fastrsc_server::action::actions;
use fastrsc_server::login::world_entry;
use fastrsc_server::model::PlayerId;
use fastrsc_server::player::{items, parties, sleep};
use fastrsc_server::protocol::outbound;

/// The player a sender is given, which it dereferences.
fn to(player: Option<Player>) -> Result<PlayerId> {
    handles::player_id(player.ok_or_else(Fault::null)?)
}

/// `ActionSender.showShop` (ActionSender.java:1943-1970): the engine's 101.
pub fn show_shop(cx: &Cx, player: Option<Player>, shop: Option<Shop>) -> Result<()> {
    let p = handles::player_id(player.ok_or_else(Fault::null)?)?;
    let at = objects::shop(cx, shop.ok_or_else(Fault::null)?)?.registered()?;
    engine(cx, |w| w.show_shop(p, at))
}

/// `ActionSender.sendBox` (ActionSender.java:793-802): 89, or 222 for the big one.
pub fn send_box(cx: &Cx, player: Option<Player>, message: &str, big: bool) -> Result<()> {
    let p = to(player)?;
    engine(cx, |w| actions::send(w, p, outbound::Box { big, message: message.to_string() }))
}

/// `ActionSender.sendTeleBubble` (ActionSender.java:1659-1664): 36, at its offset from the player.
pub fn send_tele_bubble(cx: &Cx, player: Option<Player>, x: i32, y: i32, grab: bool) -> Result<()> {
    let p = to(player)?;
    engine(cx, |w| {
        fastrsc_server::feed::FeedRecorder::with(w, |feed, w| feed.bubble(w, p, x, y, grab));
        let (px, py) = (w.player(p).mob.x, w.player(p).mob.y);
        actions::send(w, p, outbound::TeleBubble { grab, dx: x.wrapping_sub(px), dy: y.wrapping_sub(py) })
    })
}

/// `ActionSender.sendMessage(player, sender, type, message, icon, colour)` (ActionSender.java:1241-1263): the
/// coloured form for a colour that is neither none nor empty, else the sender's when there is one.
pub fn send_message(
    cx: &Cx,
    player: Option<Player>,
    sender: Option<Player>,
    kind: Option<MessageType>,
    message: Option<&str>,
    icon_sprite: i32,
    color_string: Option<&str>,
) -> Result<()> {
    let p = to(player)?;
    let coloured = color_string.is_some_and(|c| !c.is_empty());
    let kind = kind.ok_or_else(Fault::null)?.get_rs_id();
    let sender = sender.map(|s| players::player_get_username(cx, s)).transpose()?;
    let message = message.ok_or_else(Fault::null)?.to_string();
    engine(cx, |w| match (coloured, sender) {
        (true, sender) => actions::send(
            w,
            p,
            outbound::ServerMessageColoured {
                icon: icon_sprite,
                r#type: kind,
                message,
                sender,
                colour: color_string.map(str::to_string),
            },
        ),
        (false, Some(sender)) => {
            actions::send(w, p, outbound::ServerMessageFrom { icon: icon_sprite, r#type: kind, message, sender })
        }
        (false, None) => actions::send(w, p, outbound::ServerMessage { icon: icon_sprite, r#type: kind, message }),
    })
}

/// `ActionSender.sendSound` (ActionSender.java:1343-1352), the engine's: members worlds only.
pub fn send_sound(cx: &Cx, player: Player, sound_name: Option<&str>) -> Result<()> {
    let p = handles::player_id(player)?;
    if !world(cx, |w| w.config.game.member_world) {
        return Ok(());
    }
    let name = sound_name.ok_or_else(Fault::null)?;
    engine(cx, |w| items::play_sound(w, p, name))
}

/// `ActionSender.sendInventory` (ActionSender.java:967-998), the engine's; nothing for no player.
pub fn send_inventory(cx: &Cx, player: Option<Player>) -> Result<()> {
    let Some(player) = player else { return Ok(()) };
    let p = handles::player_id(player)?;
    engine(cx, |w| world_entry::send_inventory(w, p))
}

/// `ActionSender.sendInventoryUpdateItem` (ActionSender.java:1000-1031): the slot's item as the client shows it,
/// an empty slot as zeros; the whole inventory to a client without slot updates.
pub fn send_inventory_update_item(cx: &Cx, player: Option<Player>, slot: i32) -> Result<()> {
    let p = to(player)?;
    engine(cx, |w| {
        if !w.player(p).profile.inventory_slot_updates {
            return world_entry::send_inventory(w, p);
        }
        let held = usize::try_from(slot).ok().and_then(|i| w.player(p).inventory.iter().nth(i).cloned());
        let item = match held {
            None => outbound::Shown { id: 0, amount: 0, noted: false, wielded: false },
            Some(i) => world_entry::shown(w, w.player(p), &i)?,
        };
        actions::send(w, p, outbound::InventoryUpdateItem { slot, item })
    })
}

/// `ActionSender.sendEquipmentStats(player)` (ActionSender.java:731-733), the engine's.
pub fn send_equipment_stats(cx: &Cx, player: Player) -> Result<()> {
    send_equipment_stats_player_i32(cx, player, -1)
}

/// `ActionSender.sendEquipmentStats(player, slot)` (ActionSender.java:735-773): the totals, and for a slot its
/// item.
pub fn send_equipment_stats_player_i32(cx: &Cx, player: Player, slot: i32) -> Result<()> {
    let p = handles::player_id(player)?;
    engine(cx, |w| {
        if slot == -1 {
            return world_entry::send_equipment_stats(w, p);
        }
        let stats = world_entry::equipment_stats(w, w.player(p))?;
        actions::send(w, p, stats)?;
        items::send_equipment_slot(w, p, slot)
    })
}

/// `ActionSender.sendAppearanceScreen` (ActionSender.java:660-676), the engine's.
pub fn send_appearance_screen(cx: &Cx, player: Option<Player>) -> Result<()> {
    let p = to(player)?;
    engine(cx, |w| world_entry::send_appearance_screen(w, p))
}

/// `ActionSender.sendYoptinScreen` (ActionSender.java:678-684).
pub fn send_yoptin_screen(cx: &Cx, player: Option<Player>) -> Result<()> {
    let p = to(player)?;
    engine(cx, |w| actions::send(w, p, outbound::Yoptin {}))
}

/// `ActionSender.sendPlayerOnBlackHole` (ActionSender.java:918-920): whether the player stands on it.
pub fn send_player_on_black_hole(cx: &Cx, player: Player) -> Result<()> {
    let p = handles::player_id(player)?;
    engine(cx, |w| {
        let on = w.player(p).in_bounds(303, 3298, 307, 3302);
        world_entry::send_on_black_hole(w, p, on)
    })
}

/// `ActionSender.sendPlayerOnTutorial` (ActionSender.java:922-925): on the island, on a world that offers the skip.
pub fn send_player_on_tutorial(cx: &Cx, player: Player) -> Result<()> {
    let p = handles::player_id(player)?;
    engine(cx, |w| {
        let on = w.player(p).in_bounds(190, 720, 240, 770) && w.config.custom.show_tutorial_skip_option;
        world_entry::send_on_tutorial(w, p, on)
    })
}

/// `ActionSender.sendEnterSleep` (ActionSender.java:1601-1647), the engine's.
pub fn send_enter_sleep(cx: &Cx, player: Option<Player>) -> Result<()> {
    let p = to(player)?;
    engine(cx, |w| sleep::enter_sleep(w, p))
}

/// `ActionSender.showBank` (ActionSender.java:1884-1911), the engine's.
pub fn show_bank(cx: &Cx, player: Player) -> Result<()> {
    let p = handles::player_id(player)?;
    engine(cx, |w| items::show_bank(w, p))
}

/// `ActionSender.showBankOther` (ActionSender.java:1913-1941): the bank screen over the items given.
pub fn show_bank_other(cx: &Cx, player: Player, bank: Option<List<Item>>) -> Result<()> {
    let p = handles::player_id(player)?;
    let mut shown = Vec::new();
    for i in bank.ok_or_else(Fault::null)?.to_vec() {
        shown.push(objects::item(cx, i)?.item.clone());
    }
    engine(cx, |w| items::show_bank_of(w, p, &shown))
}

/// `ActionSender.sendOpenAuctionHouse` (ActionSender.java:1972-1976), the market's. A world without the auction
/// house opens nothing, a deliberate deviation (design §2, U80).
pub fn send_open_auction_house(cx: &Cx, player: Option<Player>) -> Result<()> {
    let p = to(player)?;
    engine(cx, |w| {
        if w.market.is_none() {
            return Ok(());
        }
        fastrsc_server::market::add_request_open_auction_house_task(w, p)
    })
}

/// `ActionSender.sendParty` (ActionSender.java:1486-1514), the engine's.
pub fn send_party(cx: &Cx, player: Option<Player>) -> Result<()> {
    let p = to(player)?;
    engine(cx, |w| parties::send_party(w, p))
}

/// `ActionSender.showPointsToGp` (ActionSender.java:2077-2079).
pub fn show_points_to_gp(cx: &Cx, player: Player) -> Result<()> {
    let p = handles::player_id(player)?;
    engine(cx, |w| actions::send(w, p, outbound::OpenPkPointsToGpRatio {}))
}

/// `ActionSender.sendRemoveProgressBar` (ActionSender.java:2023-2027).
pub fn send_remove_progress_bar(cx: &Cx, player: Player) -> Result<()> {
    let p = handles::player_id(player)?;
    engine(cx, |w| actions::send(w, p, outbound::ProgressBar { interface_id: 2, delay: 0, times_repeat: 0 }))
}

/// `ActionSender.showFishingTrawlerInterface` (ActionSender.java:2259-2264).
pub fn show_fishing_trawler_interface(cx: &Cx, player: Option<Player>) -> Result<()> {
    let p = to(player)?;
    engine(cx, |w| actions::send(w, p, outbound::Built { opcode: 133, payload: vec![6, 0] }))
}

/// `ActionSender.updateFishingTrawler` (ActionSender.java:2273-2283): the water and the fish as shorts, the minutes
/// and the net as bytes.
pub fn update_fishing_trawler(
    cx: &Cx,
    player: Option<Player>,
    water_level: i32,
    minutes_left: i32,
    fish_caught: i32,
    net_broken: bool,
) -> Result<()> {
    let p = to(player)?;
    let payload = vec![
        6,
        1,
        (water_level >> 8) as u8,
        water_level as u8,
        (fish_caught >> 8) as u8,
        fish_caught as u8,
        minutes_left as u8,
        u8::from(net_broken),
    ];
    engine(cx, |w| actions::send(w, p, outbound::Built { opcode: 133, payload }))
}

/// `ActionSender.hideFishingTrawlerInterface` (ActionSender.java:1818-1823).
pub fn hide_fishing_trawler_interface(cx: &Cx, player: Option<Player>) -> Result<()> {
    let p = to(player)?;
    engine(cx, |w| actions::send(w, p, outbound::Built { opcode: 133, payload: vec![6, 2] }))
}

/// `ActionSender.sendIronManMode` (ActionSender.java:2035-2043).
pub fn send_iron_man_mode(cx: &Cx, player: Player) -> Result<()> {
    let p = handles::player_id(player)?;
    engine(cx, |w| {
        let (mode, restriction) = (w.player(p).iron_man, w.player(p).iron_man_restriction);
        actions::send(w, p, outbound::IronMan { interface_id: 2, action: 0, r#type: mode, restriction })
    })
}

/// `ActionSender.sendIronManInterface` (ActionSender.java:2045-2051).
pub fn send_iron_man_interface(cx: &Cx, player: Player) -> Result<()> {
    let p = handles::player_id(player)?;
    engine(cx, |w| actions::send(w, p, outbound::IronMan { interface_id: 2, action: 1, r#type: 0, restriction: 0 }))
}

/// `players.get(i)` of the list the online list names.
fn at<T: Clone>(all: &[T], i: usize) -> Result<T> {
    all.get(i).cloned().ok_or_else(|| Fault::new(Throwable::IndexOutOfBoundsException))
}

/// `ActionSender.sendOnlineList` (ActionSender.java:1667-1750): the custom client's 136; an authentic client's
/// box where it has one, else lines of about 70 characters, twenty players unless all are asked for.
pub fn send_online_list(
    cx: &Cx,
    player: Player,
    players: List<Player>,
    locations: List<String>,
    online: i32,
    retro_client_lists_all: bool,
) -> Result<()> {
    let p = handles::player_id(player)?;
    let (custom, message_box) = world(cx, |w| {
        let profile = &w.player(p).profile;
        (profile.custom_client(), profile.message_box)
    });
    let (listed, locations) = (players.to_vec(), locations.to_vec());
    let quest = |line: String| engine(cx, |w| players::server_message(w, p, MessageType::QUEST, &line));
    if custom {
        let mut b = vec![(online >> 8) as u8, online as u8];
        for (i, listed) in listed.iter().enumerate() {
            b.extend_from_slice(players::player_get_username(cx, *listed)?.as_bytes());
            b.push(10);
            b.extend_from_slice(&players::player_get_icon(cx, *listed)?.to_be_bytes());
            b.extend_from_slice(at(&locations, i)?.as_bytes());
            b.push(10);
        }
        return engine(cx, |w| actions::send(w, p, outbound::Built { opcode: 136, payload: b }));
    }
    if message_box {
        let mut text = format!("@lre@Players online @gre@({online}) %");
        for (i, listed_player) in listed.iter().enumerate() {
            text.push_str("@whi@");
            text.push_str(&players::player_get_username(cx, *listed_player)?);
            let location = at(&locations, i)?;
            if !location.is_empty() {
                text.push_str(&format!(" @yel@({location})"));
            }
            if i + 1 != listed.len() {
                text.push_str(" @mag@; ");
            }
        }
        return send_box(cx, Some(player), &text, true);
    }
    quest(format!("@lre@Players online @gre@({online})"))?;
    let player_limit = 20;
    if !retro_client_lists_all && listed.len() > player_limit {
        quest("@red@Warning: @whi@Player list has been truncated due to too many players online.".to_string())?;
        quest("Visit the onlinelist of your server on the web to see the full list,".to_string())?;
        quest("or use the command @mag@::onlinelist all".to_string())?;
    }
    let players_to_list = listed.len().min(if retro_client_lists_all { 2000 } else { player_limit });
    let (mut messages_sent, mut color_length) = (0, 0);
    let mut text = String::new();
    for (i, listed_player) in listed.iter().enumerate().take(players_to_list) {
        text.push_str("@whi@");
        color_length += 5;
        text.push_str(&players::player_get_username(cx, *listed_player)?);
        if i + 1 != listed.len() {
            text.push_str(" @mag@; ");
            color_length += 5;
        }
        if crate::lang::text::length(&text) - color_length > 70 {
            quest(std::mem::take(&mut text))?;
            color_length = 0;
            messages_sent += 1;
        }
    }
    if !text.is_empty() {
        quest(text)?;
        messages_sent += 1;
    }
    if messages_sent > 4 {
        quest(format!("@lre@Listed all @gre@({online})@lre@ players online."))?;
    }
    Ok(())
}
