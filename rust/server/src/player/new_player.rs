//! What a new player sends before it plays (`fastrsc.server.player.NewPlayer`): the appearance it picked
//! (`PlayerAppearanceUpdater`, handlers/PlayerAppearanceUpdater.java) and the tutorial skip (`TutorialHandler`,
//! `Player.skipTutorial`, Player.java:4105-4139).

use super::packets::Cx;
use super::{friends, items, walking};
use crate::content::ItemSource;
use crate::event::WorldEvent;
use crate::fault::Fault;
use crate::login::world_entry;
use crate::model::player::player::Impersonation;
use crate::model::player::player_cache::CacheValue;
use crate::model::{GameWorld, PlayerId};
use crate::not_built;
use crate::protocol::inbound;

/// `PlayerAppearance`'s head and body sprites a player may pick (PlayerAppearance.java:22-23).
const HEAD_SPRITES: [i32; 5] = [1, 4, 6, 7, 8];
const BODY_SPRITES: [i32; 2] = [2, 5];
/// `playerSkinColors`' length (PlayerAppearance.java:25-55).
const SKIN_COLOURS: i32 = 43;

fn on_tutorial(world: &GameWorld, p: PlayerId) -> bool {
    world.player(p).in_bounds(190, 720, 240, 770) && world.show_tutorial_skip_option
}

/// `PlayerAppearanceUpdater.process` (PlayerAppearanceUpdater.java:16-128): taken only while the screen is open; a
/// bearded lady opens it again; the worn sprites that showed the old head, body and legs show the new ones; on a
/// first login the iron man mode and one-experience choice where the world lets the player make them.
pub fn appearance(
    world: &mut GameWorld,
    p: PlayerId,
    b: &inbound::PlayerAppearance,
    _cx: &mut Cx<'_>,
) -> Result<(), Fault> {
    if !world.player(p).changing_appearance {
        return Ok(());
    }
    if !world.config.client.allow_bearded_ladies && b.head_type == 6 && b.body_type == 4 {
        return world_entry::send_appearance_screen(world, p);
    }
    let player = world.player_mut(p);
    let tutorial_appearance = !matches!(player.cache.remove("tutorial_appearance"), None | Some(CacheValue::Null));
    player.changing_appearance = false;
    if b.must_equal2 != 2 {
        return Ok(());
    }
    let head_sprite = b.head_type.wrapping_add(1);
    let body_sprite = b.body_type.wrapping_add(1);
    if !valid(world, p, b, head_sprite, body_sprite)? {
        return Ok(());
    }
    let male = b.head_restrictions == 1;
    world.player_mut(p).male = male;
    if male {
        take_off_female_only_top(world, p)?;
    }
    let player = world.player_mut(p);
    let old_appearance = sprites(player.head_sprite, player.body_sprite);
    // A new appearance object, impersonating nothing (PlayerAppearanceUpdater.java:62-63, :95).
    player.impersonation = Impersonation::default();
    player.hair_colour = b.hair_colour;
    player.top_colour = b.top_colour;
    player.trouser_colour = b.trouser_colour;
    player.skin_colour = b.skin_colour;
    player.head_sprite = head_sprite;
    player.body_sprite = body_sprite;
    let new_appearance = sprites(head_sprite, body_sprite);
    for i in 0..12 {
        if player.worn_items[i] == old_appearance[i] {
            // Player.updateWornItems(index, id) (Player.java:3012-3028), with no morph worn.
            player.worn_items[i] = new_appearance[i];
            player.appearance_changed = true;
        }
    }
    if player.last_login == 0 || tutorial_appearance {
        if world.config.retro.uses_classes || world.config.retro.uses_pk_mode {
            return Err(Fault::not_built("a first appearance's class or PK mode is not modelled"));
        }
        if world.config.game.character_creation_mode == 1 {
            let player = world.player_mut(p);
            player.iron_man = b.ironman_mode;
            // Player.setOneXp (Player.java:488-494).
            let has = player.cache.contains_key("onexp_mode");
            if has && b.is_one_xp != 1 {
                player.cache.remove("onexp_mode");
            } else if !has && b.is_one_xp == 1 {
                player.cache.put("onexp_mode", CacheValue::Bool(true));
            }
        }
    }
    Ok(())
}

/// `PlayerAppearance.getSprites` (PlayerAppearance.java:112-114).
fn sprites(head: i32, body: i32) -> [i32; 12] {
    [head, body, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0]
}

/// `PlayerAppearance.isValid` (PlayerAppearance.java:141-162), for a logged-in player.
fn valid(world: &GameWorld, p: PlayerId, b: &inbound::PlayerAppearance, head: i32, body: i32) -> Result<bool, Fault> {
    let (hair, top, trouser, skin) = (b.hair_colour, b.top_colour, b.trouser_colour, b.skin_colour);
    if !HEAD_SPRITES.contains(&head) || !BODY_SPRITES.contains(&body) {
        return Ok(false);
    }
    if hair < 0 || top < 0 || trouser < 0 || skin < 0 {
        return Ok(false);
    }
    if skin > 4 {
        if skin >= SKIN_COLOURS {
            return Ok(false);
        }
        let unlocked = &world.player(p).unlocked_skin_colours;
        return unlocked.get(skin as usize).copied().ok_or_else(|| {
            Fault::index_out_of_bounds(format!("Index {skin} out of bounds for length {}", unlocked.len()))
        });
    }
    Ok(hair <= 9 && top <= 14 && trouser <= 14)
}

