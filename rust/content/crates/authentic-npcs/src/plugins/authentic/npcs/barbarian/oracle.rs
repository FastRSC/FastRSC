// Translated from fastrsc/content/plugins/authentic/npcs/barbarian/Oracle.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Oracle {
    me: Weak<Oracle>,
}
impl Oracle {
    pub fn new(cx: &Cx) -> Result<Rc<Oracle>> {
        Ok(Rc::new_cyclic(|me| Oracle { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Oracle> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn random_response(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let rand: i32 = data_conversions::random(cx, 0, 7)?;
        match rand {
            0 => {
                npcsay(cx, Some(player), Some(n), &["You must search from within to find your true destiny"]).await?;
            }
            1 => {
                npcsay(cx, Some(player), Some(n), &["No crisps at the party"]).await?;
            }
            2 => {
                npcsay(cx, Some(player), Some(n), &["It is cunning, almost foxlike"]).await?;
            }
            3 => {
                npcsay(cx, Some(player), Some(n), &["Is it waking up time, I'm not quite sure"]).await?;
            }
            4 => {
                npcsay(cx, Some(player), Some(n), &["When in Asgarnia do as the Asgarnians do"]).await?;
            }
            5 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["The light at the end of the tunnel is the demon infested lava pit"],
                )
                .await?;
            }
            6 => {
                npcsay(cx, Some(player), Some(n), &["Watch out for cabbages they are green and leafy"]).await?;
            }
            7 => {
                npcsay(cx, Some(player), Some(n), &["Too many cooks spoil the anchovie pizza"]).await?;
            }
            _ => {}
        }
        Ok(())
    }
}
impl TalkNpcTrigger for Oracle {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let options: List<String> = List::new();
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)? == 2 {
                options.add("I seek a piece of the map of the isle of Crondor".to_string());
            } else {
                // We do not proceed with conversation menu.
                say(cx, Some(player), Some(n), &["Can you impart your wise knowledge to me oh oracle?"]).await?;
                self.random_response(cx, player, n).await?;
                return Ok(());
            }
            options.add("Can you impart your wise knowledge to me oh oracle".to_string());
            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
            let option: i32 =
                multi_player_npc_bool_strs(cx, player, Some(n), false, &options.to_array_into(&final_options).to_vec())
                    .await?; //do not send over
            if option == 0 {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)? == 2 {
                    say(cx, Some(player), Some(n), &["I seek a piece of the map of the isle of Crandor"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "The map's behind a door below",
                            "But entering is rather tough",
                            "And this is what you need to know",
                            "You must hold the following stuff",
                            "First a drink used by the mage",
                            "Next some worm string, changed to sheet",
                            "Then a small crustacean cage",
                            "Last a bowl that's not seen heat",
                        ],
                    )
                    .await?;
                } else {
                    say(cx, Some(player), Some(n), &["Can you impart your wise knowledge to me oh oracle?"]).await?;
                    self.random_response(cx, player, n).await?;
                }
            } else if option == 1 {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)? == 2 {
                    say(cx, Some(player), Some(n), &["Can you impart your wise knowledge to me oh oracle?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["You must search from within to find your true destiny"])
                        .await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::ORACLE.id());
    }
}
