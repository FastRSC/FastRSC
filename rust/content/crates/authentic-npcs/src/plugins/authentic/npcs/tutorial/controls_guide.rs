// Translated from fastrsc/content/plugins/authentic/npcs/tutorial/ControlsGuide.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ControlsGuide {
    me: Weak<ControlsGuide>,
}
impl ControlsGuide {
    pub fn new(cx: &Cx) -> Result<Rc<ControlsGuide>> {
        Ok(Rc::new_cyclic(|me| ControlsGuide { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ControlsGuide> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for ControlsGuide {
    /// Tutorial island second room guide
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Hello I'm here to tell you more about the game's controls",
                    "Most of your options and character information",
                    "can be accesed by the menus in the top right corner of the screen",
                    "moving your mouse over the map icon",
                    "which is the second icon from the right",
                    "gives you a view of the area you are in",
                    "clicking on this map is an effective way of walking around",
                    "though if the route is blocked, for example by a closed door",
                    "then your character won't move",
                    "Also notice the compass on the map which may be of help to you",
                ],
            )
            .await?;
            say(cx, Some(player), Some(n), &["Thankyou for your help"]).await?;
            npcsay(cx, Some(player), Some(n), &["Now carry on to speak to the combat instructor"]).await?;
            if player.get_cache(cx)?.has_key(cx, Some("tutorial"))?
                && (player.get_cache(cx)?.get_int(cx, "tutorial")? < 15)
            {
                player.get_cache(cx)?.set(cx, "tutorial", 15)?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::CONTROLS_GUIDE.id());
    }
}
