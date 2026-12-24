// Translated from fastrsc/content/plugins/authentic/npcs/rimmington/MasterCrafter.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_max_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct MasterCrafter {
    me: Weak<MasterCrafter>,
}
impl MasterCrafter {
    pub fn new(cx: &Cx) -> Result<Rc<MasterCrafter>> {
        Ok(Rc::new_cyclic(|me| MasterCrafter { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MasterCrafter> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for MasterCrafter {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::MASTER_CRAFTER.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Hello welcome to the Crafter's guild",
                        "Accomplished crafters from all over the land come here",
                        "All to use our top notch workshops",
                    ],
                )
                .await?;
                if nn(&config(cx)?)?.want_custom_sprites(cx)?
                    && (get_max_level(cx, Some(player), skill::crafting(cx)?.id(cx)?)? >= 99)
                {
                    if multi(
                        cx,
                        player,
                        Some(n),
                        &["That's a nice cape you've got on there", "Thank you. Have a nice day"],
                    )
                    .await?
                        == 0
                    {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Ah yes",
                                "This cape is only granted to those who have mastered Crafting",
                                "I see that you too are a master craftworker",
                                "Would you like to buy a Crafting cape for 99,000 coins?",
                            ],
                        )
                        .await?;
                        if multi(cx, player, Some(n), &["Yes please", "No thank you"]).await? == 0 {
                            if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())?
                                >= 99000
                            {
                                mes(cx, &["The Master Crafter takes your coins"])?;
                                delay(cx, 3).await?;
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 99000)?))?
                                    > ((-1) as i64)
                                {
                                    mes(cx, &["And hands you a Crafting cape"])?;
                                    delay(cx, 3).await?;
                                    give(cx, Some(player), ItemId::CRAFTING_CAPE.id(), 1)?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "There you are",
                                            "This cape will allow you to teleport to this guild as much as you like",
                                            "You can also wear this cape instead of an apron to gain entry",
                                        ],
                                    )
                                    .await?;
                                }
                            } else {
                                npcsay(cx, Some(player), Some(n), &["Sorry, you don't have enough coins"]).await?;
                            }
                        }
                    }
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::MASTER_CRAFTER.id());
    }
}
