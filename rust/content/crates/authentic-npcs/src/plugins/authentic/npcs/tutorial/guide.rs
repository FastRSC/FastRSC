// Translated from fastrsc/content/plugins/authentic/npcs/tutorial/Guide.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Guide {
    me: Weak<Guide>,
}
impl Guide {
    pub fn new(cx: &Cx) -> Result<Rc<Guide>> {
        Ok(Rc::new_cyclic(|me| Guide { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Guide> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Guide {
    /// Tutorial island guide first room
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Welcome to the world of runescape", "My job is to help newcomers find their feet here"],
            )
            .await?;
            say(cx, Some(player), Some(n), &["Ah good, let's get started"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "when speaking to characters such as myself",
                    "Sometimes options will appear in the top left corner of the screen",
                    "left click on one of them to continue the conversation",
                ],
            )
            .await?;
            let menu: i32 =
                multi(cx, player, Some(n), &["So what else can you tell me?", "What other controls do I have?"])
                    .await?;
            if menu != (-1) {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I suggest you go through the  door now",
                        "There are several guides and advisors on the island",
                        "Speak to them",
                        "They will teach you about the various aspects of the game",
                    ],
                )
                .await?;
                action_sender::send_box(
                    cx,
                    Some(player),
                    "Use the quest history tab at the bottom of the screen to reread things said to you by ingame characters",
                    false,
                )?;
                if (!player.get_cache(cx)?.has_key(cx, Some("tutorial"))?)
                    || (player.get_cache(cx)?.get_int(cx, "tutorial")? < 10)
                {
                    player.get_cache(cx)?.set(cx, "tutorial", 10)?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::GUIDE_STARTING.id());
    }
}
