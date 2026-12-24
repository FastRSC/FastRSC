// Translated from fastrsc/content/plugins/authentic/npcs/ardougne/west/Citizens.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Citizens {
    me: Weak<Citizens>,
}
impl Citizens {
    pub fn new(cx: &Cx) -> Result<Rc<Citizens>> {
        Ok(Rc::new_cyclic(|me| Citizens { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Citizens> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Citizens {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut menu: i32 = 0;
            let mut citizen: Option<Npc> = None;
            match NpcId::get_by_id(cx, npc.get_id(cx)?)? {
                NpcId::CITIZEN_TIRED => {
                    say(cx, Some(player), Some(npc), &["good day"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["We don't have good days here anymore", "Curse King Tyras"])
                        .await?;
                    menu = multi(
                        cx,
                        player,
                        Some(npc),
                        &["Oh ok bad day then", "Why what has he done?", "I'm looking for a woman called Elena"],
                    )
                    .await?;
                    if menu == 0 {
                        // just makes reply of player
                    } else if menu == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "His army curses are city with this plague",
                                "Then wanders off again",
                                "leaving us to clear up the pieces",
                            ],
                        )
                        .await?;
                    } else if menu == 2 {
                        npcsay(cx, Some(player), Some(npc), &["Not heard of her"]).await?;
                    }
                }
                NpcId::CITIZEN_FRIGHTENED => {
                    say(cx, Some(player), Some(npc), &["good day"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["an outsider!", "Can you get me out of this hell hole?"])
                        .await?;
                    say(cx, Some(player), Some(npc), &["Sorry that is not what I am here to do"]).await?;
                }
                NpcId::CITIZEN_FRUSTRATED => {
                    say(cx, Some(player), Some(npc), &["Hello how's it going"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Bah Those mourners they're meant to be helping us",
                            "but I think they're doing more harm here than good",
                            "They won't even let me send a letter out to my family",
                        ],
                    )
                    .await?;
                    menu = multi(
                        cx,
                        player,
                        Some(npc),
                        &["Have you seen a lady called Elena around here?", "You should stand up to them more"],
                    )
                    .await?;
                    if menu == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Yes I've seen her",
                                "Very helpful person",
                                "Not for the last few days though",
                                "I thought maybe she'd gone home",
                            ],
                        )
                        .await?;
                    } else if menu == 1 {
                        npcsay(cx, Some(player), Some(npc), &["Oh I'm not one to cause a fuss"]).await?;
                    }
                }
                NpcId::CITIZEN_ANGRY => {
                    say(cx, Some(player), Some(npc), &["Hello there"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["Go away", "People from the outside shut us in like animals", "I have nothing to say to you"],
                    )
                    .await?;
                }
                NpcId::CITIZEN_DISILLUSIONED => {
                    say(cx, Some(player), Some(npc), &["Hello, how's it going?"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["Life is tough"]).await?;
                    menu = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "Yes living in a plague city must be hard",
                            "I'm sorry to hear that",
                            "I'm looking for a lady called Elena",
                        ],
                    )
                    .await?;
                    if menu == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Plague?",
                                "pah that's no excuse for the treatment we've received",
                                "Its obvious pretty quickly if someone has the plague",
                                "I'm thinking about making a break for it",
                                "I'm perfectly healthy",
                                "Not gonna infect anyone",
                            ],
                        )
                        .await?;
                    } else if menu == 1 {
                        npcsay(cx, Some(player), Some(npc), &["Well aint much either you or me can do about it"])
                            .await?;
                    } else if menu == 2 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "I've not heard of her",
                                "Old Jethick knows lots of people",
                                "Maybe he'll no where you can find her",
                            ],
                        )
                        .await?;
                    }
                }
                NpcId::RECRUITER => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Citizens of West Ardougne",
                            "who will join the Royal army of Ardougne?",
                            "It is a very noble cause",
                            "Fight alongside king Tyras",
                            "Crusading in the darklands of the west",
                        ],
                    )
                    .await?;
                    let mut treason: bool = false;
                    // if no citizens found nearby doesn't get to say
                    citizen = ifnearvisnpc(cx, Some(player), NpcId::CITIZEN_TIRED.id(), 10)?;
                    if citizen.is_some() {
                        npcsay(cx, Some(player), citizen, &["Go away - we don't support your army"]).await?;
                        treason = true;
                    }
                    citizen = ifnearvisnpc(cx, Some(player), NpcId::CITIZEN_FRUSTRATED.id(), 10)?;
                    if citizen.is_some() {
                        npcsay(cx, Some(player), citizen, &["Plaguebringer!"]).await?;
                        treason = true;
                    }
                    citizen = ifnearvisnpc(cx, Some(player), NpcId::CITIZEN_ANGRY.id(), 10)?;
                    if citizen.is_some() {
                        npcsay(cx, Some(player), citizen, &["King Tyras is scum"]).await?;
                        treason = true;
                    }
                    // unknown if all 3 citizens in scene weren't found if the line below would have been said
                    if treason {
                        npcsay(cx, Some(player), Some(npc), &["Tyras will be informed of these words of treason"])
                            .await?;
                        delay_none(cx).await?;
                        mes(cx, &["Someone throws a tomato at the recruiter"])?;
                        delay(cx, 3).await?;
                        player.get_world(cx)?.register_item(
                            cx,
                            GroundItem::new(
                                cx,
                                player.get_world(cx)?,
                                ItemId::TOMATO.id(),
                                data_conversions::random(cx, npc.get_x(cx)? - 1, npc.get_x(cx)? + 1)?,
                                data_conversions::random(cx, npc.get_y(cx)? - 1, npc.get_y(cx)? + 1)?,
                                1,
                                Some(player),
                            )?,
                        )?;
                    }
                }
                _ => {}
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(n.get_id(cx)?),
            &[
                Obj::from(NpcId::CITIZEN_TIRED.id()),
                Obj::from(NpcId::CITIZEN_FRIGHTENED.id()),
                Obj::from(NpcId::CITIZEN_FRUSTRATED.id()),
                Obj::from(NpcId::CITIZEN_ANGRY.id()),
                Obj::from(NpcId::CITIZEN_DISILLUSIONED.id()),
                Obj::from(NpcId::RECRUITER.id()),
            ],
        )?);
    }
}
