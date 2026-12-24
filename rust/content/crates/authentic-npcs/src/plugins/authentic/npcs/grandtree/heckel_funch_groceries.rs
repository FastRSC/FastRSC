// Translated from fastrsc/content/plugins/authentic/npcs/grandtree/HeckelFunchGroceries.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct HeckelFunchGroceries {
    me: Weak<HeckelFunchGroceries>,
    pub shop: Field<Shop>,
}
impl HeckelFunchGroceries {
    pub fn new(cx: &Cx) -> Result<Rc<HeckelFunchGroceries>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            30000,
            100,
            55,
            1,
            &[
                Item::new_i32_i32(cx, ItemId::BRANDY.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::GIN.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::VODKA.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::WHISKY.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::FRESH_PINEAPPLE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::EQUA_LEAVES.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::ORANGE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::LEMON.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::LIME.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::DWELLBERRIES.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::COCKTAIL_SHAKER.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::CHOCOLATE_BAR.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::CHOCOLATE_DUST.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::CREAM.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::MILK.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::KNIFE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::GNOME_COCKTAIL_GUIDE.id(), 5)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| HeckelFunchGroceries { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<HeckelFunchGroceries> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for HeckelFunchGroceries {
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
impl OpNpcTrigger for HeckelFunchGroceries {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for HeckelFunchGroceries {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            say(cx, Some(player), Some(n), &["hello there"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "good day to you my friend ..and a beautiful one at that",
                    "would you like some groceries? i have all sorts",
                    "alcohol also, if your partial to a drink",
                ],
            )
            .await?;
            let option: i32 = multi(cx, player, Some(n), &["no thank you", "i'll have a look"]).await?;
            match option {
                0 => {
                    npcsay(cx, Some(player), Some(n), &["ahh well, all the best to you"]).await?;
                }
                1 => {
                    npcsay(cx, Some(player), Some(n), &["there's a good human"]).await?;
                    player.set_accessing_shop(cx, Some(self.shop.get()))?;
                    action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                }
                _ => {}
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::HECKEL_FUNCH.id());
    }
}
