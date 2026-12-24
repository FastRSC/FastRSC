// Translated from fastrsc/content/plugins/authentic/npcs/grandtree/Gulluck.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct Gulluck {
    me: Weak<Gulluck>,
    pub shop: Field<Shop>,
}
impl Gulluck {
    pub fn new(cx: &Cx) -> Result<Rc<Gulluck>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            3000,
            100,
            25,
            1,
            &[
                Item::new_i32_i32(cx, ItemId::BRONZE_ARROWS.id(), 200)?,
                Item::new_i32_i32(cx, ItemId::CROSSBOW_BOLTS.id(), 150)?,
                Item::new_i32_i32(cx, ItemId::OYSTER_PEARL_BOLTS.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::SHORTBOW.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::LONGBOW.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::CROSSBOW.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::BRONZE_ARROW_HEADS.id(), 200)?,
                Item::new_i32_i32(cx, ItemId::IRON_ARROW_HEADS.id(), 180)?,
                Item::new_i32_i32(cx, ItemId::STEEL_ARROW_HEADS.id(), 160)?,
                Item::new_i32_i32(cx, ItemId::MITHRIL_ARROW_HEADS.id(), 140)?,
                Item::new_i32_i32(cx, ItemId::IRON_AXE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::STEEL_AXE.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::IRON_BATTLE_AXE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::STEEL_BATTLE_AXE.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::MITHRIL_BATTLE_AXE.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::BRONZE_2_HANDED_SWORD.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::IRON_2_HANDED_SWORD.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::STEEL_2_HANDED_SWORD.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::BLACK_2_HANDED_SWORD.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::MITHRIL_2_HANDED_SWORD.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::ADAMANTITE_2_HANDED_SWORD.id(), 1)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| Gulluck { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Gulluck> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for Gulluck {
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
impl OpNpcTrigger for Gulluck {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for Gulluck {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::GULLUCK.id() {
                say(cx, Some(player), Some(n), &["hello"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["good day brave adventurer", "could i interest you in my fine selection of weapons?"],
                )
                .await?;
                let option: i32 = multi(cx, player, Some(n), &["i'll take a look", "no thanks"]).await?;
                match option {
                    0 => {
                        player.set_accessing_shop(cx, Some(self.shop.get()))?;
                        action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                    }
                    1 => {
                        npcsay(cx, Some(player), Some(n), &["grrrr"]).await?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::GULLUCK.id());
    }
}
