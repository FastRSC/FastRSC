// Translated from fastrsc/content/plugins/authentic/minigames/fishingtrawler/TrawlerCatch.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct TrawlerCatch {
    me: Weak<TrawlerCatch>,
}
impl TrawlerCatch {
    pub const TRAWLER_CATCH: i32 = 1106;
    pub const JUNK_ITEMS: &'static [i32] = &[
        ItemId::OLD_BOOT.id(),
        ItemId::DAMAGED_ARMOUR_1.id(),
        ItemId::DAMAGED_ARMOUR_2.id(),
        ItemId::RUSTY_SWORD.id(),
        ItemId::BROKEN_ARROW.id(),
        ItemId::BUTTONS.id(),
        ItemId::BROKEN_STAFF.id(),
        ItemId::VASE.id(),
        ItemId::CERAMIC_REMAINS.id(),
        ItemId::BROKEN_GLASS_DIGSITE_LVL_2.id(),
        ItemId::EDIBLE_SEAWEED.id(),
        ItemId::OYSTER.id(),
    ];
    pub fn new(cx: &Cx) -> Result<Rc<TrawlerCatch>> {
        Ok(Rc::new_cyclic(|me| TrawlerCatch { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<TrawlerCatch> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn catch_fish(&self, cx: &Cx, level_req: i32, level: i32) -> Result<bool> {
        return Ok(formulae::calc_gathering_successful_legacy(cx, level_req, level, 18)?);
    }
}
impl OpLocTrigger for TrawlerCatch {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == TrawlerCatch::TRAWLER_CATCH);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == TrawlerCatch::TRAWLER_CATCH {
                mes(cx, &["you search the smelly net"])?;
                delay(cx, 3).await?;
                thinkbubble(cx, Some(Item::new(cx, ItemId::NET.id())?))?;
                if player.get_cache(cx)?.has_key(cx, Some("fishing_trawler_reward"))? {
                    player.message(cx, Some("you find..."))?;
                    let mut fish_caught: i32 = player.get_cache(cx)?.get_int(cx, "fishing_trawler_reward")?;
                    if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::FISHING_CAPE.id())? {
                        fish_caught = ((fish_caught as f64) * 1.5) as i32;
                    }
                    let mut is_fish_roll: bool = false;
                    {
                        let mut fish_given: i32 = 0;
                        while fish_given < fish_caught {
                            is_fish_roll = data_conversions::random(cx, 0, 1)? == 1;
                            // roll for a fish
                            if is_fish_roll {
                                if self.catch_fish(
                                    cx,
                                    81,
                                    player.get_skills(cx)?.get_level(cx, skill::fishing(cx)?.id(cx)?)?,
                                )? {
                                    mes(cx, &["..a manta ray!"])?;
                                    delay(cx, 2).await?;
                                    give(cx, Some(player), ItemId::RAW_MANTA_RAY.id(), 1)?;
                                    player.inc_exp(cx, skill::fishing(cx)?.id(cx)?, 460, false)?;
                                } else if self.catch_fish(
                                    cx,
                                    79,
                                    player.get_skills(cx)?.get_level(cx, skill::fishing(cx)?.id(cx)?)?,
                                )? {
                                    mes(cx, &["..a sea turtle!"])?;
                                    delay(cx, 2).await?;
                                    give(cx, Some(player), ItemId::RAW_SEA_TURTLE.id(), 1)?;
                                    player.inc_exp(cx, skill::fishing(cx)?.id(cx)?, 380, false)?;
                                } else if self.catch_fish(
                                    cx,
                                    76,
                                    player.get_skills(cx)?.get_level(cx, skill::fishing(cx)?.id(cx)?)?,
                                )? {
                                    mes(cx, &["..a shark!"])?;
                                    delay(cx, 2).await?;
                                    give(cx, Some(player), ItemId::RAW_SHARK.id(), 1)?;
                                    player.inc_exp(cx, skill::fishing(cx)?.id(cx)?, 440, false)?;
                                } else if self.catch_fish(
                                    cx,
                                    50,
                                    player.get_skills(cx)?.get_level(cx, skill::fishing(cx)?.id(cx)?)?,
                                )? {
                                    mes(cx, &["..a sword fish"])?;
                                    delay(cx, 2).await?;
                                    give(cx, Some(player), ItemId::RAW_SWORDFISH.id(), 1)?;
                                    player.inc_exp(cx, skill::fishing(cx)?.id(cx)?, 400, false)?;
                                } else if self.catch_fish(
                                    cx,
                                    40,
                                    player.get_skills(cx)?.get_level(cx, skill::fishing(cx)?.id(cx)?)?,
                                )? {
                                    mes(cx, &["..a lobster"])?;
                                    delay(cx, 2).await?;
                                    give(cx, Some(player), ItemId::RAW_LOBSTER.id(), 1)?;
                                    player.inc_exp(cx, skill::fishing(cx)?.id(cx)?, 360, false)?;
                                } else if self.catch_fish(
                                    cx,
                                    30,
                                    player.get_skills(cx)?.get_level(cx, skill::fishing(cx)?.id(cx)?)?,
                                )? {
                                    mes(cx, &["..some tuna"])?;
                                    delay(cx, 2).await?;
                                    give(cx, Some(player), ItemId::RAW_TUNA.id(), 1)?;
                                    player.inc_exp(cx, skill::fishing(cx)?.id(cx)?, 320, false)?;
                                } else if self.catch_fish(
                                    cx,
                                    15,
                                    player.get_skills(cx)?.get_level(cx, skill::fishing(cx)?.id(cx)?)?,
                                )? {
                                    mes(cx, &["..some anchovies"])?;
                                    delay(cx, 2).await?;
                                    give(cx, Some(player), ItemId::RAW_ANCHOVIES.id(), 1)?;
                                    player.inc_exp(cx, skill::fishing(cx)?.id(cx)?, 160, false)?;
                                } else if self.catch_fish(
                                    cx,
                                    5,
                                    player.get_skills(cx)?.get_level(cx, skill::fishing(cx)?.id(cx)?)?,
                                )? {
                                    mes(cx, &["..a sardine"])?;
                                    delay(cx, 2).await?;
                                    give(cx, Some(player), ItemId::RAW_SARDINE.id(), 1)?;
                                    player.inc_exp(cx, skill::fishing(cx)?.id(cx)?, 80, false)?;
                                } else {
                                    mes(cx, &["..some shrimp"])?;
                                    delay(cx, 2).await?;
                                    give(cx, Some(player), ItemId::RAW_SHRIMP.id(), 1)?;
                                    player.inc_exp(cx, skill::fishing(cx)?.id(cx)?, 40, false)?;
                                }
                            } else {
                                let random_junk_item: i32 = Arr::of(TrawlerCatch::JUNK_ITEMS).get(
                                    data_conversions::random(cx, 0, Arr::of(TrawlerCatch::JUNK_ITEMS).len() - 1)?,
                                )?;
                                if random_junk_item == ItemId::EDIBLE_SEAWEED.id() {
                                    // Edible seaweed
                                    mes(cx, &["..some seaweed"])?;
                                    delay(cx, 2).await?;
                                    give(cx, Some(player), ItemId::EDIBLE_SEAWEED.id(), 1)?;
                                    player.inc_exp(cx, skill::fishing(cx)?.id(cx)?, 20, false)?;
                                } else if random_junk_item == ItemId::OYSTER.id() {
                                    // Oyster
                                    mes(cx, &["..an oyster!"])?;
                                    delay(cx, 2).await?;
                                    give(cx, Some(player), ItemId::OYSTER.id(), 1)?;
                                    player.inc_exp(cx, skill::fishing(cx)?.id(cx)?, 40, false)?;
                                } else {
                                    // Broken glass, buttons, damaged armour, ceramic remains
                                    if ((((random_junk_item == ItemId::BROKEN_GLASS_DIGSITE_LVL_2.id())
                                        || (random_junk_item == ItemId::BUTTONS.id()))
                                        || (random_junk_item == ItemId::DAMAGED_ARMOUR_1.id()))
                                        || (random_junk_item == ItemId::DAMAGED_ARMOUR_2.id()))
                                        || (random_junk_item == ItemId::CERAMIC_REMAINS.id())
                                    {
                                        mes(
                                            cx,
                                            &[format!(
                                                "..some {}",
                                                nn(&player
                                                    .get_world(cx)?
                                                    .get_server(cx)?
                                                    .get_entity_handler(cx)?
                                                    .get_item_def(cx, random_junk_item)?)?
                                                .get_name(cx)?
                                            )
                                            .as_str()],
                                        )?;
                                        delay(cx, 2).await?;
                                    } else {
                                        // Old boot
                                        if random_junk_item == ItemId::OLD_BOOT.id() {
                                            mes(
                                                cx,
                                                &[format!(
                                                    "..an {}",
                                                    nn(&player
                                                        .get_world(cx)?
                                                        .get_server(cx)?
                                                        .get_entity_handler(cx)?
                                                        .get_item_def(cx, random_junk_item)?)?
                                                    .get_name(cx)?
                                                )
                                                .as_str()],
                                            )?;
                                            delay(cx, 2).await?;
                                        } else {
                                            // broken arrow, broken staff, Rusty sword, vase
                                            mes(
                                                cx,
                                                &[format!(
                                                    "..a {}",
                                                    nn(&player
                                                        .get_world(cx)?
                                                        .get_server(cx)?
                                                        .get_entity_handler(cx)?
                                                        .get_item_def(cx, random_junk_item)?)?
                                                    .get_name(cx)?
                                                )
                                                .as_str()],
                                            )?;
                                            delay(cx, 2).await?;
                                        }
                                    }
                                    give(cx, Some(player), random_junk_item, 1)?;
                                    player.inc_exp(cx, skill::fishing(cx)?.id(cx)?, 5, false)?;
                                }
                            }
                            player.get_cache(cx)?.set(cx, "fishing_trawler_reward", fish_caught - (fish_given + 1))?;
                            fish_given += 1;
                        }
                    }
                    player.get_cache(cx)?.remove(cx, Some("fishing_trawler_reward"))?;
                    player.message(cx, Some("that's the lot"))?;
                } else {
                    player.message(cx, Some("the smelly net is empty"))?;
                }
            }
            Ok(())
        })
    }
}
// Broken glass
