// Translated from fastrsc/content/plugins/custom/npcs/RobinBanks.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct RobinBanks {
    me: Weak<RobinBanks>,
}
impl RobinBanks {
    pub fn new(cx: &Cx) -> Result<Rc<RobinBanks>> {
        Ok(Rc::new_cyclic(|me| RobinBanks { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<RobinBanks> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for RobinBanks {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if get_max_level(cx, Some(player), skill::thieving(cx)?.id(cx)?)? >= 99 {
                if nn(&config(cx)?)?.want_custom_quests(cx)? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "think you've mastered thieving?",
                            "you know nothing",
                            "but i never avoid a chance to get more coin",
                            "hand over 99,000 and you can have this cape",
                        ],
                    )
                    .await?;
                    let choice2: i32 =
                        multi_player_npc_bool_strs(cx, player, Some(n), true, &["I'll buy one", "Not at the moment"])
                            .await?;
                    if choice2 == 0 {
                        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())?
                            >= 99000
                        {
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 99000)?))?
                                > ((-1) as i64)
                            {
                                give(cx, Some(player), ItemId::THIEVING_CAPE.id(), 1)?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "wearing this cape makes you more nimble",
                                        "your victims won't feel your attempts as often",
                                        "now get lost",
                                    ],
                                )
                                .await?;
                            }
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["i won't sell it for less", "you call yourself a thief?"],
                            )
                            .await?;
                        }
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["if you know what's good for you", "you'll remove yourself from this place"],
                        )
                        .await?;
                    }
                }
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["if you know what's good for you", "you'll remove yourself from this place"],
                )
                .await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::ROBIN_BANKS.id());
    }
}
