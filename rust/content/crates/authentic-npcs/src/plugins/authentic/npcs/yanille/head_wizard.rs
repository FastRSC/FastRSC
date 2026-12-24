// Translated from fastrsc/content/plugins/authentic/npcs/yanille/HeadWizard.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct HeadWizard {
    me: Weak<HeadWizard>,
}
impl HeadWizard {
    pub fn new(cx: &Cx) -> Result<Rc<HeadWizard>> {
        Ok(Rc::new_cyclic(|me| HeadWizard { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<HeadWizard> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for HeadWizard {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if nn(&config(cx)?)?.want_missing_guild_greetings(cx)? && (n.get_id(cx)? == NpcId::HEAD_WIZARD.id()) {
                if get_current_level(cx, Some(player), skill::magic(cx)?.id(cx)?)? < 66 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Hello, you need a magic level of 66 to get in here",
                            "The magical energy in here is unsafe for those below that level",
                        ],
                    )
                    .await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Hello welcome to the wizard's guild",
                            "Only accomplished wizards are allowed in here",
                            "Feel free to use any of our facilities",
                        ],
                    )
                    .await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(
            player.get_config(cx)?.want_missing_guild_greetings(cx)? && (n.get_id(cx)? == NpcId::HEAD_WIZARD.id())
        );
    }
}
