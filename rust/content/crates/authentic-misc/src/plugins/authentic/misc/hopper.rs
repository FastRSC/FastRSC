// Translated from fastrsc/content/plugins/authentic/misc/Hopper.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addobject_world_i32_i32_i32_i32;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::formulae;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Hopper {
    me: Weak<Hopper>,
}
impl Hopper {
    pub fn new(cx: &Cx) -> Result<Rc<Hopper>> {
        Ok(Rc::new_cyclic(|me| Hopper { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Hopper> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for Hopper {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((obj.get_game_object_def(cx)?.is_some()
            && (fastrsc_java::string::to_lower_case(&nn(&nn(&obj.get_game_object_def(cx)?)?.get_name(cx)?)?)
                == "hopper"))
            && (command == "operate"));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            mes(cx, &["You operate the hopper"])?;
            delay_none(cx).await?;
            player.play_sound(cx, "mechanical")?;
            let contains: i32 = nn(&obj.get_attribute::<i32>(cx, "contains_item", Some(-1))?)?;
            if contains != ItemId::GRAIN.id() {
                player.message(cx, Some("Nothing interesting happens"))?;
                return Ok(());
            }
            player.message(cx, Some("The grain slides down the chute"))?;
            let mut off_y: i32 = 0;
            /* Chute in Chef's guild has offsetY -2 from calculated */
            if (obj.get_x(cx)? == 179) && (obj.get_y(cx)? == 2371) {
                off_y = -2;
            }
            if obj.get_id(cx)? == 246 {
                addobject_world_i32_i32_i32_i32(cx, player.get_world(cx)?, ItemId::FLOUR.id(), 1, 162, 3533)?;
            } else {
                addobject_world_i32_i32_i32_i32(
                    cx,
                    player.get_world(cx)?,
                    ItemId::FLOUR.id(),
                    1,
                    obj.get_x(cx)?,
                    formulae::get_new_y(cx, formulae::get_new_y(cx, obj.get_y(cx)?, false)?, false)? + off_y,
                )?;
            }
            obj.remove_attribute(cx, "contains_item")?;
            Ok(())
        })
    }
}
impl UseLocTrigger for Hopper {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(((((obj.get_id(cx)? == 52) || (obj.get_id(cx)? == 173)) || (obj.get_id(cx)? == 246))
            || (obj.get_id(cx)? == 343))
            && (item.get_catalog_id(cx)? == ItemId::GRAIN.id()));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_attribute::<Obj>(cx, "contains_item", None)?.is_some() {
                player.message(cx, Some("There is already grain in the hopper"))?;
                return Ok(());
            }
            thinkbubble(cx, Some(item))?;
            obj.set_attribute(cx, "contains_item", Obj::from(item.get_catalog_id(cx)?))?;
            // The trigger's item is still carried at the plugin's first run (design §2, U178).
            let _ = player.get_carried_items(cx)?.remove(cx, Some(item))?;
            player.message(cx, Some("You put the grain in the hopper"))?;
            Ok(())
        })
    }
}
