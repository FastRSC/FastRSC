// Translated from fastrsc/content/plugins/authentic/npcs/edgeville/OziachsRunePlateShop.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct OziachsRunePlateShop {
    me: Weak<OziachsRunePlateShop>,
    pub shop: Field<Shop>,
}
impl OziachsRunePlateShop {
    pub fn new(cx: &Cx) -> Result<Rc<OziachsRunePlateShop>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop =
            Shop::new(cx, false, 30000, 100, 60, 2, &[Item::new_i32_i32(cx, ItemId::RUNE_PLATE_MAIL_BODY.id(), 2)?])?;
        Ok(Rc::new_cyclic(|me| OziachsRunePlateShop { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<OziachsRunePlateShop> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for OziachsRunePlateShop {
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
impl OpNpcTrigger for OziachsRunePlateShop {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for OziachsRunePlateShop {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::OZIACH.id())
            && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)? == (-1)));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            say(cx, Some(player), Some(n), &["I have slain the dragon"]).await?;
            npcsay(cx, Some(player), Some(n), &["Well done"]).await?;
            let option: i32 =
                multi(cx, player, Some(n), &["Can I buy a rune plate mail body now please?", "Thank you"]).await?;
            if option == 0 {
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            }
            Ok(())
        })
    }
}
