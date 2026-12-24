// Translated from fastrsc/content/plugins/authentic/npcs/varrock/HeadChef.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::get_max_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct HeadChef {
    me: Weak<HeadChef>,
}
impl HeadChef {
    pub fn new(cx: &Cx) -> Result<Rc<HeadChef>> {
        Ok(Rc::new_cyclic(|me| HeadChef { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<HeadChef> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for HeadChef {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Hello welcome to the chef's guild",
                    "Only accomplished chefs and cooks are allowed in here",
                    "Feel free to use any of our facilities",
                ],
            )
            .await?;
            if nn(&config(cx)?)?.want_custom_quests(cx)?
                && (get_max_level(cx, Some(player), skill::cooking(cx)?.id(cx)?)? >= 99)
            {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Also for your skill level",
                        "i can offer you cape",
                        "to show all your skill of cooking",
                        "the cost is 99,000 coins",
                    ],
                )
                .await?;
                let choice2: i32 =
                    multi_player_npc_bool_strs(cx, player, Some(n), true, &["I'll buy one", "Not at the moment"])
                        .await?;
                if choice2 == 0 {
                    if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())? >= 99000 {
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 99000)?))?
                            > ((-1) as i64)
                        {
                            give(cx, Some(player), ItemId::COOKING_CAPE.id(), 1)?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["if you wear this cape while cooking", "you'll be able to cook much faster"],
                            )
                            .await?;
                        }
                    } else {
                        npcsay(cx, Some(player), Some(n), &["come back with the money anytime"]).await?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::HEAD_CHEF.id());
    }
}
