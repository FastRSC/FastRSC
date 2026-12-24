// Translated from fastrsc/content/plugins/authentic/misc/Bones.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::skill_capes;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Bones {
    me: Weak<Bones>,
}
impl Bones {
    pub fn new(cx: &Cx) -> Result<Rc<Bones>> {
        Ok(Rc::new_cyclic(|me| Bones { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Bones> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn bury_bones(&self, cx: &Cx, player: Player, item: Item) -> Result<()> {
        let to_remove: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                item.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if to_remove.is_none() {
            return Ok(());
        }
        player.player_server_message(cx, MessageType::QUEST, Some("you dig a hole in the ground"))?;
        delay_none(cx).await?;
        player.player_server_message(cx, MessageType::QUEST, Some("You bury the bones"))?;
        if player.get_carried_items(cx)?.remove(cx, to_remove)? != ((-1) as i64) {
            self.give_bones_experience_player_item(cx, player, item)?;
        }
        if skill_capes::should_activate(cx, player, ItemId::PRAYER_CAPE)? {
            self.prayer_cape(cx, player, item)?;
        }
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            Box::pin(self.bury_bones(cx, player, item)).await?;
        }
        Ok(())
    }
    pub fn give_bones_experience_player_item(&self, cx: &Cx, player: Player, item: Item) -> Result<()> {
        self.give_bones_experience(cx, player, item, false)?;
        Ok(())
    }
    pub fn give_bones_experience(&self, cx: &Cx, player: Player, item: Item, bonecrusher: bool) -> Result<()> {
        // TODO: Config for custom sounds.
        //owner.playSound("takeobject");
        let mut prayer_skill_ids: Arr<i32>;
        if player.get_config(cx)?.divided_good_evil(cx)? {
            // per Rab, historically gave same xp to praygood and prayevil
            // This was also confirmed by Gugge when both skills leveled same time to 5
            prayer_skill_ids = arr![skill::praygood(cx)?.id(cx)?, skill::prayevil(cx)?.id(cx)?,];
        } else {
            prayer_skill_ids = arr![skill::prayer(cx)?.id(cx)?,];
        }
        let factor: i32 = if player.get_config(cx)?.old_pray_xp(cx)? { 3 } else { 2 }; // factor to divide by modern is 2 / 2 or 1
        let mut skill_xp: i32 = 0;
        match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
            ItemId::BONES => {
                skill_xp = 2 * 15; // divided by factor below for 3.75
            }
            ItemId::BAT_BONES => {
                skill_xp = 2 * 18; // divided by factor below for 4.5
            }
            ItemId::BIG_BONES => {
                skill_xp = 2 * 50; // divided by factor below for 12.5
            }
            ItemId::DRAGON_BONES => {
                skill_xp = 2 * 240; // divided by factor below for 60
            }
            _ => {
                player.message(cx, Some("Nothing interesting happens"))?;
            }
        }
        if skill_xp > 0 {
            for pray_skill_id in prayer_skill_ids.to_vec() {
                let mut xp_to_give: i32 = num::idiv(skill_xp, factor)?;
                if bonecrusher {
                    xp_to_give /= 2;
                }
                player.inc_exp(cx, pray_skill_id, xp_to_give, true)?;
            }
        }
        Ok(())
    }
    pub fn prayer_cape(&self, cx: &Cx, player: Player, bone: Item) -> Result<()> {
        let current_prayer_level: i32 = player.get_skills(cx)?.get_level(cx, skill::prayer(cx)?.id(cx)?)?;
        let max_prayer_level: i32 = player.get_skills(cx)?.get_max_stat(cx, skill::prayer(cx)?.id(cx)?)?;
        if current_prayer_level >= max_prayer_level {
            return Ok(());
        }
        let mut points_to_restore: i32 = 0;
        match ItemId::get_by_id(cx, bone.get_catalog_id(cx)?)? {
            ItemId::BONES | ItemId::BAT_BONES => {
                points_to_restore = 1;
            }
            ItemId::BIG_BONES => {
                points_to_restore = 2;
            }
            ItemId::DRAGON_BONES => {
                points_to_restore = 4;
            }
            _ => {}
        }
        if points_to_restore > 0 {
            mes(
                cx,
                &[format!("@yel@Your prayer cape activates, restoring {} prayer points!", points_to_restore).as_str()],
            )?;
            let mut new_prayer: i32 = current_prayer_level + points_to_restore;
            if new_prayer > max_prayer_level {
                new_prayer = max_prayer_level;
            }
            player.get_skills(cx)?.set_level_i32_i32_bool(cx, skill::prayer(cx)?.id(cx)?, new_prayer, true)?;
        }
        Ok(())
    }
}
impl OpInvTrigger for Bones {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(fastrsc_java::string::equals_ignore_case(&command, "bury")
            && (item.get_catalog_id(cx)? != ItemId::RASHILIYA_CORPSE.id()));
    }
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::RASHILIYA_CORPSE.id() {
                return Ok(());
            }
            if fastrsc_java::string::equals_ignore_case(&command, "bury") {
                if item.get_noted(cx)? {
                    player.message(cx, Some("You can't bury noted bones"))?;
                    return Ok(());
                }
                let mut bury_amount: i32 = 1;
                if nn(&config(cx)?)?.batch_progression(cx)? {
                    let inv_amount: i32 = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                        cx,
                        item.get_catalog_id(cx)?,
                        Some(false),
                    )?;
                    bury_amount = if (item.get_amount(cx)? > inv_amount) { inv_amount } else { item.get_amount(cx)? };
                }
                startbatch(cx, bury_amount)?;
                self.bury_bones(cx, player, item).await?;
            }
            Ok(())
        })
    }
}
impl UseInvTrigger for Bones {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut bones: Item;
            if item1.get_catalog_id(cx)? == ItemId::BONECRUSHER.id() {
                bones = item2;
            } else {
                bones = item1;
            }
            mes(cx, &["You place the bones into the bonecrusher"])?;
            rune_script::remove(cx, bones.get_catalog_id(cx)?, 1)?;
            delay(cx, 3).await?;
            mes(cx, &["The gods are angered by your sacrilege"])?;
            self.give_bones_experience(cx, player, bones, true)?;
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        if item1.get_catalog_id(cx)? == ItemId::BONECRUSHER.id() {
            return Ok((((item2.get_catalog_id(cx)? == ItemId::BONES.id())
                || (item2.get_catalog_id(cx)? == ItemId::BAT_BONES.id()))
                || (item2.get_catalog_id(cx)? == ItemId::BIG_BONES.id()))
                || (item2.get_catalog_id(cx)? == ItemId::DRAGON_BONES.id()));
        } else if item2.get_catalog_id(cx)? == ItemId::BONECRUSHER.id() {
            return Ok((((item1.get_catalog_id(cx)? == ItemId::BONES.id())
                || (item1.get_catalog_id(cx)? == ItemId::BAT_BONES.id()))
                || (item1.get_catalog_id(cx)? == ItemId::BIG_BONES.id()))
                || (item1.get_catalog_id(cx)? == ItemId::DRAGON_BONES.id()));
        }
        return Ok(false);
    }
}
