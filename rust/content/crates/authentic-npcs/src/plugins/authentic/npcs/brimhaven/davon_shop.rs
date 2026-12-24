// Translated from fastrsc/content/plugins/authentic/npcs/brimhaven/DavonShop.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct DavonShop {
    me: Weak<DavonShop>,
    pub shop: Field<Shop>,
}
impl DavonShop {
    pub fn new(cx: &Cx) -> Result<Rc<DavonShop>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            60000 * 2,
            120,
            90,
            2,
            &[
                Item::new_i32_i32(cx, ItemId::UNSTRUNG_HOLY_SYMBOL_OF_SARADOMIN.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::SAPPHIRE_AMULET_OF_MAGIC.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::EMERALD_AMULET_OF_PROTECTION.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RUBY_AMULET_OF_STRENGTH.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::DIAMOND_AMULET_OF_POWER.id(), 0)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| DavonShop { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DavonShop> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for DavonShop {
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
impl OpNpcTrigger for DavonShop {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for DavonShop {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Pssst come here if you want to do some amulet trading"]).await?;
            let menu: i32 = multi(
                cx,
                player,
                Some(n),
                &[
                    "What are you selling?",
                    "What do you mean pssst?",
                    "Why don't you ever restock some types of amulets?",
                ],
            )
            .await?;
            if menu == 0 {
                player.message(cx, Some("Davon opens up his jacket to reveal some amulets"))?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            } else if menu == 1 {
                npcsay(cx, Some(player), Some(n), &["I was clearing my throat"]).await?;
            } else if menu == 2 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Some of these amulets are very hard to get", "I have to wait until an adventurer supplies me"],
                )
                .await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::DAVON.id());
    }
}
