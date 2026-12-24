// Translated from fastrsc/content/plugins/authentic/npcs/yanille/Frenita.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct Frenita {
    me: Weak<Frenita>,
    pub shop: Field<Shop>,
}
impl Frenita {
    pub fn new(cx: &Cx) -> Result<Rc<Frenita>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            3000,
            100,
            55,
            1,
            &[
                Item::new_i32_i32(cx, ItemId::PIE_DISH.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::COOKING_APPLE.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::CAKE_TIN.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::BOWL.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::POTATO.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::TINDERBOX.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::JUG.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::POT.id(), 8)?,
                Item::new_i32_i32(cx, ItemId::CHOCOLATE_BAR.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::POT_OF_FLOUR.id(), 8)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| Frenita { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Frenita> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for Frenita {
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
impl OpNpcTrigger for Frenita {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for Frenita {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Would you like to buy some cooking equipment"]).await?;
            let option: i32 = multi(cx, player, Some(n), &["Yes please", "No thankyou"]).await?;
            match option {
                0 => {
                    player.set_accessing_shop(cx, Some(self.shop.get()))?;
                    action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                }
                _ => {}
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::FRENITA.id());
    }
}
