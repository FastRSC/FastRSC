// Translated from fastrsc/content/plugins/authentic/npcs/falador/CassieShields.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct CassieShields {
    me: Weak<CassieShields>,
    pub shop: Field<Option<Shop>>,
}
impl CassieShields {
    pub fn new(cx: &Cx) -> Result<Rc<CassieShields>> {
        #[allow(unused_mut)]
        let mut this_shop: Option<Shop> = None;
        Ok(Rc::new_cyclic(|me| CassieShields { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CassieShields> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_shop_world(&self, cx: &Cx, world: Option<World>) -> Result<Option<Shop>> {
        if self.shop.get().is_none() {
            self.shop.set(if nn(&world)?.get_server(cx)?.get_config(cx)?.based_config_data(cx)? >= 24 {
                Some(Shop::new(
                    cx,
                    false,
                    25000,
                    100,
                    60,
                    2,
                    &[
                        Item::new_i32_i32(cx, ItemId::WOODEN_SHIELD.id(), 5)?,
                        Item::new_i32_i32(cx, ItemId::BRONZE_SQUARE_SHIELD.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::BRONZE_KITE_SHIELD.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::IRON_SQUARE_SHIELD.id(), 2)?,
                        Item::new_i32_i32(cx, ItemId::IRON_KITE_SHIELD.id(), 0)?,
                        Item::new_i32_i32(cx, ItemId::STEEL_SQUARE_SHIELD.id(), 0)?,
                        Item::new_i32_i32(cx, ItemId::STEEL_KITE_SHIELD.id(), 0)?,
                        Item::new_i32_i32(cx, ItemId::MITHRIL_SQUARE_SHIELD.id(), 0)?,
                    ],
                )?)
            } else {
                Some(Shop::new(
                    cx,
                    false,
                    25000,
                    100,
                    60,
                    2,
                    &[
                        Item::new_i32_i32(cx, ItemId::WOODEN_SHIELD.id(), 5)?,
                        Item::new_i32_i32(cx, ItemId::BRONZE_SQUARE_SHIELD.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::BRONZE_KITE_SHIELD.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::IRON_SQUARE_SHIELD.id(), 2)?,
                        Item::new_i32_i32(cx, ItemId::IRON_KITE_SHIELD.id(), 0)?,
                        Item::new_i32_i32(cx, ItemId::STEEL_SQUARE_SHIELD.id(), 0)?,
                    ],
                )?)
            });
        }
        return Ok(self.shop.get());
    }
}
impl AbstractShop for CassieShields {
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
impl OpNpcTrigger for CassieShields {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for CassieShields {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::CASSIE.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::CASSIE.id() {
                say(cx, Some(player), Some(n), &["What wares are you selling?"]).await?;
                npcsay(cx, Some(player), Some(n), &["I buy and sell shields", "Do you want to trade?"]).await?;
                let option: i32 = multi(cx, player, Some(n), &["Yes please", "No thank you"]).await?;
                if option == 0 {
                    player.set_accessing_shop(cx, self.get_shop_world(cx, Some(player.get_world(cx)?))?)?;
                    action_sender::show_shop(cx, Some(player), self.get_shop_world(cx, Some(player.get_world(cx)?))?)?;
                }
            }
            Ok(())
        })
    }
}
