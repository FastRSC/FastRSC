// Translated from fastrsc/content/plugins/authentic/misc/Sleeping.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::micetomeetyou::death::Death;

pub struct Sleeping {
    me: Weak<Sleeping>,
}
impl Sleeping {
    pub fn new(cx: &Cx) -> Result<Rc<Sleeping>> {
        Ok(Rc::new_cyclic(|me| Sleeping { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Sleeping> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpInvTrigger for Sleeping {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // note that entering the sleeping bag doesn't require you to already not be sleeping nor does it interrupt walking
            if item.get_catalog_id(cx)? == ItemId::SLEEPING_BAG.id() {
                action_sender::send_enter_sleep(cx, Some(player))?;
                player.start_sleep_event(cx, false)?;
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::SLEEPING_BAG.id());
    }
}
impl OpLocTrigger for Sleeping {
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, owner: Player, object: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // special bed that can teleport you; TODO: should use unique object ID
            if ((owner.get_config(cx)?.death_island(cx)? && (!owner.get_config(cx)?.mice_to_meet_you_event(cx)?))
                && (object.get_x(cx)? == 116))
                && (object.get_y(cx)? == 534)
            {
                if Death::bed_teleport(cx, owner).await? {
                    return Ok(());
                }
            }
            // regular beds
            if (fastrsc_java::string::equals_ignore_case(&command, "rest")
                || fastrsc_java::string::equals_ignore_case(&command, "sleep"))
                || fastrsc_java::string::equals_ignore_case(&command, "lie in")
            {
                action_sender::send_enter_sleep(cx, Some(owner))?;
                if (object.get_id(cx)? == 1035) || (object.get_id(cx)? == 1162) {
                    // Crude Bed is like Sleeping Bag.
                    owner.start_sleep_event(cx, false)?;
                } else {
                    owner.start_sleep_event(cx, true)?;
                }
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(((command == "rest") || (command == "sleep")) || (command == "lie in"));
    }
}
