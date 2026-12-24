// Translated from fastrsc/content/plugins/authentic/npcs/ardougne/west/Chadwell.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct Chadwell {
    me: Weak<Chadwell>,
    pub shop: Field<Shop>,
}
impl Chadwell {
    pub fn new(cx: &Cx) -> Result<Rc<Chadwell>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            true,
            3000,
            130,
            40,
            3,
            &[
                Item::new_i32_i32(cx, ItemId::ROPE.id(), 7)?,
                Item::new_i32_i32(cx, ItemId::BRONZE_PICKAXE.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::SALMON.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::BUCKET.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::TINDERBOX.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::MEAT_PIE.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::HAMMER.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::BREAD.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::BOOTS.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::POT.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::COOKEDMEAT.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::LONGBOW.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::BRONZE_ARROWS.id(), 200)?,
                Item::new_i32_i32(cx, ItemId::SLEEPING_BAG.id(), 10)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| Chadwell { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Chadwell> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for Chadwell {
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
impl OpNpcTrigger for Chadwell {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for Chadwell {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            say(cx, Some(player), Some(n), &["hello there"]).await?;
            npcsay(cx, Some(player), Some(n), &["good day, what can i get you?"]).await?;
            let options: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["nothing thanks, just browsing", "lets see what you've got"],
            )
            .await?;
            //do not send over
            if options == 0 {
                say(cx, Some(player), Some(n), &["nothing thanks"]).await?;
                npcsay(cx, Some(player), Some(n), &["ok then"]).await?;
            }
            if options == 1 {
                say(cx, Some(player), Some(n), &["let's see what you've got then"]).await?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::CHADWELL.id());
    }
}