/// A man's female-only top comes off (PlayerAppearanceUpdater.java:71-90): the equipment tab's body slot to the
/// inventory, or to the bank when that refuses, then the stats and the slot sent whether or not it moved; without
/// the tab the first such wielded body in the inventory, and its slot sent.
fn take_off_female_only_top(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let female_only = |world: &GameWorld, id: i32| {
        items::def(world, id)
            .map(|d| (d.is_wearable, d.worn_item_index, d.is_female_only))
            .ok_or_else(Fault::null_pointer)
    };
    if world.config.custom.want_equipment_tab {
        let Some(top) = world.player(p).equipment[1].clone() else { return Ok(()) };
        if female_only(world, top.id())?.2 {
            if !items::unequip(world, p, &top, ItemSource::Equipment, true, false)? {
                // The bank is the last place for it; the slot is sent either way (PlayerAppearanceUpdater.java:75).
                let _ = items::unequip(world, p, &top, ItemSource::Bank, true, false)?;
            }
            let stats = world_entry::equipment_stats(world, world.player(p))?;
            crate::action::actions::send(world, p, stats)?;
            items::send_equipment_slot(world, p, 1)?;
        }
        return Ok(());
    }
    for slot in 0..world.player(p).inventory.len() {
        let i = world.player(p).inventory.get(slot)?.clone();
        let (wearable, index, female) = female_only(world, i.id())?;
        if wearable && index == 1 && i.wielded() && female {
            let _ = items::unequip(world, p, &i, ItemSource::Inventory, true, false)?;
            items::send_inventory_update_item(world, p, slot)?;
            break;
        }
    }
    Ok(())
}

/// `Player.skipTutorial` (Player.java:4105-4139): off tutorial island to where players respawn, the line, the
/// tutorial flag cleared, and fifteen seconds on the "TellAboutGlobalChat" event.
pub fn skip_tutorial(world: &mut GameWorld, p: PlayerId, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    if !on_tutorial(world, p) {
        return Ok(());
    }
    if world.player(p).mob.in_combat() {
        return items::message(world, p, "You cannot do that whilst fighting!");
    }
    if world.player(p).mob.busy {
        return Ok(());
    }
    world.player_mut(p).cache.remove("tutorial");
    let (x, y) = (world.config.custom.respawn_location_x, world.config.custom.respawn_location_y);
    teleport(world, p, x, y)?;
    if world.config.custom.skip_tutorial_gives_items {
        return Err(not_built::unreachable(
            "skip_tutorial_gives_items is refused at a live boot (UnsupportedSettings)",
        ));
    }
    items::message(world, p, "Skipped tutorial, welcome to Lumbridge")?;
    let on = on_tutorial(world, p);
    world_entry::send_on_tutorial(world, p, on)?;
    // A DelayedEvent of no one's: 15 s as ticks rounded up (DelayedEvent.java:15-17). It keeps the player object
    // that skipped until it has run.
    let ticks = i64::from((15000.0 / f64::from(world.game_tick)).ceil() as i32);
    world.hold_player(p);
    world.add_event(WorldEvent::of("TellAboutGlobalChat", ticks, move |w| {
        let told = tell_about_global_chat(w, p);
        w.release_player(p);
        told
    }));
    Ok(())
}

/// `Social.messagePlayerOffTutorialIfTheyAreEligibleForGlobalChat` (Social.java:206-227), on the player object
/// that skipped: one who has since logged out gets nothing that reaches a client.
fn tell_about_global_chat(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let custom = &world.config.custom;
    let (reading, sending) =
        (world.config.game.global_message_reading_total_level_req, world.config.game.global_message_total_level_req);
    if !custom.want_global_chat && !custom.want_global_friend {
        return Ok(());
    }
    let player = world.player(p);
    if player.total_level() < reading {
        return Ok(());
    }
    if !player.logged_in || player.mob.removed {
        return Ok(());
    }
    if !custom.want_global_friend {
        if player.total_level() >= sending {
            return items::message(
                world,
                p,
                "@whi@Use the @gre@::g@whi@ command to send a message to everyone on the server.",
            );
        }
        items::message(world, p, &format!("@whi@Once you reach a skill total of {reading},"))?;
        return items::message(
            world,
            p,
            "you will be able to use the @gre@::g@whi@ command to send a message to everyone on the server.",
        );
    }
    friends::add_global_friend(world, p, true)
}

/// `Player.teleport(x, y, false)` (Player.java:2932-2950), out of combat.
fn teleport(world: &mut GameWorld, p: PlayerId, x: i32, y: i32) -> Result<(), Fault> {
    walking::morph_walk(world, p, x, y)?;
    let now = world.game_time();
    let player = world.player_mut(p);
    player.appearance_changed = true;
    player.mob.teleporting = true;
    player.mob.x = x;
    player.mob.y = y;
    player.last_moved = now;
    world.regions.moved_player(&mut world.players, p);
    walking::reset(world, p)?;
    world_entry::send_world_info(world, p)
}
