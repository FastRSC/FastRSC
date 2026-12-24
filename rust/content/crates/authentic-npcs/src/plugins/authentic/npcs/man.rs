// Translated from fastrsc/content/plugins/authentic/npcs/Man.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Man {
    me: Weak<Man>,
}
impl Man {
    pub fn new(cx: &Cx) -> Result<Rc<Man>> {
        Ok(Rc::new_cyclic(|me| Man { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Man> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Man {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        // Dialogue same between all Man, Farmer, Thief, Rogue, Alkharid Warrior
        return Ok(in_array_object_objects(
            cx,
            Obj::from(n.get_id(cx)?),
            &[
                Obj::from(NpcId::MAN.id()),
                Obj::from(NpcId::MAN_ALKHARID.id()),
                Obj::from(NpcId::MAN_ARDOUGNE.id()),
                Obj::from(NpcId::FARMER.id()),
                Obj::from(NpcId::FARMER_ARDOUGNE.id()),
                Obj::from(NpcId::THIEF.id()),
                Obj::from(NpcId::THIEF_BLANKET.id()),
                Obj::from(NpcId::HEAD_THIEF.id()),
                Obj::from(NpcId::ROGUE.id()),
                Obj::from(NpcId::ALKHARID_WARRIOR.id()),
            ],
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let selected: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 20)?;
            let auto_choose: bool = nn(&data_conversions::get_random(cx)?)?.next_boolean(cx)?;
            let mut menu_options: Arr<Option<String>>;
            say(cx, Some(player), Some(n), &["Hello", "How's it going?"]).await?;
            if selected == 0 {
                npcsay(cx, Some(player), Some(n), &["Get out of my way", "I'm in a hurry"]).await?;
            } else if selected == 1 {
                player.message(cx, Some("The man ignores you"))?;
            } else if selected == 2 {
                npcsay(cx, Some(player), Some(n), &["Not too bad"]).await?;
            } else if selected == 3 {
                npcsay(cx, Some(player), Some(n), &["Very well, thank you"]).await?;
            } else if selected == 4 {
                npcsay(cx, Some(player), Some(n), &["Have this flier"]).await?;
                give(cx, Some(player), ItemId::FLIER.id(), 1)?;
            } else if selected == 5 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I'm a little worried",
                        "I've heard there's lots of people going about,",
                        "killing citizens at random",
                    ],
                )
                .await?;
            } else if selected == 6 {
                npcsay(cx, Some(player), Some(n), &["I'm fine", "How are you?"]).await?;
                say(cx, Some(player), Some(n), &["Very well, thank you"]).await?;
            } else if selected == 7 {
                npcsay(cx, Some(player), Some(n), &["Hello"]).await?;
            } else if selected == 8 {
                npcsay(cx, Some(player), Some(n), &["Who are you?"]).await?;
                say(cx, Some(player), Some(n), &["I am a bold adventurer"]).await?;
                npcsay(cx, Some(player), Some(n), &["A very noble profession"]).await?;
            } else if selected == 9 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Not too bad", "I'm a little worried about the increase in Goblins these days"],
                )
                .await?;
                say(cx, Some(player), Some(n), &["Don't worry. I'll kill them"]).await?;
            } else if selected == 10 {
                npcsay(cx, Some(player), Some(n), &["Hello", "Nice weather we've been having"]).await?;
            } else if selected == 11 {
                npcsay(cx, Some(player), Some(n), &["No, I don't want to buy anything"]).await?;
            } else if selected == 12 {
                npcsay(cx, Some(player), Some(n), &["Do I know you?"]).await?;
                say(cx, Some(player), Some(n), &["No, I was just wondering if you had anything interesting to say"])
                    .await?;
            } else if selected == 13 {
                npcsay(cx, Some(player), Some(n), &["How can I help you?"]).await?;
                menu_options = arr![
                    Some("Do you wish to trade?".to_string()),
                    Some("I'm in search of a quest".to_string()),
                    Some("I'm in search of enemies to kill".to_string()),
                ];
                let mut option: i32 = 0;
                if auto_choose {
                    option = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, menu_options.len())?;
                } else {
                    option = multi_player_npc_bool_strs(cx, player, Some(n), false, &menu_options.to_vec()).await?;
                }
                if option == 0 {
                    say(cx, Some(player), Some(n), &["Do you wish to trade?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "No, I have nothing I wish to get rid of",
                            "If you want to do some trading,",
                            "there are plenty of shops and market stalls around though",
                        ],
                    )
                    .await?;
                } else if option == 1 {
                    say(cx, Some(player), Some(n), &["I'm in search of a quest"]).await?;
                    npcsay(cx, Some(player), Some(n), &["I'm sorry I can't help you there"]).await?;
                } else if option == 2 {
                    say(cx, Some(player), Some(n), &["I'm in search of enemies to kill"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["I've heard there are many fearsome creatures under the ground"],
                    )
                    .await?;
                }
            } else if selected == 14 {
                npcsay(cx, Some(player), Some(n), &["Are you asking for a fight?"]).await?;
                n.start_combat(cx, Some(player.into()))?;
            } else if selected == 15 {
                npcsay(cx, Some(player), Some(n), &["That is classified information"]).await?;
            } else if selected == 16 {
                npcsay(cx, Some(player), Some(n), &["No, I don't have any spare change"]).await?;
            } else if selected == 17 {
                npcsay(cx, Some(player), Some(n), &["None of your business"]).await?;
            } else if selected == 18 {
                npcsay(cx, Some(player), Some(n), &["I think we need a new king", "The one we've got isn't very good"])
                    .await?;
            } else if selected == 19 {
                npcsay(cx, Some(player), Some(n), &["Yo wassup!"]).await?;
            }
            Ok(())
        })
    }
}
