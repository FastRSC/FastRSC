// Translated from fastrsc/content/plugins/authentic/misc/SalarinTheTwistedMageAI.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::chat_message::ChatMessage;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::triggers::spell_npc_trigger::SpellNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct SalarinTheTwistedMageAI {
    me: Weak<SalarinTheTwistedMageAI>,
}
impl SalarinTheTwistedMageAI {
    pub fn new(cx: &Cx) -> Result<Rc<SalarinTheTwistedMageAI>> {
        Ok(Rc::new_cyclic(|me| SalarinTheTwistedMageAI { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SalarinTheTwistedMageAI> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl SpellNpcTrigger for SalarinTheTwistedMageAI {
    fn block_spell_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::SALARIN_THE_TWISTED.id())
            && ((player.get_skills(cx)?.get_level(cx, skill::attack(cx)?.id(cx)?)? > 2)
                || (player.get_skills(cx)?.get_level(cx, skill::strength(cx)?.id(cx)?)? > 2)));
    }
    fn on_spell_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (n.get_id(cx)? == NpcId::SALARIN_THE_TWISTED.id())
                && ((player.get_skills(cx)?.get_level(cx, skill::attack(cx)?.id(cx)?)? > 2)
                    || (player.get_skills(cx)?.get_level(cx, skill::strength(cx)?.id(cx)?)? > 2))
            {
                if !player.within_range_entity_i32(cx, Some(n.into()), 5)? {
                    return Ok(());
                }
                n.get_update_flags(cx)?.set_chat_message(
                    cx,
                    Some(ChatMessage::new(cx, Some(n.into()), "Amshalaraz Nithcosh dimarilo", Some(player.into()))?),
                )?;
                delay_none(cx).await?;
                player.message(cx, Some("You suddenly feel much weaker"))?;
                let send_update: bool = player.get_client_limitations(cx)?.supports_skill_update(cx)?;
                player.get_skills(cx)?.set_level_i32_i32_bool(cx, skill::attack(cx)?.id(cx)?, 0, send_update)?;
                player.get_skills(cx)?.set_level_i32_i32_bool(cx, skill::strength(cx)?.id(cx)?, 0, send_update)?;
                if !send_update {
                    player.get_skills(cx)?.send_update_all(cx)?;
                }
            }
            Ok(())
        })
    }
}
/*
 * Player maging Salarin the twisted AI - Just to degenerate ATTACK AND STRENGTH if over 2 in said skill.
 */
