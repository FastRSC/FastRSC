// Translated from fastrsc/content/plugins/authentic/npcs/grandtree/Brimstail.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::say_player_str;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Brimstail {
    me: Weak<Brimstail>,
}
impl Brimstail {
    pub fn new(cx: &Cx) -> Result<Rc<Brimstail>> {
        Ok(Rc::new_cyclic(|me| Brimstail { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Brimstail> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for Brimstail {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == 667);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("you enter the cave"))?;
            delay(cx, 3).await?;
            player.message(cx, Some("it leads to a ladder"))?;
            delay(cx, 3).await?;
            player.message(cx, Some("you climb down"))?;
            player.teleport_i32_i32_bool(cx, 730, 3334, false)?;
            Ok(())
        })
    }
}
impl TalkNpcTrigger for Brimstail {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BRIMSTAIL.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            say_player_str(cx, player, "Hello").await?;
            delay(cx, 3).await?;
            player.message(cx, Some("The gnome is chanting"))?;
            delay(cx, 3).await?;
            player.message(cx, Some("he does not respond"))?;
            Ok(())
        })
    }
}
