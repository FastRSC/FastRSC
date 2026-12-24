// Translated from fastrsc/content/plugins/authentic/npcs/alkharid/LouieLegs.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct LouieLegs {
    me: Weak<LouieLegs>,
    pub shop: Field<Option<Shop>>,
}
impl LouieLegs {
    pub fn new(cx: &Cx) -> Result<Rc<LouieLegs>> {
        #[allow(unused_mut)]
        let mut this_shop: Option<Shop> = None;
        Ok(Rc::new_cyclic(|me| LouieLegs { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LouieLegs> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_shop_world(&self, cx: &Cx, world: Option<World>) -> Result<Option<Shop>> {
        if self.shop.get().is_none() {
            self.shop.set(if nn(&world)?.get_server(cx)?.get_config(cx)?.based_config_data(cx)? >= 46 {
                Some(Shop::new(
                    cx,
                    false,
                    25000,
                    100,
                    65,
                    1,
                    &[
                        Item::new_i32_i32(cx, ItemId::BRONZE_PLATE_MAIL_LEGS.id(), 5)?,
                        Item::new_i32_i32(cx, ItemId::IRON_PLATE_MAIL_LEGS.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::STEEL_PLATE_MAIL_LEGS.id(), 2)?,
                        Item::new_i32_i32(cx, ItemId::BLACK_PLATE_MAIL_LEGS.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::MITHRIL_PLATE_MAIL_LEGS.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::ADAMANTITE_PLATE_MAIL_LEGS.id(), 1)?,
                    ],
                )?)
            } else {
                Some(Shop::new(
                    cx,
                    false,
                    25000,
                    100,
                    65,
                    1,
                    &[
                        Item::new_i32_i32(cx, ItemId::BRONZE_PLATE_MAIL_LEGS.id(), 5)?,
                        Item::new_i32_i32(cx, ItemId::IRON_PLATE_MAIL_LEGS.id(), 3)?,
                        Item::new_i32_i32(cx, ItemId::STEEL_PLATE_MAIL_LEGS.id(), 2)?,
                        Item::new_i32_i32(cx, ItemId::MITHRIL_PLATE_MAIL_LEGS.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::ADAMANTITE_PLATE_MAIL_LEGS.id(), 1)?,
                    ],
                )?)
            });
        }
        return Ok(self.shop.get());
    }
}
impl AbstractShop for LouieLegs {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![self.get_shop_world(cx, world)?,]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(self.shop.get());
    }
}
impl OpNpcTrigger for LouieLegs {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for LouieLegs {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::LOUIE_LEGS.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut options: Arr<Option<String>>;
            npcsay(cx, Some(player), Some(n), &["Hey, wanna buy some armour?"]).await?;
            if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)? <= 2)
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)? >= 5)
            {
                options = arr![Some("What have you got?".to_string()), Some("No, thank you".to_string()),];
            } else {
                options = arr![
                    Some("What have you got?".to_string()),
                    Some("No, thank you".to_string()),
                    Some("I'm in search of a man named adam fitzharmon".to_string()),
                ];
            }
            let option: i32 = multi(cx, player, Some(n), &options.to_vec()).await?;
            if option == 0 {
                npcsay(cx, Some(player), Some(n), &["Take a look, see"]).await?;
                player.set_accessing_shop(cx, self.get_shop_world(cx, Some(player.get_world(cx)?))?)?;
                action_sender::show_shop(cx, Some(player), self.get_shop_world(cx, Some(player.get_world(cx)?))?)?;
            } else if option == 1 {
                //nothing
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
