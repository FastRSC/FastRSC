// Translated from fastrsc/content/plugins/authentic/misc/MuddyChest.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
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

pub struct MuddyChest {
    me: Weak<MuddyChest>,
    pub muddy_chest: Field<i32>,
    pub muddy_chest_open: Field<i32>,
}
impl MuddyChest {
    pub fn new(cx: &Cx) -> Result<Rc<MuddyChest>> {
        #[allow(unused_mut)]
        let mut this_muddy_chest: i32 = 222;
        #[allow(unused_mut)]
        let mut this_muddy_chest_open: i32 = 221;
        Ok(Rc::new_cyclic(|me| MuddyChest {
            me: me.clone(),
            muddy_chest: Field::new(this_muddy_chest),
            muddy_chest_open: Field::new(this_muddy_chest_open),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MuddyChest> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for MuddyChest {
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == self.muddy_chest.get() {
                player.message(cx, Some("the chest is locked"))?;
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == self.muddy_chest.get());
    }
}
impl UseLocTrigger for MuddyChest {
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == self.muddy_chest.get()) && (item.get_catalog_id(cx)? == ItemId::MUDDY_KEY.id()) {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MUDDY_KEY.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                let respawn_time: i32 = nn(&config(cx)?)?.scaled_game_ms(cx, 3000)? as i32;
                player.message(cx, Some("you unlock the chest with your key"))?;
                changeloc(cx, Some(obj), respawn_time, self.muddy_chest_open.get())?;
                player.message(cx, Some("You find some treasure in the chest"))?;
                give(cx, Some(player), ItemId::UNCUT_RUBY.id(), 1)?;
                give(cx, Some(player), ItemId::MITHRIL_BAR.id(), 1)?;
                give(cx, Some(player), ItemId::LAW_RUNE.id(), 2)?;
                give(cx, Some(player), ItemId::ANCHOVIE_PIZZA.id(), 1)?;
                give(cx, Some(player), ItemId::MITHRIL_DAGGER.id(), 1)?;
                give(cx, Some(player), ItemId::COINS.id(), 50)?;
                give(cx, Some(player), ItemId::DEATH_RUNE.id(), 2)?;
                give(cx, Some(player), ItemId::CHAOS_RUNE.id(), 10)?;
            }
            Ok(())
        })
    }
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == self.muddy_chest.get()) && (item.get_catalog_id(cx)? == ItemId::MUDDY_KEY.id()));
    }
}
