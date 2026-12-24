// Translated from fastrsc/content/plugins/authentic/misc/SinisterChest.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::event::rsc::impl_::poison_event::PoisonEvent;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::changeloc;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct SinisterChest {
    me: Weak<SinisterChest>,
    pub sinister_chest: Field<i32>,
    pub sinister_chest_open: Field<i32>,
}
impl SinisterChest {
    pub fn new(cx: &Cx) -> Result<Rc<SinisterChest>> {
        #[allow(unused_mut)]
        let mut this_sinister_chest: i32 = 645;
        #[allow(unused_mut)]
        let mut this_sinister_chest_open: i32 = 644;
        Ok(Rc::new_cyclic(|me| SinisterChest {
            me: me.clone(),
            sinister_chest: Field::new(this_sinister_chest),
            sinister_chest_open: Field::new(this_sinister_chest_open),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SinisterChest> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for SinisterChest {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == self.sinister_chest.get());
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == self.sinister_chest.get() {
                player.message(cx, Some("the chest is locked"))?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for SinisterChest {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(
            (item.get_catalog_id(cx)? == ItemId::SINISTER_KEY.id()) && (obj.get_id(cx)? == self.sinister_chest.get())
        );
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (item.get_catalog_id(cx)? == ItemId::SINISTER_KEY.id()) && (obj.get_id(cx)? == self.sinister_chest.get())
            {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SINISTER_KEY.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                let respawn_time: i32 = nn(&config(cx)?)?.scaled_game_ms(cx, 3000)? as i32;
                player.message(cx, Some("you unlock the chest with your key"))?;
                changeloc(cx, Some(obj), respawn_time, self.sinister_chest_open.get())?;
                player.message(cx, Some("A foul gas seeps from the chest"))?;
                player.message(cx, Some("You find a lot of herbs in the chest"))?;
                // ADD 9 HERB ITEMS FROM CHEST.
                // they are always the same rewarded herbs (see replay, there's also a rsc vid of
                // someone looting it)
                // 2 harr, 3 ranarr, 1 irit, 1 avantoe, 1 kwuarm, 1 torstol
                give(cx, Some(player), ItemId::UNIDENTIFIED_HARRALANDER.id(), 2)?;
                give(cx, Some(player), ItemId::UNIDENTIFIED_RANARR_WEED.id(), 3)?;
                give(cx, Some(player), ItemId::UNIDENTIFIED_IRIT_LEAF.id(), 1)?;
                give(cx, Some(player), ItemId::UNIDENTIFIED_AVANTOE.id(), 1)?;
                give(cx, Some(player), ItemId::UNIDENTIFIED_KWUARM.id(), 1)?;
                give(cx, Some(player), ItemId::UNIDENTIFIED_TORSTOL.id(), 1)?;
                // Poison player with damage 6.
                player.start_poison_event(cx)?;
                let poison_event: Option<PoisonEvent> = player.get_attribute::<_>(cx, "poisonEvent", None)?;
                nn(&poison_event)?.set_poison_power(cx, 68)?;
            }
            Ok(())
        })
    }
}
