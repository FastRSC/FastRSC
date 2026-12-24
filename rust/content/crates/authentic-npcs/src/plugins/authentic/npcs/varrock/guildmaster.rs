// Translated from fastrsc/content/plugins/authentic/npcs/varrock/Guildmaster.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Guildmaster {
    me: Weak<Guildmaster>,
}
impl Guildmaster {
    pub fn new(cx: &Cx) -> Result<Rc<Guildmaster>> {
        Ok(Rc::new_cyclic(|me| Guildmaster { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Guildmaster> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Guildmaster {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::GUILDMASTER.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let master_options: List<String> = List::new();
            master_options.add("What is this place?".to_string());
            let can_start_quest: bool =
                (player.get_config(cx)?.based_map_data(cx)? >= 23) && (player.get_client_version(cx)? >= 73);
            if can_start_quest {
                master_options.add("Do you know know where I could get a rune plate mail body?".to_string());
            }
            let final_master_options: Arr<Option<String>> = Arr::filled(master_options.size(), None)?;
            let mut option: i32 = 0;
            if final_master_options.len() > 1 {
                option = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &master_options.to_array_into(&final_master_options).to_vec(),
                )
                .await?; //do not send over
            }
            if option == 0 {
                say(cx, Some(player), Some(n), &["What is this place?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "This is the champions' guild",
                        "Only Adventurers who have proved themselves worthy",
                        "by  gaining influence from quests are allowed in here",
                        "As the number of quests in the world rises",
                        "So will the requirements to get in here",
                        "But so will the rewards",
                    ],
                )
                .await?;
            } else if (option == 1) && can_start_quest {
                say(cx, Some(player), Some(n), &["Do you know where I could get a rune plate mail body?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I have a friend called Oziach who lives by the cliffs",
                        "He has a supply of rune plate mail",
                        "He may sell you some if you're lucky, he can be a little strange sometimes though",
                    ],
                )
                .await?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)? == 0 {
                    player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER, 1)?;
                }
            }
            Ok(())
        })
    }
}
