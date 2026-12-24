// Translated from fastrsc/content/plugins/retro/itemactions/KeyOnGate.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::do_gate_player_game_object;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct KeyOnGate {
    me: Weak<KeyOnGate>,
}
impl KeyOnGate {
    pub const VALID_KEYS: &'static [i32] = &[ItemId::PHOENIX_GANG_KEY.id(), ItemId::PHOENIX_GANG_WEAPON_KEY.id()];
    pub const POH_GATE: i32 = 93;
    pub fn new(cx: &Cx) -> Result<Rc<KeyOnGate>> {
        Ok(Rc::new_cyclic(|me| KeyOnGate { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<KeyOnGate> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl UseLocTrigger for KeyOnGate {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(((player.get_config(cx)?.has_player_owned_houses(cx)? && (obj.get_id(cx)? == KeyOnGate::POH_GATE))
            && (!item.get_noted(cx)?))
            && in_array(cx, item.get_catalog_id(cx)?, Some(Arr::of(KeyOnGate::VALID_KEYS)))?);
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((player.get_config(cx)?.has_player_owned_houses(cx)? && (obj.get_id(cx)? == KeyOnGate::POH_GATE))
                && (!item.get_noted(cx)?))
                && in_array(cx, item.get_catalog_id(cx)?, Some(Arr::of(KeyOnGate::VALID_KEYS)))?
            {
                player.message(cx, Some("you go through the gate"))?;
                do_gate_player_game_object(cx, player, obj).await?;
            }
            Ok(())
        })
    }
}
