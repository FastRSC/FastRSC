// Translated from fastrsc/content/plugins/authentic/npcs/varrock/Scavvo.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct Scavvo {
    me: Weak<Scavvo>,
    pub scavvos_shop: Field<Option<Shop>>,
}
impl Scavvo {
    pub fn new(cx: &Cx) -> Result<Rc<Scavvo>> {
        #[allow(unused_mut)]
        let mut this_scavvos_shop: Option<Shop> = None;
        Ok(Rc::new_cyclic(|me| Scavvo { me: me.clone(), scavvos_shop: Field::new(this_scavvos_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Scavvo> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_shop_world(&self, cx: &Cx, world: Option<World>) -> Result<Option<Shop>> {
        if self.scavvos_shop.get().is_none() {
            self.scavvos_shop.set(if (nn(&world)?.get_server(cx)?.get_config(cx)?.want_chain_legs(cx)?) {
                Some(Shop::new(
                    cx,
                    false,
                    300000,
                    100,
                    60,
                    2,
                    &[
                        Item::new_i32_i32(cx, ItemId::RUNE_SKIRT.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::RUNE_PLATE_MAIL_LEGS.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::RUNE_MACE.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::RUNE_CHAIN_MAIL_BODY.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::RUNE_CHAIN_MAIL_LEGS.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::RUNE_LONG_SWORD.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::RUNE_SHORT_SWORD.id(), 1)?,
                    ],
                )?)
            } else {
                Some(Shop::new(
                    cx,
                    false,
                    300000,
                    100,
                    60,
                    2,
                    &[
                        Item::new_i32_i32(cx, ItemId::RUNE_SKIRT.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::RUNE_PLATE_MAIL_LEGS.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::RUNE_MACE.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::RUNE_CHAIN_MAIL_BODY.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::RUNE_LONG_SWORD.id(), 1)?,
                        Item::new_i32_i32(cx, ItemId::RUNE_SHORT_SWORD.id(), 1)?,
                    ],
                )?)
            });
        }
        return Ok(self.scavvos_shop.get());
    }
}
impl AbstractShop for Scavvo {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![self.get_shop_world(cx, world)?,]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(self.scavvos_shop.get());
    }
}
impl OpNpcTrigger for Scavvo {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for Scavvo {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Ello matey", "Want to buy some exciting new toys?"]).await?;
            let options: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["No, toys are for kids", "Lets have a look then", "Ooh goody goody toys"],
            )
            .await?;
            // do not send over
            if options == 0 {
                say(cx, Some(player), Some(n), &["No toys are for kids"]).await?;
            } else if options == 1 {
                say(cx, Some(player), Some(n), &["Let's have a look then"]).await?;
            } else if options == 2 {
                say(cx, Some(player), Some(n), &["Ooh goody goody toys"]).await?;
            }
            if (options == 1) || (options == 2) {
                player.set_accessing_shop(cx, self.scavvos_shop.get())?;
                action_sender::show_shop(cx, Some(player), self.scavvos_shop.get())?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::SCAVVO.id());
    }
}
