// Translated from fastrsc/content/plugins/custom/npcs/LowesArcheryOpenPk.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LowesArcheryOpenPk {
    me: Weak<LowesArcheryOpenPk>,
    pub shop: Field<Shop>,
}
impl LowesArcheryOpenPk {
    pub fn new(cx: &Cx) -> Result<Rc<LowesArcheryOpenPk>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            500,
            100,
            55,
            1,
            &[
                Item::new_i32_i32(cx, ItemId::IRON_ARROWS.id(), 250000)?,
                Item::new_i32_i32(cx, ItemId::STEEL_ARROWS.id(), 200000)?,
                Item::new_i32_i32(cx, ItemId::MITHRIL_ARROWS.id(), 150000)?,
                Item::new_i32_i32(cx, ItemId::ADAMANTITE_ARROWS.id(), 100000)?,
                Item::new_i32_i32(cx, ItemId::SHORTBOW.id(), 1000)?,
                Item::new_i32_i32(cx, ItemId::LONGBOW.id(), 1000)?,
                Item::new_i32_i32(cx, ItemId::WILLOW_SHORTBOW.id(), 1000)?,
                Item::new_i32_i32(cx, ItemId::WILLOW_LONGBOW.id(), 1000)?,
                Item::new_i32_i32(cx, ItemId::MAPLE_SHORTBOW.id(), 1000)?,
                Item::new_i32_i32(cx, ItemId::MAPLE_LONGBOW.id(), 1000)?,
                Item::new_i32_i32(cx, ItemId::YEW_SHORTBOW.id(), 1000)?,
                Item::new_i32_i32(cx, ItemId::YEW_LONGBOW.id(), 1000)?,
                Item::new_i32_i32(cx, ItemId::MAGIC_LONGBOW.id(), 1000)?,
                Item::new_i32_i32(cx, ItemId::MAGIC_SHORTBOW.id(), 1000)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| LowesArcheryOpenPk { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LowesArcheryOpenPk> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for LowesArcheryOpenPk {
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
impl OpNpcTrigger for LowesArcheryOpenPk {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for LowesArcheryOpenPk {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(player.get_config(cx)?.want_openpk_points(cx)? && (n.get_id(cx)? == NpcId::LOWE.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Welcome to Lowe's Archery Store", "Do you want to see my wares?"])
                .await?;
            let option: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["Yes please", "No, I prefer to bash things close up"],
            )
            .await?;
            //do not send over
            if option == 0 {
                say(cx, Some(player), Some(n), &["Yes Please"]).await?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            } else if option == 1 {
                say(cx, Some(player), Some(n), &["No, I prefer to bash things close up"]).await?;
            }
            Ok(())
        })
    }
}
