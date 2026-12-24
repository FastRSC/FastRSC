// Translated from fastrsc/content/plugins/authentic/npcs/varrock/Tramp.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::authentic::quests::free::shield_of_arrav::ShieldOfArrav;
use fastrsc_content_common::plugins::custom::minigames::a_lumbridge_carol::ALumbridgeCarol;

pub struct Tramp {
    me: Weak<Tramp>,
}
impl Tramp {
    pub fn new(cx: &Cx) -> Result<Rc<Tramp>> {
        Ok(Rc::new_cyclic(|me| Tramp { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Tramp> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Tramp {
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::TRAMP.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if nn(&config(cx)?)?.a_lumbridge_carol(cx)? && ALumbridgeCarol::in_party_room(cx, n)? {
                ALumbridgeCarol::party_dialogue(cx, player, n).await?;
                return Ok(());
            }
            npcsay(cx, Some(player), Some(n), &["Spare some change guv?"]).await?;
            let options: List<String> = List::new();
            options.add("Sorry I haven't got any".to_string());
            options.add("Go get a job".to_string());
            options.add("Ok here you go".to_string());
            options.add("Is there anything down this alleyway?".to_string());
            if nn(&config(cx)?)?.a_lumbridge_carol(cx)? {
                let stage: i32 = ALumbridgeCarol::get_stage(cx, player)?;
                if stage == ALumbridgeCarol::FIND_TRAMP {
                    options.add("I have a job offer for you".to_string());
                } else if stage == ALumbridgeCarol::GET_CLOTHES {
                    options.add("About the clothes...".to_string());
                }
            }
            let menu: i32 = multi(cx, player, Some(n), &options.to_array().to_vec()).await?;
            if menu == 0 {
                npcsay(cx, Some(player), Some(n), &["Thanks anyway"]).await?;
            } else if menu == 1 {
                npcsay(cx, Some(player), Some(n), &["You startin?"]).await?;
            } else if menu == 2 {
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::COINS.id())?))?;
                npcsay(cx, Some(player), Some(n), &["Thankyou, thats great"]).await?;
                let sub_menu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["No problem", "So don't I get some sort of quest hint or something now"],
                )
                .await?;
                if sub_menu == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["No that's not why I'm asking for money", "I just need to eat"],
                    )
                    .await?;
                }
            } else if menu == 3 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Yes, there is actually", "A notorious gang of thieves and hoodlums", "Called the blackarm gang"],
                )
                .await?;
                let sub_menu: i32 =
                    multi(cx, player, Some(n), &["Thanks for the warning", "Do you think they would let me join?"])
                        .await?;
                if sub_menu == 0 {
                    npcsay(cx, Some(player), Some(n), &["Don't worry about it"]).await?;
                } else if sub_menu == 1 {
                    if ShieldOfArrav::is_black_arm_gang(cx, player)? {
                        npcsay(cx, Some(player), Some(n), &["I was under the impression you were already a member"])
                            .await?;
                    } else if ShieldOfArrav::is_phoenix_gang(cx, player)? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "No",
                                "You're a collaborator with the phoenix gang",
                                "There's no way they'll let you join",
                            ],
                        )
                        .await?;
                        let phoen_menu: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "How did you know I was in the phoenix gang?",
                                "Any ideas how I could get in there then?",
                            ],
                        )
                        .await?;
                        if phoen_menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["I spend a lot of time on the streets", "And you hear those sorta things sometimes"],
                            )
                            .await?;
                        } else if phoen_menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Hmm I dunno",
                                    "Your best bet would probably be to get someone else",
                                    "Someone who isn't a member of the phoenix gang",
                                    "To Infiltrate the ranks of the black arm gang",
                                    "If you find someone",
                                    "Tell em to come to me first",
                                ],
                            )
                            .await?;
                            let find_menu: i32 = multi(cx, player, Some(n), &["Ok good plan", "Like who?"]).await?;
                            if find_menu == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "There's plenty of other adventurers about",
                                        "Besides yourself",
                                        "I'm sure if you asked one of them nicely",
                                        "They would help you",
                                    ],
                                )
                                .await?;
                            }
                        }
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "You never know",
                                "You'll find a lady down there called Katrine",
                                "Speak to her",
                                "But don't upset her, she's pretty dangerous",
                            ],
                        )
                        .await?;
                        player.get_cache(cx)?.store(cx, Some("spoken_tramp"), true)?;
                    }
                }
            } else if (menu == 4) && nn(&config(cx)?)?.a_lumbridge_carol(cx)? {
                ALumbridgeCarol::tramp_dialogue(cx, player, n).await?;
            }
            Ok(())
        })
    }
}
