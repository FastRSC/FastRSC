// Translated from fastrsc/content/plugins/custom/itemactions/RunecraftPotion.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addstat;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::isstatup;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct RunecraftPotion {
    me: Weak<RunecraftPotion>,
}
impl RunecraftPotion {
    pub const RUNECRAFT_POTIONS: &'static [i32] = &[
        ItemId::FULL_RUNECRAFT_POTION.id(),
        ItemId::TWO_RUNECRAFT_POTION.id(),
        ItemId::ONE_RUNECRAFT_POTION.id(),
        ItemId::FULL_SUPER_RUNECRAFT_POTION.id(),
        ItemId::TWO_SUPER_RUNECRAFT_POTION.id(),
        ItemId::ONE_SUPER_RUNECRAFT_POTION.id(),
    ];
    pub fn new(cx: &Cx) -> Result<Rc<RunecraftPotion>> {
        Ok(Rc::new_cyclic(|me| RunecraftPotion { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<RunecraftPotion> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn use_runecraft_potion(
        cx: &Cx,
        player: Player,
        item: Item,
        new_item: i32,
        super_pot: bool,
        left: i32,
    ) -> Result<()> {
        let affected_stat: i32 = skill::runecraft(cx)?.id(cx)?;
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
        player.message(
            cx,
            Some(&format!(
                "You drink some of your {}",
                fastrsc_java::string::to_lower_case(&nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?)
            )),
        )?;
        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, new_item)?))?;
        let mut new_stat: i32 = 0;
        // TODO Should probably put the boost values in some kind of configuration or definition at some point.
        addstat(cx, player, skill::runecraft(cx)?.id(cx)?, if super_pot { 6 } else { 3 }, 0)?;
        delay(cx, 2).await?;
        if left <= 0 {
            player.message(cx, Some("You have finished your potion"))?;
        } else {
            player.message(cx, Some(&format!("You have {} doses of potion left", left)))?;
        }
        Ok(())
    }
}
impl OpInvTrigger for RunecraftPotion {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        if !fastrsc_java::string::equals_ignore_case(&command, "drink") {
            return Ok(false);
        }
        let id: i32 = item.get_catalog_id(cx)?;
        return Ok(in_array(cx, id, Some(Arr::of(RunecraftPotion::RUNECRAFT_POTIONS)))?);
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
            if !nn(&config(cx)?)?.want_runecraft(cx)? {
                return Ok(());
            }
            let id: i32 = item.get_catalog_id(cx)?;
            if id == ItemId::FULL_RUNECRAFT_POTION.id() {
                RunecraftPotion::use_runecraft_potion(cx, player, item, ItemId::TWO_RUNECRAFT_POTION.id(), false, 2)
                    .await?;
            } else if id == ItemId::TWO_RUNECRAFT_POTION.id() {
                RunecraftPotion::use_runecraft_potion(cx, player, item, ItemId::ONE_RUNECRAFT_POTION.id(), false, 1)
                    .await?;
            } else if id == ItemId::ONE_RUNECRAFT_POTION.id() {
                RunecraftPotion::use_runecraft_potion(cx, player, item, ItemId::EMPTY_VIAL.id(), false, 0).await?;
            } else if id == ItemId::FULL_SUPER_RUNECRAFT_POTION.id() {
                RunecraftPotion::use_runecraft_potion(
                    cx,
                    player,
                    item,
                    ItemId::TWO_SUPER_RUNECRAFT_POTION.id(),
                    true,
                    2,
                )
                .await?;
            } else if id == ItemId::TWO_SUPER_RUNECRAFT_POTION.id() {
                RunecraftPotion::use_runecraft_potion(
                    cx,
                    player,
                    item,
                    ItemId::ONE_SUPER_RUNECRAFT_POTION.id(),
                    true,
                    1,
                )
                .await?;
            } else if id == ItemId::ONE_SUPER_RUNECRAFT_POTION.id() {
                RunecraftPotion::use_runecraft_potion(cx, player, item, ItemId::EMPTY_VIAL.id(), true, 0).await?;
            }
            Ok(())
        })
    }
}
