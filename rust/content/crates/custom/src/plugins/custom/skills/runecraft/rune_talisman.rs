// Translated from fastrsc/content/plugins/custom/skills/runecraft/RuneTalisman.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct RuneTalisman {
    me: Weak<RuneTalisman>,
}
impl RuneTalisman {
    pub fn new(cx: &Cx) -> Result<Rc<RuneTalisman>> {
        Ok(Rc::new_cyclic(|me| RuneTalisman { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<RuneTalisman> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpInvTrigger for RuneTalisman {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                ItemId::AIR_TALISMAN
                | ItemId::CURSED_AIR_TALISMAN
                | ItemId::ENFEEBLED_AIR_TALISMAN
                | ItemId::MIND_TALISMAN
                | ItemId::CURSED_MIND_TALISMAN
                | ItemId::ENFEEBLED_MIND_TALISMAN
                | ItemId::WATER_TALISMAN
                | ItemId::CURSED_WATER_TALISMAN
                | ItemId::ENFEEBLED_WATER_TALISMAN
                | ItemId::EARTH_TALISMAN
                | ItemId::CURSED_EARTH_TALISMAN
                | ItemId::ENFEEBLED_EARTH_TALISMAN
                | ItemId::FIRE_TALISMAN
                | ItemId::CURSED_FIRE_TALISMAN
                | ItemId::ENFEEBLED_FIRE_TALISMAN
                | ItemId::BODY_TALISMAN
                | ItemId::CURSED_BODY_TALISMAN
                | ItemId::ENFEEBLED_BODY_TALISMAN
                | ItemId::COSMIC_TALISMAN
                | ItemId::CURSED_COSMIC_TALISMAN
                | ItemId::ENFEEBLED_COSMIC_TALISMAN
                | ItemId::CHAOS_TALISMAN
                | ItemId::CURSED_CHAOS_TALISMAN
                | ItemId::ENFEEBLED_CHAOS_TALISMAN
                | ItemId::NATURE_TALISMAN
                | ItemId::CURSED_NATURE_TALISMAN
                | ItemId::ENFEEBLED_NATURE_TALISMAN
                | ItemId::LAW_TALISMAN
                | ItemId::CURSED_LAW_TALISMAN
                | ItemId::ENFEEBLED_LAW_TALISMAN
                | ItemId::DEATH_TALISMAN
                | ItemId::CURSED_DEATH_TALISMAN
                | ItemId::ENFEEBLED_DEATH_TALISMAN
                | ItemId::BLOOD_TALISMAN
                | ItemId::CURSED_BLOOD_TALISMAN
                | ItemId::ENFEEBLED_BLOOD_TALISMAN => {
                    if fastrsc_java::string::equals_ignore_case(&command, "locate") {
                        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)?
                            != (-1)
                        {
                            player
                                .message(cx, Some("You can't understand what the talisman is trying to tell you."))?;
                            return Ok(());
                        }
                        let mut north_o_rsouth: String = "".to_string();
                        let mut east_o_rwest: String = "".to_string();
                        let mut player_x: i32 = 0;
                        let mut player_y: i32 = 0;
                        let mut altar_x: i32 = 0;
                        let mut altar_y: i32 = 0;
                        player_x = player.get_x(cx)?;
                        player_y = player.get_y(cx)?;
                        match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                            ItemId::AIR_TALISMAN | ItemId::CURSED_AIR_TALISMAN | ItemId::ENFEEBLED_AIR_TALISMAN => {
                                altar_x = 306;
                                altar_y = 593;
                            }
                            ItemId::MIND_TALISMAN | ItemId::CURSED_MIND_TALISMAN | ItemId::ENFEEBLED_MIND_TALISMAN => {
                                altar_x = 297;
                                altar_y = 438;
                            }
                            ItemId::WATER_TALISMAN
                            | ItemId::CURSED_WATER_TALISMAN
                            | ItemId::ENFEEBLED_WATER_TALISMAN => {
                                altar_x = 447;
                                altar_y = 684;
                            }
                            ItemId::EARTH_TALISMAN
                            | ItemId::CURSED_EARTH_TALISMAN
                            | ItemId::ENFEEBLED_EARTH_TALISMAN => {
                                altar_x = 62;
                                altar_y = 464;
                            }
                            ItemId::FIRE_TALISMAN | ItemId::CURSED_FIRE_TALISMAN | ItemId::ENFEEBLED_FIRE_TALISMAN => {
                                altar_x = 50;
                                altar_y = 633;
                            }
                            ItemId::BODY_TALISMAN | ItemId::CURSED_BODY_TALISMAN | ItemId::ENFEEBLED_BODY_TALISMAN => {
                                altar_x = 259;
                                altar_y = 503;
                            }
                            ItemId::COSMIC_TALISMAN
                            | ItemId::CURSED_COSMIC_TALISMAN
                            | ItemId::ENFEEBLED_COSMIC_TALISMAN => {
                                altar_x = 106;
                                altar_y = 3565;
                            }
                            ItemId::CHAOS_TALISMAN
                            | ItemId::CURSED_CHAOS_TALISMAN
                            | ItemId::ENFEEBLED_CHAOS_TALISMAN => {
                                altar_x = 232;
                                altar_y = 375;
                            }
                            ItemId::NATURE_TALISMAN
                            | ItemId::CURSED_NATURE_TALISMAN
                            | ItemId::ENFEEBLED_NATURE_TALISMAN => {
                                altar_x = 392;
                                altar_y = 804;
                            }
                            ItemId::LAW_TALISMAN | ItemId::CURSED_LAW_TALISMAN | ItemId::ENFEEBLED_LAW_TALISMAN => {
                                altar_x = 409;
                                altar_y = 534;
                            }
                            ItemId::DEATH_TALISMAN
                            | ItemId::CURSED_DEATH_TALISMAN
                            | ItemId::ENFEEBLED_DEATH_TALISMAN => {
                                altar_x = 0;
                                altar_y = 0;
                            }
                            ItemId::BLOOD_TALISMAN
                            | ItemId::CURSED_BLOOD_TALISMAN
                            | ItemId::ENFEEBLED_BLOOD_TALISMAN => {
                                altar_x = 0;
                                altar_y = 0;
                            }
                            _ => {
                                altar_x = 0;
                                altar_y = 0;
                            }
                        }
                        let diff_x: i32 = altar_x - player_x;
                        let diff_y: i32 = altar_y - player_y;
                        if diff_x != 0 {
                            east_o_rwest = if diff_x > 0 { "west".to_string() } else { "east".to_string() };
                        }
                        if diff_y != 0 {
                            north_o_rsouth = if diff_y > 0 { "south".to_string() } else { "north".to_string() };
                        }
                        player.message(
                            cx,
                            Some(&format!("The talisman pulls towards the {}{}.", north_o_rsouth, east_o_rwest)),
                        )?;
                    }
                }
                _ => {}
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok((((((((((((((((((((((((((((((((((((item.get_catalog_id(cx)?
            == ItemId::AIR_TALISMAN.id())
            || (item.get_catalog_id(cx)? == ItemId::CURSED_AIR_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::ENFEEBLED_AIR_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::MIND_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::CURSED_MIND_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::ENFEEBLED_MIND_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::WATER_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::CURSED_WATER_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::ENFEEBLED_WATER_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::EARTH_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::CURSED_EARTH_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::ENFEEBLED_EARTH_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::FIRE_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::CURSED_FIRE_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::ENFEEBLED_FIRE_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::BODY_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::CURSED_BODY_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::ENFEEBLED_BODY_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::COSMIC_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::CURSED_COSMIC_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::ENFEEBLED_COSMIC_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::CHAOS_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::CURSED_CHAOS_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::ENFEEBLED_CHAOS_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::NATURE_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::CURSED_NATURE_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::ENFEEBLED_NATURE_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::LAW_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::CURSED_LAW_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::ENFEEBLED_LAW_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::DEATH_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::CURSED_DEATH_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::ENFEEBLED_DEATH_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::BLOOD_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::CURSED_BLOOD_TALISMAN.id()))
            || (item.get_catalog_id(cx)? == ItemId::ENFEEBLED_BLOOD_TALISMAN.id()));
    }
}
