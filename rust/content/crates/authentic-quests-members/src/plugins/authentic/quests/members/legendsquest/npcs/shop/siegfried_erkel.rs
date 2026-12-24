// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/npcs/shop/SiegfriedErkel.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct SiegfriedErkel {
    me: Weak<SiegfriedErkel>,
    pub shop: Field<Shop>,
}
impl SiegfriedErkel {
    pub fn new(cx: &Cx) -> Result<Rc<SiegfriedErkel>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            60000,
            150,
            50,
            2,
            &[
                Item::new_i32_i32(cx, ItemId::MITHRIL_SEED.id(), 6)?,
                Item::new_i32_i32(cx, ItemId::DUSTY_KEY.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::SILVERLIGHT.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::MAZE_KEY.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::RIGHT_HALF_DRAGON_SQUARE_SHIELD.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::CAPE_OF_LEGENDS.id(), 3)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| SiegfriedErkel { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SiegfriedErkel> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for SiegfriedErkel {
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
impl OpNpcTrigger for SiegfriedErkel {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for SiegfriedErkel {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? != (-1) {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I'm sorry but the services of this shop are only for ",
                        "the pleasure of those who are rightfull members of the ",
                        "Legends Guild. I would get into serious trouble if I sold ",
                        "a non-member an item from this store.",
                    ],
                )
                .await?;
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Hello there and welcome to the shop of useful items.", "Can I help you at all?"],
                )
                .await?;
                let option: i32 =
                    multi(cx, player, Some(n), &["Yes please. What are you selling?", "No thanks"]).await?;
                if option == 0 {
                    npcsay(cx, Some(player), Some(n), &["Take a look"]).await?;
                    player.set_accessing_shop(cx, Some(self.shop.get()))?;
                    action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                } else if option == 1 {
                    npcsay(cx, Some(player), Some(n), &["Ok, well, if you change your mind, do pop back."]).await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::SIEGFRIED_ERKLE.id());
    }
}
