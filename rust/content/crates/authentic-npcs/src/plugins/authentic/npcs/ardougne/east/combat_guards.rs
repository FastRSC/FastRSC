// Translated from fastrsc/content/plugins/authentic/npcs/ardougne/east/CombatGuards.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct CombatGuards {
    me: Weak<CombatGuards>,
}
impl CombatGuards {
    pub fn new(cx: &Cx) -> Result<Rc<CombatGuards>> {
        Ok(Rc::new_cyclic(|me| CombatGuards { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CombatGuards> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for CombatGuards {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(n.get_id(cx)?),
            &[Obj::from(NpcId::GUARD_TRAINING_CAMP_OGRE.id()), Obj::from(NpcId::GUARD_TRAINING_CAMP_DUMMY.id())],
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::GUARD_TRAINING_CAMP_DUMMY.id() {
                say(cx, Some(player), Some(n), &["hello"]).await?;
                npcsay(cx, Some(player), Some(n), &["hello soldier"]).await?;
                say(cx, Some(player), Some(n), &["i'm more of an adventurer really"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["in this day and age we're all soldiers", "no time to waste gassing - fight, fight, fight"],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::GUARD_TRAINING_CAMP_OGRE.id() {
                say(cx, Some(player), Some(n), &["hello"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "well hello brave warrior",
                        "these ogres have been terrorising the area",
                        "they've eaten four children last week alone",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["brutes"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["so we decided to use them for target practice", "a fair punishment"],
                )
                .await?;
                say(cx, Some(player), Some(n), &["indeed"]).await?;
            }
            Ok(())
        })
    }
}
