//! The enchanted crowns' and rings' items (`fastrsc.server.player.Crowns`): what shatters, and the crown of mimicry's
//! charges. The crowns' rolls are their users'.

use super::items;
use super::player_events::cache_int;
use crate::fault::Fault;
use crate::model::player::CacheValue;
use crate::model::{GameWorld, PlayerId};

/// `ItemId.CROWN_OF_MIMICRY`, `MIMICRY_CROWN_USES`.
const CROWN_OF_MIMICRY: i32 = 1510;
const MIMICRY_CROWN_USES: i32 = 20;

/// `useCharge(player, CROWN_OF_MIMICRY)` (EnchantedCrowns.java:36-84): a new crown counts from one, a worn one
/// counts up, and its twentieth use shatters it.
pub fn use_mimicry_charge(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    use_charge(world, p, CROWN_OF_MIMICRY, "mimicrycrown", MIMICRY_CROWN_USES, "mimicry")
}

fn use_charge(
    world: &mut GameWorld,
    p: PlayerId,
    crown: i32,
    key: &str,
    crown_uses: i32,
    of: &str,
) -> Result<(), Fault> {
    if !world.config.custom.want_custom_sprites || !items::has_equipped(world, p, crown) {
        return Ok(());
    }
    if world.player(p).cache.contains_key(key) {
        let uses = cache_int(world.player(p), key)?;
        if uses.wrapping_add(1) == crown_uses {
            world.player_mut(p).cache.remove(key);
            shatter(world, p, crown)?;
        } else {
            world.player_mut(p).cache.put(key, CacheValue::Int(uses.wrapping_add(1)));
        }
        return Ok(());
    }
    world.player_mut(p).cache.put(key, CacheValue::Int(1));
    items::message(world, p, &format!("@or1@You start a new crown of {of}"))
}

/// `CarriedItems.shatter` (CarriedItems.java:67-86): the worn one on a tab world, else the last of the id in the
/// inventory, then the line; nothing at all when neither holds it.
pub fn shatter(world: &mut GameWorld, p: PlayerId, id: i32) -> Result<(), Fault> {
    let player = world.player(p);
    let slot = items::equipment_slot_of(player, id);
    let worn = if slot == -1 { None } else { player.equipment[slot as usize].clone() };
    let shattered = match worn {
        Some(worn) if world.config.custom.want_equipment_tab => {
            let _ = items::equipment_remove(world, p, &worn, 1, true)?;
            worn
        }
        _ => {
            let Some(shattered) = player.inventory.iter().rev().find(|i| i.id() == id).cloned() else {
                return Ok(());
            };
            let stackable = items::def(world, id).ok_or_else(Fault::null_pointer)?.is_stackable;
            if stackable || shattered.noted() {
                return Err(Fault::illegal_state(format!(
                    "a crown to shatter is worn, so neither stackable nor noted; item {id} is"
                )));
            }
            items::inventory_remove_whole(world, p, &shattered, true)?;
            shattered
        }
    };
    let name = items::def(world, shattered.id()).and_then(|d| d.name.clone()).ok_or_else(Fault::null_pointer)?;
    items::message(world, p, &format!("Your {name} shatters"))
}
