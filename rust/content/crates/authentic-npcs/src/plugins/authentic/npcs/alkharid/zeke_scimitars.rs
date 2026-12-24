// Translated from fastrsc/content/plugins/authentic/npcs/alkharid/ZekeScimitars.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct ZekeScimitars {
    me: Weak<ZekeScimitars>,
    pub shop: Field<Shop>,
}
impl ZekeScimitars {
    pub fn new(cx: &Cx) -> Result<Rc<ZekeScimitars>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            25000,
            100,
            55,
            2,
            &[
                Item::new_i32_i32(cx, ItemId::BRONZE_SCIMITAR.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::IRON_SCIMITAR.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::STEEL_SCIMITAR.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::MITHRIL_SCIMITAR.id(), 1)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| ZekeScimitars { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ZekeScimitars> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for ZekeScimitars {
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
impl OpNpcTrigger for ZekeScimitars {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for ZekeScimitars {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::ZEKE.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut options: Arr<Option<String>>;
            npcsay(cx, Some(player), Some(n), &[Some(player.get_text(cx, "ZekeAThousandGreetings")?)]).await?;
            if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)? <= 2)
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)? >= 5)
            {
                options = arr![Some("Do you want to trade?".to_string()), Some("Nice cloak".to_string()),];
            } else {
                options = arr![
                    Some("Do you want to trade?".to_string()),
                    Some("Nice cloak".to_string()),
                    Some("I'm in search of a man named adam fitzharmon".to_string()),
                ];
            }
            let option: i32 = multi(cx, player, Some(n), &options.to_vec()).await?;
            if option == 0 {
                npcsay(cx, Some(player), Some(n), &["Yes, certainly", "I deal in scimitars"]).await?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            } else if option == 1 {
                npcsay(cx, Some(player), Some(n), &["Thank you"]).await?;
            } else if option == 2 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I haven't seen him",
                        "I'm sure if he's been to Al Kharid recently",
                        "Someone around here will have seen him though",
                    ],
                )
                .await?;
            }
            Ok(())
        })
    }
}
