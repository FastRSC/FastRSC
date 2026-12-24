// Translated from fastrsc/content/plugins/authentic/npcs/MonkHealer.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::get_max_level;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct MonkHealer {
    me: Weak<MonkHealer>,
}
impl MonkHealer {
    pub fn new(cx: &Cx) -> Result<Rc<MonkHealer>> {
        Ok(Rc::new_cyclic(|me| MonkHealer { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MonkHealer> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for MonkHealer {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Greetings traveller"]).await?;
            let option: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["Can you heal me? I'm injured", "Isn't this place built a bit out the way?"],
            )
            .await?;
            //do not send over
            if option == 0 {
                say(cx, Some(player), Some(n), &["Can you heal me?", "I'm injured"]).await?;
                npcsay(cx, Some(player), Some(n), &["Ok"]).await?;
                mes(cx, &["The monk places his hands on your head"])?;
                delay(cx, 3).await?;
                mes(cx, &["You feel a little better"])?;
                delay(cx, 3).await?;
                let mut new_hp: i32 = get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? + 5;
                let send_update: bool = player.get_client_limitations(cx)?.supports_skill_update(cx)?;
                if new_hp > get_max_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? {
                    new_hp = get_max_level(cx, Some(player), skill::hits(cx)?.id(cx)?)?;
                }
                player.get_skills(cx)?.set_level_i32_i32_bool(cx, skill::hits(cx)?.id(cx)?, new_hp, send_update)?;
                if !send_update {
                    player.get_skills(cx)?.send_update_all(cx)?;
                }
            } else if option == 1 {
                say(cx, Some(player), Some(n), &["Isn't this place built a bit out the way?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "We like it that way",
                        "We get disturbed less",
                        "We still get rather a large amount of travellers",
                        "looking for sanctuary and healing here as it is",
                    ],
                )
                .await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::MONK.id()) || (n.get_id(cx)? == NpcId::ABBOT_LANGLEY.id()));
    }
}
