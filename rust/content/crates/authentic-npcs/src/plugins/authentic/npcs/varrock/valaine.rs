// Translated from fastrsc/content/plugins/authentic/npcs/varrock/Valaine.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct Valaine {
    me: Weak<Valaine>,
    pub vals_shop: Field<Shop>,
}
impl Valaine {
    pub fn new(cx: &Cx) -> Result<Rc<Valaine>> {
        #[allow(unused_mut)]
        let mut this_vals_shop: Shop = Shop::new(
            cx,
            true,
            60000,
            130,
            40,
            3,
            &[
                Item::new_i32_i32(cx, ItemId::BLUE_CAPE.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::LARGE_BLACK_HELMET.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::BLACK_PLATE_MAIL_LEGS.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::ADAMANTITE_PLATE_MAIL_BODY.id(), 1)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| Valaine { me: me.clone(), vals_shop: Field::new(this_vals_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Valaine> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for Valaine {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![Some(self.vals_shop.get()),]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(Some(self.vals_shop.get()));
    }
}
impl OpNpcTrigger for Valaine {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for Valaine {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::VALAINE.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Hello there.", "Want to have a look at what we're selling today?"])
                .await?;
            let opt: i32 =
                multi_player_npc_bool_strs(cx, player, Some(n), false, &["Yes please", "No thank you"]).await?;
            //do not send over
            if opt == 0 {
                say(cx, Some(player), Some(n), &["Yes please."]).await?;
                player.set_accessing_shop(cx, Some(self.vals_shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.vals_shop.get()))?;
            }
            Ok(())
        })
    }
}
