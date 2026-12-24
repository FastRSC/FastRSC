// Translated from fastrsc/content/plugins/authentic/minigames/mage_arena/Chamber_Guardian.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Chamber_Guardian {
    me: Weak<Chamber_Guardian>,
    pub shop: Field<Shop>,
}
impl Chamber_Guardian {
    pub fn new(cx: &Cx) -> Result<Rc<Chamber_Guardian>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            true,
            60000 * 5,
            100,
            60,
            2,
            &[
                Item::new_i32_i32(cx, ItemId::STAFF_OF_ZAMORAK.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::STAFF_OF_SARADOMIN.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::STAFF_OF_GUTHIX.id(), 5)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| Chamber_Guardian { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Chamber_Guardian> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for Chamber_Guardian {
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
impl OpNpcTrigger for Chamber_Guardian {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for Chamber_Guardian {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_cache(cx)?.has_key(cx, Some("mage_arena"))?
                && (player.get_cache(cx)?.get_int(cx, "mage_arena")? == 2)
            {
                say(cx, Some(player), Some(n), &["hello my friend, kolodion sent me down"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "sssshhh...the gods are talking..i can hear their whispers",
                        "..can you hear them adventurer...they're calling you",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["erm...ok!"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["go and chant to the the sacred stone of your chosen god", "you will be rewarded"],
                )
                .await?;
                say(cx, Some(player), Some(n), &["ok?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "once you're done come back to me...",
                        "...and i'll supply you with a mage staff ready for battle",
                    ],
                )
                .await?;
                player.get_cache(cx)?.set(cx, "mage_arena", 3)?;
            } else if (player.get_cache(cx)?.has_key(cx, Some("mage_arena"))?
                && (player.get_cache(cx)?.get_int(cx, "mage_arena")? == 3))
                && ((player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ZAMORAK_CAPE.id(), Some(false))?
                    || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SARADOMIN_CAPE.id(), Some(false))?)
                    || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GUTHIX_CAPE.id(), Some(false))?)
            {
                npcsay(cx, Some(player), Some(n), &["hello adventurer, have you made your choice?"]).await?;
                say(cx, Some(player), Some(n), &["i have"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "good, good .. i hope you chose well",
                        "you will have been rewarded with a magic cape",
                        "now i will give you a magic staff",
                        "these are all the weapons and armour you'll need here",
                    ],
                )
                .await?;
                player.message(cx, Some("the mage guardian gives you a magic staff"))?;
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ZAMORAK_CAPE.id(), Some(false))? {
                    give(cx, Some(player), ItemId::STAFF_OF_ZAMORAK.id(), 1)?;
                } else if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SARADOMIN_CAPE.id(), Some(false))? {
                    give(cx, Some(player), ItemId::STAFF_OF_SARADOMIN.id(), 1)?;
                } else if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GUTHIX_CAPE.id(), Some(false))? {
                    give(cx, Some(player), ItemId::STAFF_OF_GUTHIX.id(), 1)?;
                }
                player.get_cache(cx)?.set(cx, "mage_arena", 4)?;
            } else if player.get_cache(cx)?.has_key(cx, Some("mage_arena"))?
                && (player.get_cache(cx)?.get_int(cx, "mage_arena")? == 4)
            {
                say(cx, Some(player), Some(n), &["hello again"]).await?;
                npcsay(cx, Some(player), Some(n), &["hello adventurer, are you looking for another staff?"]).await?;
                let choice: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["what do you have to offer?", "no thanks", "tell me what you know about the charge spell?"],
                )
                .await?;
                if choice == 0 {
                    npcsay(cx, Some(player), Some(n), &["take a look"]).await?;
                    player.set_accessing_shop(cx, Some(self.shop.get()))?;
                    action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                } else if choice == 1 {
                    npcsay(cx, Some(player), Some(n), &["well, let me know if you need one"]).await?;
                } else if choice == 2 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "we believe the spells are gifts from the gods",
                            "the charge spell draws even more power from the cosmos",
                            "while wearing a matching cape and staff",
                            "it will double the damage caused by ...",
                            "battle mage spells for several minutes",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["good stuff"]).await?;
                }
            } else {
                npcsay(cx, Some(player), Some(n), &["hello adventurer, have you made your choice?"]).await?;
                say(cx, Some(player), Some(n), &["no, not yet."]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "once you're done come back to me...",
                        "...and i'll supply you with a mage staff ready for battle",
                    ],
                )
                .await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::CHAMBER_GUARDIAN.id());
    }
}
