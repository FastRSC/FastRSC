// Translated from fastrsc/content/plugins/custom/itemactions/SaradominPotion.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::constants::skill::Skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addstat;
use fastrsc_content_api::api::plugins::functions::concat;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::isstatup;
use fastrsc_content_api::api::plugins::functions::substat;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct SaradominPotion {
    me: Weak<SaradominPotion>,
}
impl SaradominPotion {
    pub fn new(cx: &Cx) -> Result<Rc<SaradominPotion>> {
        Ok(Rc::new_cyclic(|me| SaradominPotion { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SaradominPotion> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn use_saradomin_potion(cx: &Cx, player: Player, item: Item, new_item: i32, left: i32) -> Result<()> {
        let affected_stat: i32 = skill::defense(cx)?.id(cx)?;
        if player.get_config(cx)?.wait_to_reboost(cx)? && isstatup(cx, player.into(), affected_stat)? {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "You already have boosted {}",
                    player
                        .get_world(cx)?
                        .get_server(cx)?
                        .get_constants(cx)?
                        .get_skills(cx)?
                        .get_skill_name(cx, affected_stat)?
                )),
            )?;
            return Ok(());
        }
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        player.message(cx, Some("You drink some of the cleansed liquid"))?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, new_item)?))?;
        let is_last_dose: bool = item.get_catalog_id(cx)? == ItemId::ONE_POTION_OF_SARADOMIN.id();
        let common_affected_stats: Arr<i32> = arr![
            skill::attack(cx)?.id(cx)?,
            skill::defense(cx)?.id(cx)?,
            skill::strength(cx)?.id(cx)?,
            skill::hits(cx)?.id(cx)?,
            skill::ranged(cx)?.id(cx)?,
        ];
        let magic_stats: Arr<Skill> = player.get_skills(cx)?.get_magic_skills(cx)?;
        let magic_ids: Arr<i32> = Arr::filled(magic_stats.len(), 0)?;
        for i in 0..magic_stats.len() {
            magic_ids.set(i, magic_stats.get(i)?.id(cx)?)?;
        }
        let affected_stats: Arr<i32> = concat::<Arr<i32>>(cx, common_affected_stats.clone(), magic_ids.clone())?;
        let percentage_increase: Arr<i32> = concat::<Arr<i32>>(
            cx,
            arr![-10, 20, -10, 15, -10,],
            Arr::from_vec(stream::map(magic_ids.to_vec(), |x: i32| -> Result<_> { Ok(-10) })?),
        )?;
        let modifier: Arr<i32> = concat::<Arr<i32>>(
            cx,
            arr![-1, 1, -1, 1, -1,],
            Arr::from_vec(stream::map(magic_ids.to_vec(), |x: i32| -> Result<_> { Ok(-1) })?),
        )?;
        if is_last_dose {
            for i in 0..affected_stats.len() {
                modifier.set(i, modifier.get(i)? * 3)?;
            }
        }
        for i in 0..affected_stats.len() {
            let is_boost: bool = percentage_increase.get(i)? >= 0;
            if is_boost {
                addstat(cx, player, affected_stats.get(i)?, modifier.get(i)?, percentage_increase.get(i)?)?;
            } else {
                substat(cx, player, affected_stats.get(i)?, -modifier.get(i)?, -percentage_increase.get(i)?)?;
            }
        }
        delay(cx, 2).await?;
        if left <= 0 {
            player.message(cx, Some("You have finished your potion"))?;
        } else {
            player.message(
                cx,
                Some(&format!(
                    "You have {} dose{} of potion left",
                    left,
                    (if left == 1 { "".to_string() } else { "s".to_string() })
                )),
            )?;
        }
        Ok(())
    }
}
impl OpInvTrigger for SaradominPotion {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        if !fastrsc_java::string::equals_ignore_case(&command, "drink") {
            return Ok(false);
        }
        let id: i32 = item.get_catalog_id(cx)?;
        if in_array_object_objects(
            cx,
            Obj::from(id),
            &[
                Obj::from(ItemId::FULL_POTION_OF_SARADOMIN.id()),
                Obj::from(ItemId::TWO_POTION_OF_SARADOMIN.id()),
                Obj::from(ItemId::ONE_POTION_OF_SARADOMIN.id()),
            ],
        )? {
            return Ok(true);
        }
        return Ok(false);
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
            let id: i32 = item.get_catalog_id(cx)?;
            if id == ItemId::FULL_POTION_OF_SARADOMIN.id() {
                SaradominPotion::use_saradomin_potion(cx, player, item, ItemId::TWO_POTION_OF_SARADOMIN.id(), 2)
                    .await?;
            } else if id == ItemId::TWO_POTION_OF_SARADOMIN.id() {
                SaradominPotion::use_saradomin_potion(cx, player, item, ItemId::ONE_POTION_OF_SARADOMIN.id(), 1)
                    .await?;
            } else if id == ItemId::ONE_POTION_OF_SARADOMIN.id() {
                SaradominPotion::use_saradomin_potion(cx, player, item, ItemId::EMPTY_VIAL.id(), 0).await?;
            }
            Ok(())
        })
    }
}
