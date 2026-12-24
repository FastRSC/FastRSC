// Translated from fastrsc/content/plugins/authentic/itemactions/SpinningWheel.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct SpinningWheel {
    me: Weak<SpinningWheel>,
}
impl SpinningWheel {
    pub fn new(cx: &Cx) -> Result<Rc<SpinningWheel>> {
        Ok(Rc::new_cyclic(|me| SpinningWheel { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SpinningWheel> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn batch_spin(
        &self,
        cx: &Cx,
        player: Player,
        mut item: Option<Item>,
        result_string: String,
        result_catalog_id: i32,
        required_level: i32,
        experience: i32,
    ) -> Result<()> {
        if player.get_skills(cx)?.get_level(cx, skill::crafting(cx)?.id(cx)?)? < required_level {
            mes(
                cx,
                &[format!(
                    "You need to have a crafting of level {} or higher to make a {}",
                    required_level,
                    fastrsc_java::string::to_lower_case(
                        &nn(&Item::new(cx, result_catalog_id)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                    )
                )
                .as_str()],
            )?;
            return Ok(());
        }
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 2)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.message(cx, Some("You are too tired to craft"))?;
                return Ok(());
            }
        }
        item = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&item)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if item.is_none() {
            return Ok(());
        }
        let _ = player.get_carried_items(cx)?.remove(cx, item)?;
        thinkbubble(cx, item)?;
        player.play_sound(cx, "mechanical")?;
        player.message(cx, Some(&result_string))?;
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new_i32_i32(cx, result_catalog_id, 1)?))?;
        player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, experience, true)?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_spin(
                cx,
                player,
                item,
                result_string.clone(),
                result_catalog_id,
                required_level,
                experience,
            ))
            .await?;
        }
        Ok(())
    }
}
impl UseLocTrigger for SpinningWheel {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(obj.get_id(cx)? == 121);
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut produce_id: i32 = -1;
            let mut required_level: i32 = -1;
            let mut experience: i32 = -1;
            let mut verb: String;
            let mut consumed_item: String;
            let mut produced_item: String;
            if item.get_catalog_id(cx)? == ItemId::WOOL.id() {
                produce_id = ItemId::BALL_OF_WOOL.id();
                required_level = 1;
                experience = if !nn(&config(cx)?)?.old_skill_defs(cx)? { 10 } else { 0 };
                verb = "spin".to_string();
                consumed_item = "sheeps wool".to_string();
                produced_item = "nice ball of wool".to_string();
            } else if item.get_catalog_id(cx)? == ItemId::FLAX.id() {
                produce_id = ItemId::BOW_STRING.id();
                required_level = 10;
                experience = 60;
                verb = "make".to_string();
                consumed_item = "flax".to_string();
                produced_item = "bow string".to_string();
            } else {
                player.message(cx, Some("Nothing interesting happens"))?;
                return Ok(());
            }
            if produce_id == (-1) {
                return Ok(());
            }
            let mut repeat: i32 = 1;
            if nn(&config(cx)?)?.batch_progression(cx)? {
                repeat = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                    cx,
                    item.get_catalog_id(cx)?,
                    Some(false),
                )?;
            }
            let result_string: String = format!("You {} the {} into a {}", verb, consumed_item, produced_item);
            startbatch(cx, repeat)?;
            self.batch_spin(cx, player, Some(item), result_string.clone(), produce_id, required_level, experience)
                .await?;
            Ok(())
        })
    }
}
