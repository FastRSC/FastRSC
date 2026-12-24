// Translated from fastrsc/content/plugins/custom/npcs/ScotRuth.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ScotRuth {
    me: Weak<ScotRuth>,
}
impl ScotRuth {
    pub fn new(cx: &Cx) -> Result<Rc<ScotRuth>> {
        Ok(Rc::new_cyclic(|me| ScotRuth { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ScotRuth> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for ScotRuth {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_cache(cx)?.has_key(cx, Some("scotruth_to_chaos_altar"))? {
                player.message(cx, Some("Thanks for yer business. The tunnel's just over there"))?;
            } else {
                let tick: i32 = nn(&config(cx)?)?.game_tick(cx)?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        Some(format!("Hey, {}!", player.get_username(cx)?)),
                        Some("You like savin' time? I can help".to_string()),
                        Some("Took me a while, but I just finished this here tunnel".to_string()),
                        Some("If yer lookin to reach the chaos altar, there's no better way".to_string()),
                        Some("For a small 200,000gp investment, I'll let ye use it forever".to_string()),
                        Some("What do ya say? Do we have a deal?".to_string()),
                    ],
                )
                .await?;
                let choice: i32 = multi(cx, player, Some(n), &["Yes", "No, 200,000gp is a rip-off"]).await?;
                if choice == 0 {
                    if ifheld(cx, player, ItemId::COINS.id(), 200000)? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Excellent. Keep in mind ye'll appear in the deep wilderness",
                                "and ye can't use this tunnel te come back",
                            ],
                        )
                        .await?;
                        // The coins may be gone by the end of the line, a deliberate deviation (design §2, U182).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 200000)?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        player.get_cache(cx)?.store(cx, Some("scotruth_to_chaos_altar"), true)?;
                    } else {
                        npcsay(cx, Some(player), Some(n), &["Come back with the money and you've a deal, lad"]).await?;
                    }
                } else if choice == 1 {
                    npcsay(cx, Some(player), Some(n), &["Suit yerself."]).await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::SCOTRUTH.id());
    }
}
