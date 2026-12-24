// Translated from fastrsc/content/plugins/authentic/npcs/varrock/VarrockSwords.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct VarrockSwords {
    me: Weak<VarrockSwords>,
    pub shop: Field<Shop>,
}
impl VarrockSwords {
    pub fn new(cx: &Cx) -> Result<Rc<VarrockSwords>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            30000,
            100,
            60,
            2,
            &[
                Item::new_i32_i32(cx, ItemId::BRONZE_SHORT_SWORD.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::IRON_SHORT_SWORD.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::STEEL_SHORT_SWORD.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::BLACK_SHORT_SWORD.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::MITHRIL_SHORT_SWORD.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::ADAMANTITE_SHORT_SWORD.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::BRONZE_LONG_SWORD.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::IRON_LONG_SWORD.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::STEEL_LONG_SWORD.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::BLACK_LONG_SWORD.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::MITHRIL_LONG_SWORD.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::ADAMANTITE_LONG_SWORD.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::BRONZE_DAGGER.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::IRON_DAGGER.id(), 6)?,
                Item::new_i32_i32(cx, ItemId::STEEL_DAGGER.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::BLACK_DAGGER.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::MITHRIL_DAGGER.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::ADAMANTITE_DAGGER.id(), 2)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| VarrockSwords { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<VarrockSwords> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for VarrockSwords {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![Some(self.shop.get()),]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(Some(self.shop.get()));
    }
}
impl OpNpcTrigger for VarrockSwords {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for VarrockSwords {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((!player.get_config(cx)?.want_openpk_points(cx)?)
            && ((n.get_id(cx)? == NpcId::SHOPKEEPER_VARROCK_SWORD.id())
                || (n.get_id(cx)? == NpcId::SHOP_ASSISTANT_VARROCK_SWORD.id())));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (n.get_id(cx)? == NpcId::SHOPKEEPER_VARROCK_SWORD.id())
                || (n.get_id(cx)? == NpcId::SHOP_ASSISTANT_VARROCK_SWORD.id())
            {
                npcsay(cx, Some(player), Some(n), &["Hello bold adventurer", "Can I interest you in some swords?"])
                    .await?;
                let options: Arr<Option<String>> =
                    arr![Some("Yes please".to_string()), Some("No, I'm OK for swords right now".to_string()),];
                let option: i32 = multi(cx, player, Some(n), &options.to_vec()).await?;
                match option {
                    0 => {
                        player.set_accessing_shop(cx, Some(self.shop.get()))?;
                        action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                    }
                    1 => {
                        npcsay(cx, Some(player), Some(n), &["Come back if you need any"]).await?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
