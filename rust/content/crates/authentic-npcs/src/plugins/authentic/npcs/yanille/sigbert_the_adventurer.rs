// Translated from fastrsc/content/plugins/authentic/npcs/yanille/SigbertTheAdventurer.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::combat_odyssey::CombatOdyssey;

pub struct SigbertTheAdventurer {
    me: Weak<SigbertTheAdventurer>,
}
impl SigbertTheAdventurer {
    pub fn new(cx: &Cx) -> Result<Rc<SigbertTheAdventurer>> {
        Ok(Rc::new_cyclic(|me| SigbertTheAdventurer { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SigbertTheAdventurer> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for SigbertTheAdventurer {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::SIGBERT_THE_ADVENTURER.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::SIGBERT_THE_ADVENTURER.id() {
                if (nn(&config(cx)?)?.want_combat_odyssey(cx)? && (CombatOdyssey::get_current_tier(cx, player)? == 7))
                    && CombatOdyssey::is_tier_completed(cx, player)?
                {
                    if CombatOdyssey::biggum_missing(cx).await? {
                        return Ok(());
                    }
                    let new_tier: i32 = 8;
                    CombatOdyssey::assign_new_tier(cx, player, new_tier)?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "You're doing the combat odyssey I assume",
                            "Well you've made it this far, i guess you have a chance",
                            "You now have to kill",
                        ],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &nn(&nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?.get_tier(cx, new_tier)?)?
                            .get_tasks_and_counts(cx)?
                            .to_vec(),
                    )
                    .await?;
                    npcsay(cx, Some(player), Some(n), &["Go see Achetties when you're done"]).await?;
                    return Ok(());
                }
                npcsay(cx, Some(player), Some(n), &["I'd be very careful going up there friend"]).await?;
                let menu: i32 =
                    multi(cx, player, Some(n), &["Why what's up there?", "Fear not I am very strong"]).await?;
                if menu == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Salarin the twisted",
                            "One of Kanadarin's most dangerous chaos druids",
                            "I tried to take him on and then suddenly felt immensly week",
                            "I here he's susceptable to attacks from the mind",
                            "However I have no idea what that means",
                            "So it's not much help to me",
                        ],
                    )
                    .await?;
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &["You might find you are not so strong shortly"]).await?;
                }
            }
            Ok(())
        })
    }
}
