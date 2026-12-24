// Translated from fastrsc/content/plugins/authentic/quests/members/TempleOfIkov.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc_player_i32_i32s;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::player_range_npc_trigger::PlayerRangeNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_npc_trigger::SpellNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct TempleOfIkov {
    me: Weak<TempleOfIkov>,
}
impl TempleOfIkov {
    /// Quest Objects
    pub const STAIR_DOWN: i32 = 370;
    pub const STAIR_UP: i32 = 369;
    pub const LEVER: i32 = 361;
    pub const LEVER_BRACKET: i32 = 367;
    pub const COMPLETE_LEVER: i32 = 368;
    pub fn new(cx: &Cx) -> Result<Rc<TempleOfIkov>> {
        Ok(Rc::new_cyclic(|me| TempleOfIkov { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<TempleOfIkov> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn lucien_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if n.get_id(cx)? == NpcId::LUCIEN.id() {
            if c_id == (-1) {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        npcsay(cx, Some(player), Some(n), &["I come here seeking a hero who can help me"]).await?;
                        let menu: i32 =
                            multi(cx, player, Some(n), &["I am a hero", "Yep lots of heroes about here"]).await?;
                        if menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I need someone who can enter the tunnels under the deserted temple of Ikov",
                                    "Near Hemenster, to the north of here",
                                    "Kill the fire warrior of Lesarkus",
                                    "And retrieve the staff of Armardyl",
                                ],
                            )
                            .await?;
                            let new_menu: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &[
                                    "Why can't you do it yourself?",
                                    "That sounds like fun",
                                    "That sounds too dangerous for me",
                                    "How much will you pay me?",
                                ],
                            )
                            .await?;
                            //do not send over
                            if new_menu == 0 {
                                say(cx, Some(player), Some(n), &["Why can't you do that yourself?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "The guardians of the staff of Armardyl fear me",
                                        "They know my kind is powerful",
                                        "So they have set up magical wards against are race",
                                    ],
                                )
                                .await?;
                                let new_menu2: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    Some(n),
                                    false,
                                    &[
                                        "How much will you pay me?",
                                        "That sounds like fun",
                                        "Who are your kind?",
                                        "That sounds too dangerous for me",
                                    ],
                                )
                                .await?;
                                //do not send over
                                if new_menu2 == 0 {
                                    say(cx, Some(player), Some(n), &["How much will you pay me"]).await?;
                                    Box::pin(self.lucien_dialogue(cx, player, n, Lucien::PAYME)).await?;
                                } else if new_menu2 == 1 {
                                    say(cx, Some(player), Some(n), &["That sounds like fun"]).await?;
                                    Box::pin(self.lucien_dialogue(cx, player, n, Lucien::SOUNDSFUN)).await?;
                                } else if new_menu2 == 2 {
                                    say(cx, Some(player), Some(n), &["Who are your kind?"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "An ancient and powerful race",
                                            "Back in the second age we held great influence in this world",
                                            "There are few of us left now",
                                        ],
                                    )
                                    .await?;
                                } else if new_menu2 == 3 {
                                    say(cx, Some(player), Some(n), &["That sounds too dangerous for me"]).await?;
                                    npcsay(cx, Some(player), Some(n), &["Fortune favours the bold"]).await?;
                                }
                            } else if new_menu == 1 {
                                say(cx, Some(player), Some(n), &["That sounds like fun"]).await?;
                                Box::pin(self.lucien_dialogue(cx, player, n, Lucien::SOUNDSFUN)).await?;
                            } else if new_menu == 2 {
                                say(cx, Some(player), Some(n), &["That sounds too dangerous for me"]).await?;
                                npcsay(cx, Some(player), Some(n), &["Fortune favours the bold"]).await?;
                            } else if new_menu == 3 {
                                say(cx, Some(player), Some(n), &["How much will you pay me"]).await?;
                                Box::pin(self.lucien_dialogue(cx, player, n, Lucien::PAYME)).await?;
                            }
                        }
                    }
                    1 | 2 | -1 | -2 => {
                        npcsay(cx, Some(player), Some(n), &["I thought I told you not to meet me here again"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PENDANT_OF_LUCIEN.id(), None)? {
                            say(cx, Some(player), Some(n), &["Yes you did, sorry"]).await?;
                        } else {
                            let lost_amulet_menu: i32 =
                                multi(cx, player, Some(n), &["I lost that pendant you gave me", "Yes you did sorry"])
                                    .await?;
                            if lost_amulet_menu == 0 {
                                npcsay(cx, Some(player), Some(n), &["Hmm", "Imbecile"]).await?;
                                player.message(cx, Some("Lucien gives you another pendant"))?;
                                give(cx, Some(player), ItemId::PENDANT_OF_LUCIEN.id(), 1)?;
                            }
                        }
                    }
                    _ => {}
                }
            }
            match c_id {
                Lucien::SOUNDSFUN => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well it's not that easy",
                            "The fire warrior can only be killed with a weapon of ice",
                            "And there are many other traps and hazards in those tunnels",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Well I am brave I shall give it a go"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Take this pendant you will need it to get through the chamber of fear"],
                    )
                    .await?;
                    give(cx, Some(player), ItemId::PENDANT_OF_LUCIEN.id(), 1)?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "It is not safe for me to linger here much longer",
                            "When you have done meet me in the forest north of Varrock",
                            "I have a small holding up there",
                        ],
                    )
                    .await?;
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                }
                Lucien::PAYME => {
                    npcsay(cx, Some(player), Some(n), &["Ah the mercenary type I see"]).await?;
                    say(cx, Some(player), Some(n), &["It's a living"]).await?;
                    npcsay(cx, Some(player), Some(n), &["I shall adequately reward you", "With both money and power"])
                        .await?;
                    say(cx, Some(player), Some(n), &["Sounds rather too vague for me"]).await?;
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub async fn winelda_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if n.get_id(cx)? == NpcId::WINELDA.id() {
            if c_id == (-1) {
                if ifheld(cx, player, ItemId::LIMPWURT_ROOT.id(), 20)? {
                    say(cx, Some(player), Some(n), &["I have the 20 limpwurt roots, now transport me please"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Oh marverlous", "Brace yourself then"]).await?;
                    // The roots may be gone by the end of the talk, and are taken whole or not at all, a deliberate deviation (design §2, U182).
                    if !ifheld(cx, player, ItemId::LIMPWURT_ROOT.id(), 20)? {
                        return Ok(());
                    }
                    for i in 0..20 {
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::LIMPWURT_ROOT.id())?))?;
                    }
                    player.teleport(cx, 557, 3290)?;
                    delay_none(cx).await?;
                    action_sender::send_tele_bubble(cx, Some(player), player.get_x(cx)?, player.get_y(cx)?, false)?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Hehe in a bit of a pickle are we?", "Want to be getting over the nasty lava stream do we?"],
                    )
                    .await?;
                    let menu: i32 = multi(cx, player, Some(n), &["Not really, no", "Yes we do", "Yes I do"]).await?;
                    if menu == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Hehe ye'll come back later", "They always come back later"],
                        )
                        .await?;
                    } else if menu == 1 {
                        Box::pin(self.winelda_dialogue(cx, player, n, Winelda::YES)).await?;
                    } else if menu == 2 {
                        Box::pin(self.winelda_dialogue(cx, player, n, Winelda::YES)).await?;
                    }
                }
            }
            match c_id {
                Winelda::YES => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well keep it under your helmet",
                            "But I'm knowing some useful magic tricks",
                            "I could get you over there easy as that",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Okay get me over there"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Okay brace yourself",
                            "Actually no no",
                            "Why should I do it for free",
                            "Bring me a bite to eat and I'll be a touch more helpful",
                            "How about some nice tasty limpwurt roots to chew on",
                            "Yes yes that's good, bring me 20 limpwurt roots and over you go",
                        ],
                    )
                    .await?;
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub async fn guardian_dialogue(&self, cx: &Cx, player: Player, n: Option<Npc>, c_id: i32) -> Result<()> {
        if (nn(&n)?.get_id(cx)? == NpcId::GUARDIAN_OF_ARMADYL_FEMALE.id())
            || (nn(&n)?.get_id(cx)? == NpcId::GUARDIAN_OF_ARMADYL_MALE.id())
        {
            if c_id == (-1) {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    1 => {
                        if player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::PENDANT_OF_LUCIEN.id())?
                            && (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::STAFF_OF_ARMADYL.id(),
                                Some(false),
                            )?)
                        {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &["Ahh tis a foul agent of Lucien", "Get ye from our master's house"],
                            )
                            .await?;
                            if n.is_some() {
                                nn(&n)?.start_combat(cx, Some(player.into()))?;
                            }
                            return Ok(());
                        }
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::STAFF_OF_ARMADYL.id(),
                            Some(false),
                        )? {
                            npcsay(cx, Some(player), n, &["Stop", "You cannot take the staff of Armadyl"]).await?;
                            nn(&n)?.set_chasing(cx, Some(player))?;
                            return Ok(());
                        }
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "Thou dost venture deep in the tunnels",
                                "It has been many a year since someone has passed thus far",
                            ],
                        )
                        .await?;
                        let menu: i32 = multi(
                            cx,
                            player,
                            n,
                            &["I seek the staff of Armadyl", "Out of my way fool", "Who are you?"],
                        )
                        .await?;
                        if menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "We guard that here",
                                    "As did our fathers",
                                    "And our father's fathers",
                                    "Why dost thou seeketh it?",
                                ],
                            )
                            .await?;
                            let seek_menu: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                n,
                                false,
                                &[
                                    "A guy named Lucien is paying me",
                                    "Just give it to me",
                                    "I am a collector of rare and powerful artifacts",
                                ],
                            )
                            .await?;
                            //do not send over
                            if seek_menu == 0 {
                                say(cx, Some(player), n, &["A guy named Lucien is paying me"]).await?;
                                Box::pin(self.guardian_dialogue(cx, player, n, Guardian::WORKINGFORLUCIEN)).await?;
                            } else if seek_menu == 1 {
                                say(cx, Some(player), n, &["Just give it to me"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    n,
                                    &["The staff is a sacred object", "Not to be given away to anyone who asks"],
                                )
                                .await?;
                            } else if seek_menu == 2 {
                                say(cx, Some(player), n, &["I am a collector of rare and powerful objects"]).await?;
                                npcsay(cx, Some(player), n, &["The staff is not yours to collect"]).await?;
                            }
                        } else if menu == 1 {
                            npcsay(cx, Some(player), n, &["I may be a fool, but I will not step aside"]).await?;
                            let fool_menu: i32 = multi(
                                cx,
                                player,
                                n,
                                &["Why not?", "Then I must strike you down", "Then I guess I will turn back"],
                            )
                            .await?;
                            if fool_menu == 0 {
                                npcsay(cx, Some(player), n, &["Only members of our order are allowed further"]).await?;
                            } else if fool_menu == 1 {
                                nn(&n)?.start_combat(cx, Some(player.into()))?;
                            }
                        } else if menu == 2 {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "I am a guardian of Armadyl",
                                    "We have kept this place safe and holy",
                                    "For many generations",
                                    "Many evil souls would like to get their hands on what lies here",
                                    "Especially the Mahjarrat",
                                ],
                            )
                            .await?;
                            let who_menu: i32 = multi(
                                cx,
                                player,
                                n,
                                &["What is an Armadyl?", "Who are the Mahjarrat?", "Wow you must be old"],
                            )
                            .await?;
                            if who_menu == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    n,
                                    &[
                                        "Armadyl is our God",
                                        "We are his servants",
                                        "Who have the honour to stay here",
                                        "And guard his artifacts",
                                        "Till he needs them to smite his enemies",
                                    ],
                                )
                                .await?;
                                let bla: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    n,
                                    false,
                                    &["Ok that's nice to know", "Someone told me there were only three gods"],
                                )
                                .await?;
                                //do not send over
                                if bla == 0 {
                                    say(cx, Some(player), n, &["I am a collector of rare and powerful objects"])
                                        .await?;
                                    npcsay(cx, Some(player), n, &["The staff is not yours to collect"]).await?;
                                } else if bla == 1 {
                                    say(
                                        cx,
                                        Some(player),
                                        n,
                                        &[
                                            "Someone told me there were only three gods",
                                            "Saradomin, Zamorak and Guthix",
                                        ],
                                    )
                                    .await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        n,
                                        &[
                                            "Was that someone a Saradominist?",
                                            "I hear Saradominism is the principle doctrine",
                                            "Out in the world currently",
                                            "They only Acknowledge those three gods",
                                            "They are wrong",
                                            "Depending on what you define as a god",
                                            "We are aware of at least twenty",
                                        ],
                                    )
                                    .await?;
                                }
                            } else if who_menu == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    n,
                                    &[
                                        "Ancient powerful beings",
                                        "They are very evil",
                                        "They were said to once dominate this plane of existance",
                                        "Zamorak was said to once have been of their stock",
                                        "They are few in number and have less power these days",
                                        "Some still have presence in this world in their liche forms",
                                        "Mahjarrat such as Lucien and Azzanadra would become extremely powerful",
                                        "If they got their hands on the staff of Armadyl",
                                    ],
                                )
                                .await?;
                                let maj: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    n,
                                    false,
                                    &["Did you say Lucien?", "You had better guard it well then"],
                                )
                                .await?;
                                //do not send over
                                if maj == 0 {
                                    say(
                                        cx,
                                        Some(player),
                                        n,
                                        &["Did you say Lucien?", "He's the one who sent me to fetch the staff"],
                                    )
                                    .await?;
                                    Box::pin(self.guardian_dialogue(cx, player, n, Guardian::WORKINGFORLUCIEN)).await?;
                                } else if maj == 1 {
                                    say(cx, Some(player), n, &["You had better guard it well them"]).await?;
                                    npcsay(cx, Some(player), n, &["Don't fret, for we shall"]).await?;
                                }
                            } else if who_menu == 2 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    n,
                                    &[
                                        "No no, I have not guarded here for all those generations",
                                        "Many generations of my family have though",
                                    ],
                                )
                                .await?;
                            }
                        }
                    }
                    2 => {
                        npcsay(cx, Some(player), n, &["Any luck against Lucien?"]).await?;
                        if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PENDANT_OF_ARMADYL.id(), None)? {
                            let option: i32 =
                                multi(cx, player, n, &["Not yet", "No I've lost the pendant you gave me"]).await?;
                            if option == 0 {
                                npcsay(cx, Some(player), n, &["Well good luck on your quest"]).await?;
                            } else if option == 1 {
                                npcsay(cx, Some(player), n, &["Thou art a careless buffoon", "Have another one"])
                                    .await?;
                                player.message(cx, Some("The guardian gives you a pendant"))?;
                                give(cx, Some(player), ItemId::PENDANT_OF_ARMADYL.id(), 1)?;
                            }
                        } else {
                            say(cx, Some(player), n, &["Not yet"]).await?;
                            npcsay(cx, Some(player), n, &["Well good luck on your quest"]).await?;
                        }
                    }
                    -1 => {
                        say(cx, Some(player), n, &["I have defeated Lucien"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &["Well done", "We can only hope that will keep him quiet for a while"],
                        )
                        .await?;
                    }
                    -2 => {
                        npcsay(cx, Some(player), n, &["Get away from here", "Thou evil agent of Lucien"]).await?;
                    }
                    _ => {}
                }
            }
            match c_id {
                Guardian::WORKINGFORLUCIEN => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &["Thou art working for him?", "Thy fool", "Quick you must be cleansed to save your soul"],
                    )
                    .await?;
                    let menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        n,
                        false,
                        &[
                            "How dare you call me a fool?",
                            "Erm I think I'll be leaving now",
                            "Yes I could do with a bath",
                        ],
                    )
                    .await?;
                    //do not send over
                    if menu == 0 {
                        say(cx, Some(player), n, &["How dare you call me a fool", "I will work for who I please"])
                            .await?;
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &["This one is too far gone", "He must be cut down to stop the spread of the blight"],
                        )
                        .await?;
                        nn(&n)?.start_combat(cx, Some(player.into()))?;
                    } else if menu == 1 {
                        say(cx, Some(player), n, &["Erm, I think I'll be leaving now"]).await?;
                        npcsay(cx, Some(player), n, &["We cannot allow an agent of Lucien to roam free"]).await?;
                        nn(&n)?.start_combat(cx, Some(player.into()))?;
                    } else if menu == 2 {
                        say(cx, Some(player), n, &["Yes I could do with a bath"]).await?;
                        player.message(cx, Some("The guardian splashes holy water over you"))?;
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "That should do the trick",
                                "Now you say that Lucien sent you to retrieve the staff",
                                "He must not get a hold of it",
                                "He would become too powerful with the staff",
                                "Hast thou heard of the undead necromancer?",
                                "Who raised an undead army against Varrock a few years past",
                                "That was Lucien",
                                "If thou knowest where to find him maybe you can help us against him",
                            ],
                        )
                        .await?;
                        let last_menu: i32 = multi(
                            cx,
                            player,
                            n,
                            &["Ok I will help", "No I shan't turn against my employer", "I need time to consider this"],
                        )
                        .await?;
                        if last_menu == 0 {
                            npcsay(cx, Some(player), n, &["So you know where he lurks?"]).await?;
                            say(cx, Some(player), n, &["Yes"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "He must be growing in power again if he is after the staff",
                                    "If you can defeat him, it may weaken him for a time",
                                    "You will need to use this pendant to even be able to attack him",
                                ],
                            )
                            .await?;
                            player.message(cx, Some("The guardian gives you a pendant"))?;
                            give(cx, Some(player), ItemId::PENDANT_OF_ARMADYL.id(), 1)?;
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 2)?;
                        } else if last_menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &["This one is too far gone", "He must be cut down to stop the spread of the blight"],
                            )
                            .await?;
                            nn(&n)?.start_combat(cx, Some(player.into()))?;
                        } else if last_menu == 2 {
                            npcsay(cx, Some(player), n, &["Come back when you have made your choice"]).await?;
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    /// {@code ifnearvisnpc(player, 5, guardians)} without its script context, so that a block, which runs on the game
    /// thread, can make it: a deliberate deviation (design §2, U152).
    /// The lookup is that method's (Functions.java:632-642), a guardian in view, not busy, within four tiles, the last one
    /// found; the script's interacting NPC it sets (:644-646) is the take's own lookup's to set.
    pub fn guardian_near(cx: &Cx, player: Player) -> Result<Option<Npc>> {
        let mut closest_npc: Option<Npc> = None;
        for next in 0..5 {
            for n in nn(&player.get_view_area(cx)?)?.get_npcs_in_view(cx)?.to_vec() {
                if (((n.get_id(cx)? == NpcId::GUARDIAN_OF_ARMADYL_FEMALE.id())
                    || (n.get_id(cx)? == NpcId::GUARDIAN_OF_ARMADYL_MALE.id()))
                    && n.within_range_point_i32(cx, player.get_location(cx)?, next)?)
                    && (!n.is_busy(cx)?)
                {
                    closest_npc = Some(n);
                }
            }
        }
        return Ok(closest_npc);
    }
    pub fn has_good_bow(&self, cx: &Cx, player: Player) -> Result<bool> {
        let allowed_bows_ice: Arr<i32> = arr![
            ItemId::YEW_LONGBOW.id(),
            ItemId::YEW_SHORTBOW.id(),
            ItemId::MAGIC_LONGBOW.id(),
            ItemId::MAGIC_SHORTBOW.id(),
        ];
        let mut has_good_bow: bool = false;
        for bow in allowed_bows_ice.to_vec() {
            has_good_bow = has_good_bow
                | (player.get_carried_items(cx)?.has_catalog_id_i32(cx, bow)?
                    && player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, bow)?);
        }
        return Ok(has_good_bow);
    }
}
impl QuestInterface for TempleOfIkov {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Temple of Ikov (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.temple_of_ikov.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.get_cache(cx)?.remove(cx, Some("openSpiderDoor"))?;
            player.get_cache(cx)?.remove(cx, Some("completeLever"))?;
            player.get_cache(cx)?.remove(cx, Some("killedLesarkus"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.temple_of_ikov.get().reward(cx)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            player.message(cx, Some("Well done you have completed the temple of Ikov quest"))?;
            Ok(())
        })
    }
}
impl AttackNpcTrigger for TempleOfIkov {
    fn block_attack_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::LUCIEN_EDGE.id());
    }
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::LUCIEN_EDGE.id() {
                if (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-2))
                {
                    player.message(cx, Some("You have already completed this quest"))?;
                } else {
                    if player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::PENDANT_OF_ARMADYL.id())?
                    {
                        player.start_combat(cx, Some(n.into()))?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["I'm sure you don't want to attack me really", "I am your friend"],
                        )
                        .await?;
                        mes(cx, &["You decide you don't want to attack Lucien really"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["He is your friend"])?;
                        delay(cx, 3).await?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl KillNpcTrigger for TempleOfIkov {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(
            (n.get_id(cx)? == NpcId::THE_FIRE_WARRIOR_OF_LESARKUS.id()) || (n.get_id(cx)? == NpcId::LUCIEN_EDGE.id())
        );
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::THE_FIRE_WARRIOR_OF_LESARKUS.id() {
                if !player.get_cache(cx)?.has_key(cx, Some("killedLesarkus"))? {
                    player.get_cache(cx)?.store(cx, Some("killedLesarkus"), true)?;
                }
            } else if npc.get_id(cx)? == NpcId::LUCIEN_EDGE.id() {
                if (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-2))
                {
                    player.message(cx, Some("You have already completed this quest"))?;
                    npc.get_skills(cx)?.set_level(
                        cx,
                        skill::hits(cx)?.id(cx)?,
                        npc.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)?,
                    )?;
                    npc.set_killed(cx, false)?;
                    return Ok(());
                }
                npc.get_skills(cx)?.set_level(
                    cx,
                    skill::hits(cx)?.id(cx)?,
                    npc.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)?,
                )?;
                npcsay(cx, Some(player), Some(npc), &["You may have defeated me for now", "But I will be back"])
                    .await?;
                player.send_quest_complete(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV).await?;
                npc.display_npc_teleport_bubble(cx, npc.get_x(cx)?, npc.get_y(cx)?)?;
                npc.remove(cx)?;
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for TempleOfIkov {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == TempleOfIkov::STAIR_DOWN) || (obj.get_id(cx)? == TempleOfIkov::STAIR_UP))
            || ((obj.get_id(cx)? == TempleOfIkov::LEVER) || (obj.get_id(cx)? == TempleOfIkov::COMPLETE_LEVER)));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == TempleOfIkov::STAIR_DOWN {
                if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LIT_CANDLE.id(), Some(false))?
                    || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LIT_BLACK_CANDLE.id(), Some(false))?)
                    || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LIT_TORCH.id(), Some(false))?
                {
                    player.message(cx, Some("Your flame lights up the room"))?;
                    player.teleport(cx, 537, 3372)?;
                } else {
                    player.message(cx, Some("You cannot see any further into the room"))?;
                    player.teleport(cx, 537, 3394)?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("It is too dark"))?;
                }
            } else if obj.get_id(cx)? == TempleOfIkov::STAIR_UP {
                player.teleport(cx, 536, 3338)?;
            } else if obj.get_id(cx)? == TempleOfIkov::LEVER {
                if command == "pull" {
                    if !player.get_cache(cx)?.has_key(cx, Some("ikovLever"))? {
                        player.message(cx, Some("You have activated a trap on the lever"))?;
                        player.damage(
                            cx,
                            data_conversions::round_up(
                                cx,
                                (player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? / 5) as f64,
                            )?,
                        )?;
                    } else {
                        mes(cx, &["You pull the lever"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You hear a clunk"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["The trap on the lever resets"])?;
                        delay(cx, 3).await?;
                        if player.get_cache(cx)?.has_key(cx, Some("ikovLever"))? {
                            player.get_cache(cx)?.remove(cx, Some("ikovLever"))?;
                        }
                        if (!player.get_cache(cx)?.has_key(cx, Some("openSpiderDoor"))?)
                            && ((player.get_quest_stage_quest_interface(cx, self.rc())? != (-1))
                                || (player.get_quest_stage_quest_interface(cx, self.rc())? != (-2)))
                        {
                            player.get_cache(cx)?.store(cx, Some("openSpiderDoor"), true)?;
                        }
                    }
                } else if command == "searchfortraps" {
                    player.message(cx, Some("You search the lever for traps"))?;
                    if get_current_level(cx, Some(player), skill::thieving(cx)?.id(cx)?)? < 42 {
                        player.message(cx, Some("You have not high thieving enough to disable this trap"))?;
                        return Ok(());
                    }
                    mes(cx, &["You find a trap on the lever"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You disable the trap"])?;
                    delay(cx, 3).await?;
                    if !player.get_cache(cx)?.has_key(cx, Some("ikovLever"))? {
                        player.get_cache(cx)?.store(cx, Some("ikovLever"), true)?;
                    }
                }
            } else if obj.get_id(cx)? == TempleOfIkov::COMPLETE_LEVER {
                mes(cx, &["You pull the lever"])?;
                delay(cx, 3).await?;
                mes(cx, &["You hear the door next to you make a clunking noise"])?;
                delay(cx, 3).await?;
                if (!player.get_cache(cx)?.has_key(cx, Some("completeLever"))?)
                    && ((player.get_quest_stage_quest_interface(cx, self.rc())? != (-1))
                        || (player.get_quest_stage_quest_interface(cx, self.rc())? != (-2)))
                {
                    player.get_cache(cx)?.store(cx, Some("completeLever"), true)?;
                }
            }
            Ok(())
        })
    }
}
impl PlayerRangeNpcTrigger for TempleOfIkov {
    fn block_player_range_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        if (n.get_id(cx)? == NpcId::LUCIEN_EDGE.id())
            && (((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)? == (-1))
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)? == (-2)))
                || (!player
                    .get_carried_items(cx)?
                    .get_equipment(cx)?
                    .has_equipped(cx, ItemId::PENDANT_OF_ARMADYL.id())?))
        {
            return Ok(true);
        }
        if (n.get_id(cx)? == NpcId::THE_FIRE_WARRIOR_OF_LESARKUS.id())
            && ((player.get_cache(cx)?.has_key(cx, Some("killedLesarkus"))?
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)? == (-1)))
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)? == (-2)))
        {
            return Ok(true);
        } else {
            if (n.get_id(cx)? == NpcId::THE_FIRE_WARRIOR_OF_LESARKUS.id())
                && ((player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::ICE_ARROWS.id())?
                    && self.has_good_bow(cx, player)?)
                    || player.get_cache(cx)?.has_key(cx, Some("shot_ice"))?)
            {
                player.get_cache(cx)?.store(cx, Some("shot_ice"), true)?;
                return Ok(false);
            }
        }
        if (n.get_id(cx)? == NpcId::THE_FIRE_WARRIOR_OF_LESARKUS.id())
            && (!player.get_cache(cx)?.has_key(cx, Some("shot_ice"))?)
        {
            return Ok(true);
        }
        return Ok(false);
    }
    fn on_player_range_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::LUCIEN_EDGE.id() {
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)? == (-1))
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)?
                        == (-2))
                {
                    player.message(cx, Some("You have already completed this quest"))?;
                    return Ok(());
                }
                if !player
                    .get_carried_items(cx)?
                    .get_equipment(cx)?
                    .has_equipped(cx, ItemId::PENDANT_OF_ARMADYL.id())?
                {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["I'm sure you don't want to attack me really", "I am your friend"],
                    )
                    .await?;
                    mes(cx, &["You decide you don't want to attack Lucien really"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["He is your friend"])?;
                    delay(cx, 3).await?;
                    return Ok(());
                }
            } else if n.get_id(cx)? == NpcId::THE_FIRE_WARRIOR_OF_LESARKUS.id() {
                if ((player.get_cache(cx)?.has_key(cx, Some("killedLesarkus"))?
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)?
                        == (-1)))
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)?
                        == (-2)))
                {
                    player.message(cx, Some("You have already killed the fire warrior"))?;
                    return Ok(());
                }
                if !player.get_cache(cx)?.has_key(cx, Some("shot_ice"))? {
                    player.message(cx, Some("You need to kill the fire warrior with ice arrows"))?;
                    return Ok(());
                }
            }
            Ok(())
        })
    }
}
impl SpellNpcTrigger for TempleOfIkov {
    fn block_spell_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::THE_FIRE_WARRIOR_OF_LESARKUS.id());
    }
    fn on_spell_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::THE_FIRE_WARRIOR_OF_LESARKUS.id() {
                if (player.get_cache(cx)?.has_key(cx, Some("killedLesarkus"))?
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1)))
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-2))
                {
                    player.message(cx, Some("You have already killed the fire warrior"))?;
                    return Ok(());
                }
                player.message(cx, Some("You need to kill the fire warrior with ice arrows"))?;
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for TempleOfIkov {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        if i.get_id(cx)? == ItemId::ICE_ARROWS.id() {
            return Ok(true);
        }
        if i.get_id(cx)? == ItemId::STAFF_OF_ARMADYL.id() {
            // A player at stage 2 or done is refused with no guardian near too, a deliberate deviation (design §2, U152):
            // Jagex's server answered "I shouldn't steal this" to each of 12 takes of a staff dropped in Lucien's house,
            // no guardian in view (the rscplus archives). The take's own stage check (:570-573) sends the line.
            if ((player.get_quest_stage_quest_interface(cx, self.rc())? == 2)
                || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1)))
                || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-2))
            {
                return Ok(true);
            }
            let guardian: Option<Npc> = TempleOfIkov::guardian_near(cx, player)?;
            if guardian.is_none() {
                return Ok(false);
            } else {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if i.get_id(cx)? == ItemId::ICE_ARROWS.id() {
                if ((i.get_x(cx)? == 560) && (i.get_y(cx)? == 3352))
                    || ((i.get_x(cx)? == 563) && (i.get_y(cx)? == 3354))
                {
                    give(cx, Some(player), ItemId::ICE_ARROWS.id(), 1)?;
                    player.teleport(cx, 538, 3348)?;
                    delay_none(cx).await?;
                    action_sender::send_tele_bubble(cx, Some(player), player.get_x(cx)?, player.get_y(cx)?, false)?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("Suddenly your surroundings change"))?;
                } else {
                    mes(cx, &["You can only take ice arrows from the cave of ice spiders"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["In the temple of Ikov"])?;
                    delay(cx, 3).await?;
                }
            } else if i.get_id(cx)? == ItemId::STAFF_OF_ARMADYL.id() {
                if ((player.get_quest_stage_quest_interface(cx, self.rc())? == 2)
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1)))
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-2))
                {
                    player.message(cx, Some("I shouldn't steal this"))?;
                    return Ok(());
                }
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::STAFF_OF_ARMADYL.id(), Some(false))? {
                    player.message(cx, Some("I already have one of those"))?;
                    return Ok(());
                }
                let n: Option<Npc> = ifnearvisnpc_player_i32_i32s(
                    cx,
                    player,
                    5,
                    &[NpcId::GUARDIAN_OF_ARMADYL_FEMALE.id(), NpcId::GUARDIAN_OF_ARMADYL_MALE.id()],
                )?;
                if n.is_some() {
                    npcsay(cx, Some(player), n, &["That is not thine to take"]).await?;
                    nn(&n)?.set_chasing(cx, Some(player))?;
                    return Ok(());
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for TempleOfIkov {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::LUCIEN.id(),
                NpcId::WINELDA.id(),
                NpcId::GUARDIAN_OF_ARMADYL_FEMALE.id(),
                NpcId::GUARDIAN_OF_ARMADYL_MALE.id(),
                NpcId::LUCIEN_EDGE.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::LUCIEN_EDGE.id() {
                if (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-2))
                {
                    player.message(cx, Some("You have already completed this quest"))?;
                    return Ok(());
                }
                npcsay(cx, Some(player), Some(n), &["Have you got the staff of Armadyl yet?"]).await?;
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::STAFF_OF_ARMADYL.id(), Some(false))? {
                    let menu: i32 = multi(cx, player, Some(n), &["Yes here it is", "No not yet"]).await?;
                    if menu == 0 {
                        mes(cx, &["You give the staff to Lucien"])?;
                        delay(cx, 3).await?;
                        // The staff may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::STAFF_OF_ARMADYL.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Muhahahaha",
                                "Already I can feel the power of this staff running through my limbs",
                                "Soon I shall be exceedingly powerful",
                                "I suppose you would like a reward now",
                                "I shall grant you much power",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("A glow eminates from Lucien's helmet"))?;
                        player
                            .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::TEMPLE_OF_IKOV)
                            .await?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), -2)?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["I must be away now to make preparations for my conquest", "Muhahahaha"],
                        )
                        .await?;
                        n.remove(cx)?;
                    }
                } else {
                    say(cx, Some(player), Some(n), &["No not yet"]).await?;
                }
            } else if n.get_id(cx)? == NpcId::LUCIEN.id() {
                self.lucien_dialogue(cx, player, n, -1).await?;
            } else if n.get_id(cx)? == NpcId::WINELDA.id() {
                self.winelda_dialogue(cx, player, n, -1).await?;
            } else if (n.get_id(cx)? == NpcId::GUARDIAN_OF_ARMADYL_FEMALE.id())
                || (n.get_id(cx)? == NpcId::GUARDIAN_OF_ARMADYL_MALE.id())
            {
                self.guardian_dialogue(cx, player, Some(n), -1).await?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for TempleOfIkov {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((item.get_catalog_id(cx)? == ItemId::LEVER.id()) && (obj.get_id(cx)? == TempleOfIkov::LEVER_BRACKET));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (item.get_catalog_id(cx)? == ItemId::LEVER.id()) && (obj.get_id(cx)? == TempleOfIkov::LEVER_BRACKET) {
                player.message(cx, Some("You fit the lever into the bracket"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::LEVER.id())?))?;
                player.get_world(cx)?.replace_game_object(
                    cx,
                    Some(obj),
                    Some(GameObject::new(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        TempleOfIkov::COMPLETE_LEVER,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
                player.get_world(cx)?.delayed_spawn_object(
                    cx,
                    obj.get_loc(cx)?,
                    nn(&config(cx)?)?.scaled_game_ms(cx, 15000)? as i32,
                )?;
            }
            Ok(())
        })
    }
}
pub struct Lucien {
    me: Weak<Lucien>,
}
impl Lucien {
    pub const SOUNDSFUN: i32 = 0;
    pub const PAYME: i32 = 1;
    pub fn new(cx: &Cx) -> Result<Rc<Lucien>> {
        Ok(Rc::new_cyclic(|me| Lucien { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Lucien> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct Winelda {
    me: Weak<Winelda>,
}
impl Winelda {
    pub const YES: i32 = 0;
    pub fn new(cx: &Cx) -> Result<Rc<Winelda>> {
        Ok(Rc::new_cyclic(|me| Winelda { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Winelda> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct Guardian {
    me: Weak<Guardian>,
}
impl Guardian {
    pub const WORKINGFORLUCIEN: i32 = 0;
    pub fn new(cx: &Cx) -> Result<Rc<Guardian>> {
        Ok(Rc::new_cyclic(|me| Guardian { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Guardian> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
