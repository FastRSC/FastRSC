//! `EnchantedCrowns` (content/EnchantedCrowns.java): a worn crown's chance and its charges, on custom-sprite worlds.
//! Each roll is the engine's on the wearer's stream of that crown, `crown-<name>` (`combat::wearer_roll`).

use crate::api::constants::item_id::ItemId;
use crate::api::content::enchanted_crowns::{
    ARTISAN_CROWN_USES, DEW_CROWN_USES, HERBALIST_CROWN_USES, ITEMS_CROWN_USES, MIMICRY_CROWN_USES, OCCULT_CROWN_USES,
};
use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::eng::{handles, world};
use crate::fault::Result;
use crate::handle::Obj;
use fastrsc_server::combat;

/// The gate both members open with (EnchantedCrowns.java:19-25, :44-50): a custom-sprite world, the crown worn.
fn worn(cx: &Cx, player: Player, crown: ItemId) -> Result<bool> {
    if !player.get_config(cx)?.want_custom_sprites(cx)? {
        return Ok(false);
    }
    player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, crown.id())
}

/// `rand1to100` (EnchantedCrowns.java:194-196), on `crown-<name>` of the wearer.
fn rand1to100(cx: &Cx, player: Player, purpose: &'static str) -> Result<i32> {
    let p = handles::player_id(player)?;
    Ok(world(cx, |w| combat::wearer_roll(w, p, purpose)))
}

/// A rechargeable crown's charge left (EnchantedCrowns.java:176-192).
fn charged(cx: &Cx, player: Player, key: &str, uses: i32) -> Result<bool> {
    let cache = player.get_cache(cx)?;
    Ok(cache.has_key(cx, Some(key))? && uses.wrapping_sub(cache.get_int(cx, key)?) > 0)
}

/// `shouldActivate` (EnchantedCrowns.java:19-42, the chances at :144-192).
pub fn should_activate(cx: &Cx, player: Player, crown: ItemId) -> Result<bool> {
    if !worn(cx, player, crown)? {
        return Ok(false);
    }
    Ok(match crown {
        ItemId::CROWN_OF_DEW => rand1to100(cx, player, "crown-dew")? <= 60,
        ItemId::CROWN_OF_MIMICRY => rand1to100(cx, player, "crown-mimicry")? <= 30,
        ItemId::CROWN_OF_THE_ARTISAN => rand1to100(cx, player, "crown-artisan")? <= 15,
        ItemId::CROWN_OF_THE_ITEMS => rand1to100(cx, player, "crown-items")? <= 8,
        ItemId::CROWN_OF_THE_HERBALIST => {
            rand1to100(cx, player, "crown-herbalist")? <= 4
                && charged(cx, player, "herbalistcrown", HERBALIST_CROWN_USES)?
        }
        ItemId::CROWN_OF_THE_OCCULT => {
            rand1to100(cx, player, "crown-occult")? <= 4 && charged(cx, player, "occultcrown", OCCULT_CROWN_USES)?
        }
        _ => false,
    })
}

/// `useCharge` (EnchantedCrowns.java:44-142): a charge used; a shattering crown's first starts it and its last
/// shatters it, a rechargeable one's last only says so.
pub fn use_charge(cx: &Cx, player: Player, crown: ItemId) -> Result<()> {
    if !worn(cx, player, crown)? {
        return Ok(());
    }
    match crown {
        ItemId::CROWN_OF_DEW => shattering(cx, player, "dewcrown", DEW_CROWN_USES, crown, "dew"),
        ItemId::CROWN_OF_MIMICRY => shattering(cx, player, "mimicrycrown", MIMICRY_CROWN_USES, crown, "mimicry"),
        ItemId::CROWN_OF_THE_ARTISAN => {
            shattering(cx, player, "artisancrown", ARTISAN_CROWN_USES, crown, "the artisan")
        }
        ItemId::CROWN_OF_THE_ITEMS => shattering(cx, player, "itemscrown", ITEMS_CROWN_USES, crown, "the items"),
        ItemId::CROWN_OF_THE_HERBALIST => recharged(cx, player, "herbalistcrown", HERBALIST_CROWN_USES),
        ItemId::CROWN_OF_THE_OCCULT => recharged(cx, player, "occultcrown", OCCULT_CROWN_USES),
        _ => Ok(()),
    }
}

fn shattering(cx: &Cx, player: Player, cache_key: &str, uses: i32, crown: ItemId, name: &str) -> Result<()> {
    let cache = player.get_cache(cx)?;
    if cache.has_key(cx, Some(cache_key))? {
        let crown_uses = cache.get_int(cx, cache_key)?;
        if crown_uses.wrapping_add(1) == uses {
            cache.remove(cx, Some(cache_key))?;
            player.get_carried_items(cx)?.shatter(cx, Item::new(cx, crown.id())?)?;
        } else {
            cache.set(cx, cache_key, crown_uses.wrapping_add(1))?;
        }
    } else {
        cache.put(cx, cache_key, Obj::Int(1))?;
        player.message(cx, Some(&format!("@or1@You start a new crown of {name}")))?;
    }
    Ok(())
}

fn recharged(cx: &Cx, player: Player, cache_key: &str, uses: i32) -> Result<()> {
    let cache = player.get_cache(cx)?;
    if cache.has_key(cx, Some(cache_key))? {
        let crown_uses = cache.get_int(cx, cache_key)?;
        if crown_uses.wrapping_add(1) == uses {
            cache.remove(cx, Some(cache_key))?;
            player.message(cx, Some("Your crown has used its last charge"))?;
            player.message(cx, Some("You need to recharge it to continue having its effects"))?;
        } else {
            cache.set(cx, cache_key, crown_uses.wrapping_add(1))?;
        }
    }
    Ok(())
}
