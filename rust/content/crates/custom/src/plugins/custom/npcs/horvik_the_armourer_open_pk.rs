// Translated from fastrsc/content/plugins/custom/npcs/HorvikTheArmourerOpenPk.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct HorvikTheArmourerOpenPk {
    me: Weak<HorvikTheArmourerOpenPk>,
    pub shop: Field<Shop>,
}
impl HorvikTheArmourerOpenPk {
    pub fn new(cx: &Cx) -> Result<Rc<HorvikTheArmourerOpenPk>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            500,
            100,
            60,
            2,
            &[
                Item::new_i32_i32(cx, ItemId::IRON_CHAIN_MAIL_BODY.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::LARGE_IRON_HELMET.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::IRON_PLATE_MAIL_BODY.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::IRON_PLATE_MAIL_LEGS.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::IRON_KITE_SHIELD.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::STEEL_CHAIN_MAIL_BODY.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::LARGE_STEEL_HELMET.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::STEEL_PLATE_MAIL_BODY.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::STEEL_PLATE_MAIL_LEGS.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::STEEL_KITE_SHIELD.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::BLACK_CHAIN_MAIL_BODY.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::LARGE_BLACK_HELMET.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::BLACK_PLATE_MAIL_BODY.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::BLACK_PLATE_MAIL_LEGS.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::BLACK_KITE_SHIELD.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::MITHRIL_CHAIN_MAIL_BODY.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::LARGE_MITHRIL_HELMET.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::MITHRIL_PLATE_MAIL_BODY.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::MITHRIL_PLATE_MAIL_LEGS.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::MITHRIL_KITE_SHIELD.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::ADAMANTITE_CHAIN_MAIL_BODY.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::LARGE_ADAMANTITE_HELMET.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::ADAMANTITE_PLATE_MAIL_BODY.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::ADAMANTITE_PLATE_MAIL_LEGS.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::ADAMANTITE_KITE_SHIELD.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::KLANKS_GAUNTLETS.id(), 1000)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| HorvikTheArmourerOpenPk { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<HorvikTheArmourerOpenPk> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for HorvikTheArmourerOpenPk {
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
impl OpNpcTrigger for HorvikTheArmourerOpenPk {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for HorvikTheArmourerOpenPk {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(player.get_config(cx)?.want_openpk_points(cx)? && (n.get_id(cx)? == NpcId::HORVIK_THE_ARMOURER.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Hello, do you need any help?"]).await?;
            let option: i32 =
                multi(cx, player, Some(n), &["No thanks. I'm just looking around", "Do you want to trade?"]).await?;
            if option == 1 {
                npcsay(cx, Some(player), Some(n), &["Yes, I have a fine selection of armour"]).await?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            }
            Ok(())
        })
    }
}
