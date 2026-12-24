// Translated from fastrsc/content/plugins/authentic/npcs/lostcity/Irksol.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct Irksol {
    me: Weak<Irksol>,
    pub shop: Field<Shop>,
}
impl Irksol {
    pub fn new(cx: &Cx) -> Result<Rc<Irksol>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop =
            Shop::new(cx, false, 3000, 50, 30, 2, &[Item::new_i32_i32(cx, ItemId::RUBY_RING.id(), 5)?])?;
        Ok(Rc::new_cyclic(|me| Irksol { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Irksol> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for Irksol {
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
impl OpNpcTrigger for Irksol {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for Irksol {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::IRKSOL.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["selling ruby rings", "The best deals in all the planes of existance"],
                )
                .await?;
                let option: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &["I'm interested in these deals", "No thankyou"],
                )
                .await?;
                //do not send over
                match option {
                    0 => {
                        say(cx, Some(player), Some(n), &["I'm interested in these deals"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Take a look at these beauties"]).await?;
                        player.set_accessing_shop(cx, Some(self.shop.get()))?;
                        action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["no thankyou"]).await?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::IRKSOL.id());
    }
}
