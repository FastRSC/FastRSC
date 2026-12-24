//! `SkillCapes` (content/SkillCapes.java): a worn cape's chance, on custom-sprite worlds without OpenPK points, each
//! roll the engine's on the wearer's stream of that cape (`combat::wearer_roll`); the firemaking cape draws nothing.

use crate::api::constants::item_id::ItemId;
use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::eng::{handles, world};
use crate::fault::Result;
use fastrsc_server::combat;

/// The gate every member opens with (SkillCapes.java:9-16): a custom-sprite world without OpenPK points, the cape
/// worn.
fn worn(cx: &Cx, player: Player, cape: ItemId) -> Result<bool> {
    let p = handles::player_id(player)?;
    Ok(world(cx, |w| combat::cape_worn(w, p, cape.id())))
}

/// `rand1to100` (SkillCapes.java:249-251), on `cape-<skill>` of the wearer.
fn rand1to100(cx: &Cx, player: Player, purpose: &'static str) -> Result<i32> {
    let p = handles::player_id(player)?;
    Ok(world(cx, |w| combat::wearer_roll(w, p, purpose)))
}

/// `shouldActivate(player, cape, parameter)` (SkillCapes.java:9-25): the capes whose chance depends on the roll's
/// outcome; the attack and thieving capes reroll a miss only, the strength cape rolls on a miss too.
pub fn should_activate_player_item_id_bool(cx: &Cx, player: Player, cape: ItemId, parameter: bool) -> Result<bool> {
    if !worn(cx, player, cape)? {
        return Ok(false);
    }
    Ok(match cape {
        ItemId::ATTACK_CAPE => !parameter && rand1to100(cx, player, "cape-attack")? <= 35,
        ItemId::THIEVING_CAPE => !parameter && rand1to100(cx, player, "cape-thieving")? <= 15,
        ItemId::STRENGTH_CAPE => rand1to100(cx, player, "cape-strength")? <= 35 && parameter,
        _ => false,
    })
}

/// `shouldActivate(player, cape)` (SkillCapes.java:27-60): the prayer cape always, still one roll; the firemaking
/// cape always, with none.
pub fn should_activate(cx: &Cx, player: Player, cape: ItemId) -> Result<bool> {
    if !worn(cx, player, cape)? {
        return Ok(false);
    }
    let (purpose, chance) = match cape {
        ItemId::MINING_CAPE => ("cape-mining", 8),
        ItemId::FLETCHING_CAPE => ("cape-fletching", 20),
        ItemId::MAGIC_CAPE => ("cape-magic", 10),
        ItemId::SMITHING_CAPE => ("cape-smithing", 25),
        ItemId::DEFENSE_CAPE => ("cape-defense", 35),
        ItemId::HERBLAW_CAPE => ("cape-herblaw", 10),
        ItemId::PRAYER_CAPE => ("cape-prayer", 100),
        ItemId::WOODCUTTING_CAPE => ("cape-woodcutting", 35),
        ItemId::RANGED_CAPE => ("cape-ranged", 10),
        ItemId::HARVESTING_CAPE => ("cape-harvesting", 20),
        ItemId::FIREMAKING_CAPE => return Ok(true),
        _ => return Ok(false),
    };
    Ok(rand1to100(cx, player, purpose)? <= chance)
}

/// `shouldActivateInt` (SkillCapes.java:62-75, :185-196): the hits cape's quarter, -1 for any other cape or none
/// worn.
pub fn should_activate_int(cx: &Cx, player: Player, cape: ItemId) -> Result<i32> {
    if !worn(cx, player, cape)? || cape != ItemId::HITS_CAPE {
        return Ok(-1);
    }
    let rand = rand1to100(cx, player, "cape-hits")?;
    Ok(if rand >= 75 {
        3
    } else if rand >= 50 {
        2
    } else if rand >= 25 {
        1
    } else {
        0
    })
}
