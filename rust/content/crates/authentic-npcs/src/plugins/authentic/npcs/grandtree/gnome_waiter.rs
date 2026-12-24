// Translated from fastrsc/content/plugins/authentic/npcs/grandtree/GnomeWaiter.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct GnomeWaiter {
    me: Weak<GnomeWaiter>,
    pub shop: Field<Shop>,
}
impl GnomeWaiter {
    pub fn new(cx: &Cx) -> Result<Rc<GnomeWaiter>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            30000,
            100,
            25,
            1,
            &[
                Item::new_i32_i32(cx, ItemId::GNOME_WAITER_CHEESE_AND_TOMATO_BATTA.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::GNOME_WAITER_TOAD_BATTA.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::GNOME_WAITER_WORM_BATTA.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::GNOME_WAITER_FRUIT_BATTA.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::GNOME_WAITER_VEG_BATTA.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::GNOME_WAITER_CHOCOLATE_BOMB.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::GNOME_WAITER_VEGBALL.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::GNOME_WAITER_WORM_HOLE.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::GNOME_WAITER_TANGLED_TOADS_LEGS.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::GNOME_WAITER_CHOC_CRUNCHIES.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::GNOME_WAITER_WORM_CRUNCHIES.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::GNOME_WAITER_TOAD_CRUNCHIES.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::GNOME_WAITER_SPICE_CRUNCHIES.id(), 4)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| GnomeWaiter { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GnomeWaiter> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for GnomeWaiter {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![Some(self.shop.get()),]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(Some(self.shop.get()));
    }
}
impl OpNpcTrigger for GnomeWaiter {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for GnomeWaiter {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            say(cx, Some(player), Some(n), &["hello"]).await?;
            npcsay(cx, Some(player), Some(n), &["good afternoon", "can i tempt you with our new menu?"]).await?;
            let option: i32 = multi(cx, player, Some(n), &["i'll take a look", "not really"]).await?;
            match option {
                0 => {
                    npcsay(cx, Some(player), Some(n), &["i hope you like what you see"]).await?;
                    player.set_accessing_shop(cx, Some(self.shop.get()))?;
                    action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                }
                1 => {
                    npcsay(cx, Some(player), Some(n), &["ok then, enjoy your stay"]).await?;
                }
                _ => {}
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::GNOME_WAITER.id());
    }
}
