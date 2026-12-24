// Translated from fastrsc/content/plugins/authentic/npcs/varrock/ZaffsStaffs.java by tools/content-tools (RustPort); not edited by hand.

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
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ZaffsStaffs {
    me: Weak<ZaffsStaffs>,
    pub shop: Field<Option<Shop>>,
}
impl ZaffsStaffs {
    pub fn new(cx: &Cx) -> Result<Rc<ZaffsStaffs>> {
        #[allow(unused_mut)]
        let mut this_shop: Option<Shop> = None;
        Ok(Rc::new_cyclic(|me| ZaffsStaffs { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ZaffsStaffs> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_shop_world(&self, cx: &Cx, world: Option<World>) -> Result<Option<Shop>> {
        if self.shop.get().is_none() {
            self.shop.set(if (nn(&world)?.get_server(cx)?.get_config(cx)?.member_world(cx)?) {
                Some(Shop::new(
                    cx,
                    false,
                    30000,
                    100,
                    55,
                    2,
                    &[
                        Item::new_i32_i32(cx, ItemId::BATTLESTAFF.id(), 5)?,
                        Item::new_i32_i32(cx, ItemId::STAFF.id(), 5)?,
                        Item::new_i32_i32(cx, ItemId::MAGIC_STAFF.id(), 5)?,
                        Item::new_i32_i32(cx, ItemId::STAFF_OF_AIR.id(), 2)?,
                        Item::new_i32_i32(cx, ItemId::STAFF_OF_WATER.id(), 2)?,
                        Item::new_i32_i32(cx, ItemId::STAFF_OF_EARTH.id(), 2)?,
                        Item::new_i32_i32(cx, ItemId::STAFF_OF_FIRE.id(), 2)?,
                    ],
                )?)
            } else {
                Some(Shop::new(
                    cx,
                    false,
                    30000,
                    100,
                    55,
                    2,
                    &[
                        Item::new_i32_i32(cx, ItemId::STAFF.id(), 5)?,
                        Item::new_i32_i32(cx, ItemId::MAGIC_STAFF.id(), 5)?,
                        Item::new_i32_i32(cx, ItemId::STAFF_OF_AIR.id(), 2)?,
                        Item::new_i32_i32(cx, ItemId::STAFF_OF_WATER.id(), 2)?,
                        Item::new_i32_i32(cx, ItemId::STAFF_OF_EARTH.id(), 2)?,
                        Item::new_i32_i32(cx, ItemId::STAFF_OF_FIRE.id(), 2)?,
                    ],
                )?)
            });
        }
        return Ok(self.shop.get());
    }
}
impl AbstractShop for ZaffsStaffs {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![self.get_shop_world(cx, world)?,]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(self.shop.get());
    }
}
impl OpNpcTrigger for ZaffsStaffs {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for ZaffsStaffs {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::ZAFF.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Would you like to buy or sell some staffs?"]).await?;
            let option: i32 = multi(cx, player, Some(n), &["Yes please", "No, thank you"]).await?;
            if option == 0 {
                player.set_accessing_shop(cx, self.get_shop_world(cx, Some(player.get_world(cx)?))?)?;
                action_sender::show_shop(cx, Some(player), self.get_shop_world(cx, Some(player.get_world(cx)?))?)?;
            }
            Ok(())
        })
    }
}
