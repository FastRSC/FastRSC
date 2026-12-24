// Translated from fastrsc/content/plugins/authentic/quests/members/FishingContest.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::scenery_id::SceneryId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::do_gate;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifbankorheld;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::ext::java::lang::system;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct FishingContest {
    me: Weak<FishingContest>,
}
impl FishingContest {
    pub fn new(cx: &Cx) -> Result<Rc<FishingContest>> {
        Ok(Rc::new_cyclic(|me| FishingContest { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<FishingContest> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn add_catch_cache(&self, cx: &Cx, player: Player, catch_id: i32) -> Result<()> {
        let mut catch_string: String = "".to_string();
        if player.get_cache(cx)?.has_key(cx, Some("contest_catches"))? {
            catch_string = format!("{}-", player.get_cache(cx)?.get_string(cx, "contest_catches")?);
        }
        catch_string = format!("{}{}", catch_string.clone(), catch_id);
        player.get_cache(cx)?.store_str_str(cx, Some("contest_catches"), Some(&catch_string))?;
        Ok(())
    }
    pub async fn big_dave_dialogue(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        npcsay(cx, Some(player), n, &["Oi whaddya think ya doin'", "I'm fishin' here", "Now beat it"]).await?;
        Ok(())
    }
    pub async fn bonzo_dialogue(&self, cx: &Cx, player: Player, n: Option<Npc>, is_direct_talk: bool) -> Result<()> {
        let sinister: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::SINISTER_STRANGER.id(), 10)?;
        match player.get_quest_stage_quest_interface(cx, self.rc())? {
            // quest completed
            -1 => {
                if !is_direct_talk {
                    mes(cx, &["you have already won the fishing competition"])?;
                    delay(cx, 3).await?;
                } else {
                    npcsay(cx, Some(player), n, &["Hello champ", "So any hints on how to fish so well"]).await?;
                    say(cx, Some(player), n, &["I think I'll keep them to myself"]).await?;
                }
            }
            _ => {
                // EVERY OTHER QUEST STAGE
                if player.get_cache(cx)?.has_key(cx, Some("paid_contest_fee"))? {
                    let mut catches: Arr<String> = arr![];
                    let mut has_carp: bool = false;
                    if player.get_cache(cx)?.has_key(cx, Some("contest_catches"))? {
                        catches = text::split(&player.get_cache(cx)?.get_string(cx, "contest_catches")?, "-")?;
                    }
                    for a_catch in catches.to_vec() {
                        has_carp = has_carp
                            | ((text::parse_int(&a_catch)? == ItemId::RAW_GIANT_CARP.id())
                                && player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::RAW_GIANT_CARP.id(),
                                    Some(false),
                                )?);
                    }
                    npcsay(cx, Some(player), n, &["so how are you doing so far?"]).await?;
                    if has_carp {
                        //do not send over
                        let contest_started_menu: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            n,
                            false,
                            &[
                                "I have this big fish,is it enough to win?",
                                "I think I might still be able to find a bigger fish",
                            ],
                        )
                        .await?;
                        if contest_started_menu == 0 {
                            say(cx, Some(player), n, &["I have this big fish", "Is it enough to win?"]).await?;
                            npcsay(cx, Some(player), n, &["Well we'll just wait till time is up"]).await?;
                            player.message(cx, Some("You wait"))?;
                            delay(cx, 3).await?;
                            self.bonzo_times_up_dialogue(cx, player, n).await?;
                        } else if contest_started_menu == 1 {
                            say(cx, Some(player), n, &["I think I might still be able to find a bigger fish"]).await?;
                            npcsay(cx, Some(player), n, &["Ok, good luck"]).await?;
                        }
                    } else {
                        say(cx, Some(player), n, &["I think I might still be able to find a bigger fish"]).await?;
                        npcsay(cx, Some(player), n, &["Ok, good luck"]).await?;
                    }
                    return Ok(());
                } else {
                    // with trophy does not allow to enter competition
                    if player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::HEMENSTER_FISHING_TROPHY.id(),
                        Some(false),
                    )? {
                        npcsay(cx, Some(player), n, &["Hello champ", "So any hints on how to fish so well"]).await?;
                        say(cx, Some(player), n, &["I think I'll keep them to myself"]).await?;
                        return Ok(());
                    }
                    if is_direct_talk {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "Roll up, roll up",
                                "Enter the great Hemenster fishing competition",
                                "only 5gp entrance fee",
                            ],
                        )
                        .await?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &["Hey you need to pay to join the competition first", "only 5gp entrance fee"],
                        )
                        .await?;
                    }
                    let first: i32 =
                        multi(cx, player, n, &["I'll give that a go then", "No thanks, I'll just watch the fun"])
                            .await?;
                    if first == 0 {
                        npcsay(cx, Some(player), n, &["Marvelous"]).await?;
                        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())? >= 5 {
                            player.message(cx, Some("You pay bonzo 5 coins"))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 5)?))?;
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "Ok we've got all the fishermen",
                                    "It's time to roll",
                                    "Ok nearly everyone is in there place already",
                                    "You fish in the spot by the oak tree",
                                    "And the Sinister stranger you fish by the pipes",
                                ],
                            )
                            .await?;
                            if !player.get_cache(cx)?.has_key(cx, Some("garlic_activated"))? {
                                player.message(cx, Some("Your fishing competition spot is beside the oak tree"))?;
                            } else {
                                if sinister.is_some() {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        sinister,
                                        &["Arrgh what is that ghastly smell", "I think I will move over here instead"],
                                    )
                                    .await?;
                                    nn(&sinister)?.teleport(cx, 570, 495)?;
                                }
                                npcsay(
                                    cx,
                                    Some(player),
                                    n,
                                    &["Hmm you'd better go and take the area by the pipes then"],
                                )
                                .await?;
                                player.message(cx, Some("Your fishing competition spot is beside the pipes"))?;
                            }
                            player.get_cache(cx)?.store(cx, Some("paid_contest_fee"), true)?;
                        } else {
                            mes(cx, &["I don't have the 5gp though"])?;
                            delay(cx, 3).await?;
                            npcsay(cx, Some(player), n, &["No pay, no play"]).await?;
                        }
                    } else if first == 1 {
                        // NOTHING
                    }
                }
            }
        }
        Ok(())
    }
    pub async fn bonzo_times_up_dialogue(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        let mut catches: Arr<String> = arr![];
        let mut had_carp: bool = false;
        if player.get_cache(cx)?.has_key(cx, Some("contest_catches"))? {
            catches = text::split(&player.get_cache(cx)?.get_string(cx, "contest_catches")?, "-")?;
        }
        npcsay(cx, Some(player), n, &["Okay folks times up", "Lets see who caught the biggest fish"]).await?;
        mes(cx, &["You hand over your catch"])?;
        delay(cx, 3).await?;
        for a_catch in catches.to_vec() {
            had_carp = had_carp
                | ((text::parse_int(&a_catch)? == ItemId::RAW_GIANT_CARP.id())
                    && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::RAW_GIANT_CARP.id(), Some(false))?);
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, text::parse_int(&a_catch)?)?))?;
        }
        player.get_cache(cx)?.remove(cx, Some("contest_catches"))?;
        player.get_cache(cx)?.remove(cx, Some("paid_contest_fee"))?;
        if had_carp {
            npcsay(cx, Some(player), n, &["We have a new winner"]).await?;
            npcsay(
                cx,
                Some(player),
                n,
                &[
                    "The heroic looking person",
                    "who was fishing by the pipes",
                    "Has caught the biggest carp",
                    "I've seen since Grandpa Jack used to compete",
                ],
            )
            .await?;
            player.message(cx, Some("you are given the Hemenster fishing trophy"))?;
            give(cx, Some(player), ItemId::HEMENSTER_FISHING_TROPHY.id(), 1)?;
            player.update_quest_stage(cx, self.get_quest_id(cx)?, 3)?;
        } else {
            // select another one from chance
            let chance_stranger: i32 = 80;
            let chance_dave: i32 = 15;
            let rol: i32 = data_conversions::random(cx, 0, 100)?;
            npcsay(cx, Some(player), n, &["And the winner is..."]).await?;
            if chance_stranger > rol {
                npcsay(cx, Some(player), n, &["The stranger in black"]).await?;
            } else if chance_dave > (rol - 80) {
                npcsay(cx, Some(player), n, &["local favourite- Big Dave"]).await?;
            } else {
                npcsay(cx, Some(player), n, &["the surprising Joshua"]).await?;
            }
        }
        Ok(())
    }
    pub async fn grandpa_jack_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let mut first: i32;
        match player.get_quest_stage_quest_interface(cx, self.rc())? {
            1 | 2 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        Some(player.get_text(cx, "FishingContestGrandpaJackHelloYoungOne")?),
                        Some("Come to visit old Grandpa Jack?".to_string()),
                        Some("I can tell ye stories for sure".to_string()),
                        Some("I used to be the best fisherman these parts have seen".to_string()),
                    ],
                )
                .await?;
                first = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "Tell me a story then",
                        "Are you entering the fishing competition?",
                        "Sorry I don't have time now",
                    ],
                )
                .await?;
                if first == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well when I were a young man",
                            "We used to take fishing trips over to Catherby",
                            "The fishing over there - now that was something",
                            "Anyway we decided to do a bit of fishing with our nets",
                            "I wasn't having the best of days",
                            "Tuning up nothing but old boots and bits of seaweed",
                            "Then my net suddenly got really heavy",
                            "I pulled it up",
                            "To my amazement I'd caught this little chest thing",
                            "even more amazing was when I opened it",
                            "It contained a diamond the size of a radish",
                            "That's the best catch I've ever had!",
                        ],
                    )
                    .await?;
                } else if first == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Ah the Hemenster fishing competition",
                            "I know all about that",
                            "I won that four years straight",
                            "I'm to old for that lark now though",
                        ],
                    )
                    .await?;
                    //do not send over
                    let second: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["I don't suppose you could give me any hints?", "That's less competition for me then"],
                    )
                    .await?;
                    if second == 0 {
                        say(cx, Some(player), Some(n), &["I don't suppose you could give me any hints?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well you sometimes get these really big fish",
                                "In the water just by the outflow pipes",
                                "Think they're some kind of carp",
                                "try to get a spot round there",
                                "The best sort of bait for them is red vine worms",
                                "I used to get those from McGruber's wood, north of here",
                                "dig around in the red vines up there",
                            ],
                        )
                        .await?;
                        if player.get_quest_stage(cx, self.get_quest_id(cx)?)? != 2 {
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                        }
                    } else if second == 1 {
                        say(cx, Some(player), Some(n), &["That's less competition for me then\""]).await?;
                    }
                } else if first == 2 {
                    npcsay(cx, Some(player), Some(n), &["sigh", "Young people - always in such a rush"]).await?;
                }
            }
            _ => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        Some(player.get_text(cx, "FishingContestGrandpaJackHelloYoungOne")?),
                        Some("Come to visit old Grandpa Jack?".to_string()),
                        Some("I can tell ye stories for sure".to_string()),
                        Some("I used to be the best fisherman these parts have seen".to_string()),
                    ],
                )
                .await?;
                first = multi(cx, player, Some(n), &["Tell me a story then", "Sorry I don't have time now"]).await?;
                if first == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well when I were a young man",
                            "We used to take fishing trips over to Catherby",
                            "The fishing over there - now that was something",
                            "Anyway we decided to do a bit of fishing with our nets",
                            "I wasn't having the best of days",
                            "Tuning up nothing but old boots and bits of seaweed",
                            "Then my net suddenly got really heavy",
                            "I pulled it up",
                            "To my amazement I'd caught this little chest thing",
                            "even more amazing was when I opened it",
                            "It contained a diamond the size of a radish",
                            "That's the best catch I've ever had!",
                        ],
                    )
                    .await?;
                } else if first == 1 {
                    npcsay(cx, Some(player), Some(n), &["sigh", "Young people - always in such a rush"]).await?;
                }
            }
        }
        Ok(())
    }
    pub async fn joshua_dialogue(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            n,
            &["This is my fishing spot", "Ya don't wanna be fishing 'ere mate", "Cos I'll break your knuckles"],
        )
        .await?;
        Ok(())
    }
    pub async fn go_down_dialogue(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            n,
            &[
                "This is the home of the mountain dwarves",
                "How would you like it if I wanted to take a short cut through your home",
            ],
        )
        .await?;
        //do not send over
        let third: i32 = multi_player_npc_bool_strs(
            cx,
            player,
            n,
            false,
            &[
                "Ooh is this a short cut to somewhere",
                "Oh sorry I hadn't realised it was private",
                "If you were my friend I wouldn't mind it",
            ],
        )
        .await?;
        if third == 0 {
            say(cx, Some(player), n, &["Ooh is this a short cut to somewhere?"]).await?;
            npcsay(cx, Some(player), n, &["Well it is easier to go this way", "Than through passes full of wolves"])
                .await?;
        } else if third == 1 {
            say(cx, Some(player), n, &["Oh sorry I hadn't realised it was private"]).await?;
        } else if third == 2 {
            say(cx, Some(player), n, &["If you were my friend I wouldn't mind"]).await?;
            npcsay(cx, Some(player), n, &["Yes, but I don't even know you"]).await?;
            //do not send over
            let fourth: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                n,
                false,
                &["Well lets be friends", "You're a grumpy little man aren't you?"],
            )
            .await?;
            if fourth == 0 {
                say(cx, Some(player), n, &["Well lets be friends"]).await?;
                npcsay(cx, Some(player), n, &["I don't make friends easily", "People need to earn my trust first"])
                    .await?;
                //do not send over
                let fifth: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    n,
                    false,
                    &["And how am I meant to do that?", "You're a grumpy little man aren't you?"],
                )
                .await?;
                if fifth == 0 {
                    say(cx, Some(player), n, &["And how am I meant to do that?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "My we are the persistant one aren't we",
                            "Well theres a certain gold artifact we're after",
                            "We dwarves are big fans of gold",
                            "This artifact is the first prize at the hemenster fishing competition",
                            "Fortunately we have acquired a pass to enter that competition",
                            "Unfortunately Dwarves don't make good fishermen",
                        ],
                    )
                    .await?;
                    //do not send over
                    let six: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        n,
                        false,
                        &["Fortunately I'm alright at fishing", "I'm not much of a fisherman either"],
                    )
                    .await?;
                    if six == 0 {
                        say(cx, Some(player), n, &["fortunately I'm alright at fishing"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &["Okay I entrust you with our competition pass", "go to Hemenster and do us proud"],
                        )
                        .await?;
                        give(cx, Some(player), ItemId::FISHING_COMPETITION_PASS.id(), 1)?;
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                    } else if six == 1 {
                        say(cx, Some(player), n, &["I'm not much of a fisherman either"]).await?;
                        npcsay(cx, Some(player), n, &["what good are you?"]).await?;
                    }
                } else if fifth == 1 {
                    say(cx, Some(player), n, &["You're a grumpy little man aren't you"]).await?;
                    npcsay(cx, Some(player), n, &[" Don't you know it"]).await?;
                }
            } else if fourth == 1 {
                say(cx, Some(player), n, &["You're a grumpy little man aren't you"]).await?;
                npcsay(cx, Some(player), n, &[" Don't you know it"]).await?;
            }
        }
        Ok(())
    }
    pub async fn mountain_dwarf_dialogue(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        match player.get_quest_stage_quest_interface(cx, self.rc())? {
            0 => {
                npcsay(cx, Some(player), n, &["hmmph what do you want"]).await?;
                //do not send over
                let first: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    n,
                    false,
                    &["I was wondering what was down those stairs?", "I was just stopping to say hello"],
                )
                .await?;
                if first == 0 {
                    say(cx, Some(player), n, &["I was just wondering what was down those stairs?"]).await?;
                    npcsay(cx, Some(player), n, &["You can't go down there"]).await?;
                    //do not send over
                    let second: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        n,
                        false,
                        &["I didn't want to anyway", "Why not?", "I'm bigger than you let me by"],
                    )
                    .await?;
                    if second == 0 {
                        say(cx, Some(player), n, &["I didn't want to anyway"]).await?;
                        npcsay(cx, Some(player), n, &["Good"]).await?;
                    } else if second == 1 {
                        say(cx, Some(player), n, &["Why not?"]).await?;
                        self.go_down_dialogue(cx, player, n).await?;
                    } else if second == 2 {
                        say(cx, Some(player), n, &["I'm bigger than you", "Let me by"]).await?;
                        npcsay(cx, Some(player), n, &["Go away", "You're not going to bully your way in here"]).await?;
                    }
                } else if first == 1 {
                    say(cx, Some(player), n, &["I was just stopping to say hello"]).await?;
                    npcsay(cx, Some(player), n, &["Hello then"]).await?;
                }
            }
            1 | 2 => {
                npcsay(cx, Some(player), n, &["Have you won yet?"]).await?;
                if !ifbankorheld(cx, player, ItemId::FISHING_COMPETITION_PASS.id())? {
                    //do not send over
                    let opts: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        n,
                        false,
                        &["No I need another competition pass", "No it takes preparation to win fishing competitions"],
                    )
                    .await?;
                    if opts == 0 {
                        say(cx, Some(player), n, &["I need another competition pass"]).await?;
                        npcsay(cx, Some(player), n, &["Hmm its a good job they sent us spares", "there you go"])
                            .await?;
                        give(cx, Some(player), ItemId::FISHING_COMPETITION_PASS.id(), 1)?;
                    } else if opts == 1 {
                        say(cx, Some(player), n, &["No it takes preparation to win fishing competitions"]).await?;
                        npcsay(cx, Some(player), n, &["Maybe that's where we are going wrong when we try fishing"])
                            .await?;
                    }
                } else {
                    say(cx, Some(player), n, &["No not yet"]).await?;
                }
            }
            3 => {
                npcsay(cx, Some(player), n, &["Have you won yet?"]).await?;
                say(cx, Some(player), n, &["Yes I have"]).await?;
                npcsay(cx, Some(player), n, &["Well done, so where is the trophy?"]).await?;
                if player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::HEMENSTER_FISHING_TROPHY.id(),
                    Some(false),
                )? {
                    say(cx, Some(player), n, &["I have it right here"]).await?;
                    mes(cx, &["you give the trophy to the dwarf"])?;
                    delay(cx, 3).await?;
                    // The trophy may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                    if player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::HEMENSTER_FISHING_TROPHY.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    npcsay(cx, Some(player), n, &["Okay we will let you in now"]).await?;
                    player
                        .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::FISHING_CONTEST)
                        .await?;
                } else {
                    say(cx, Some(player), n, &["I don't have it with me"]).await?;
                }
            }
            -1 => {
                npcsay(cx, Some(player), n, &["Welcome oh great fishing champion", "Feel free to pop by any time"])
                    .await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn sinister_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                1 | 2 | 3 | -1 => {
                    npcsay(cx, Some(player), Some(n), &[".."]).await?;
                    //do not send over
                    let first: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["..?", "Who are you?", "so you like fishing?"],
                    )
                    .await?;
                    if first == 0 {
                        say(cx, Some(player), Some(n), &["..?"]).await?;
                        npcsay(cx, Some(player), Some(n), &[" ..."]).await?;
                    } else if first == 1 {
                        say(cx, Some(player), Some(n), &["Who are you?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["My name is Vlad", "I come from far avay, vere the sun is not so bright"],
                        )
                        .await?;
                        let second: i32 =
                            multi(cx, player, Some(n), &["You're a vampire aren't you?", "Is it nice there?"]).await?;
                        if second == 0 {
                            Box::pin(self.sinister_dialogue(cx, player, n, SINISTER::VAMPIRE)).await?;
                        } else if second == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["It is vonderful", "the vomen are beautiful", "and the nights are long"],
                            )
                            .await?;
                            //do not send over
                            let third: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &[
                                    "You're a vampire aren't you?",
                                    "So you like fishing?",
                                    "Well good luck with the fishing",
                                ],
                            )
                            .await?;
                            if third == 0 {
                                say(cx, Some(player), Some(n), &["You're a vampire aren't you?"]).await?;
                                Box::pin(self.sinister_dialogue(cx, player, n, SINISTER::VAMPIRE)).await?;
                            } else if third == 1 {
                                say(cx, Some(player), Some(n), &["So you like fishing"]).await?;
                                Box::pin(self.sinister_dialogue(cx, player, n, SINISTER::FISHING)).await?;
                            } else if third == 2 {
                                say(cx, Some(player), Some(n), &["Well good luck with the fishing"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Luck has nothing to do vith it", "It is all in the technique"],
                                )
                                .await?;
                            }
                        }
                    } else if first == 2 {
                        say(cx, Some(player), Some(n), &["So you like fishing"]).await?;
                        Box::pin(self.sinister_dialogue(cx, player, n, SINISTER::FISHING)).await?;
                    }
                }
                _ => {}
            }
        }
        match c_id {
            SINISTER::VAMPIRE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Just because I can't stand the smell of garlic",
                        "and I don't like bright sunlight",
                        "Doesn't necessarily mean I'm a vampire",
                    ],
                )
                .await?;
            }
            SINISTER::FISHING => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "My doctor told be to take up a velaxing hobby",
                        "vhen I am stressed I tend to get a little..",
                        "..thirsty",
                    ],
                )
                .await?;
                //do not send over
                let third: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "You're a vampire aren't you?",
                        "If you get thirsty you should drink something",
                        "Well good look with the fishing",
                    ],
                )
                .await?;
                if third == 0 {
                    say(cx, Some(player), Some(n), &["You're a vampire aren't you?"]).await?;
                    Box::pin(self.sinister_dialogue(cx, player, n, SINISTER::VAMPIRE)).await?;
                } else if third == 1 {
                    say(cx, Some(player), Some(n), &["If you get thirsty", "You should drink something"]).await?;
                    npcsay(cx, Some(player), Some(n), &["I think I may do that soon"]).await?;
                } else if third == 2 {
                    say(cx, Some(player), Some(n), &["Well good luck with the fishing"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Luck has nothing to do vith it", "It is all in the technique"],
                    )
                    .await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}
impl QuestInterface for FishingContest {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::FISHING_CONTEST);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Fishing contest (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.fishing_contest.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::FISHING_CONTEST, -1)?;
            player.message(cx, Some("Well done you have completed the fishing competition quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.fishing_contest.get().reward(cx)?;
            let extra_xp: i32 =
                if player.get_skills(cx)?.get_max_stat(cx, skill::fishing(cx)?.id(cx)?)? >= 24 { 800 } else { 0 };
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)? + extra_xp,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for FishingContest {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((((((obj.get_id(cx)? == SceneryId::GATE_WOODEN_FISHING_CONTEST_CLOSED.id())
            || (obj.get_id(cx)? == SceneryId::FISH_BAIT_FISHING_CONTEST_CARPS_SPOT.id()))
            || (obj.get_id(cx)? == SceneryId::FISH_BAIT_FISHING_CONTEST_REGULAR_SPOT.id()))
            || (obj.get_id(cx)? == SceneryId::STAIRS_STONE_WHITE_WOLF_PASS_DOWN.id()))
            || (obj.get_id(cx)? == SceneryId::FISH_BAIT_FISHING_CONTEST_DAVE_SPOT.id()))
            || (obj.get_id(cx)? == SceneryId::FISH_BAIT_FISHING_CONTEST_JOSHUA_SPOT.id()));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == SceneryId::GATE_WOODEN_FISHING_CONTEST_CLOSED.id() {
                let bonzo: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::BONZO.id(), 15)?;
                let morris: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MORRIS.id(), 15)?;
                if player.get_x(cx)? <= 564 {
                    if morris.is_some() {
                        npcsay(cx, Some(player), morris, &["competition pass please"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::FISHING_COMPETITION_PASS.id(),
                            Some(false),
                        )? {
                            mes(cx, &["You show Morris your pass"])?;
                            delay(cx, 3).await?;
                            npcsay(cx, Some(player), morris, &["Move on through"]).await?;
                            do_gate(cx, player, obj, SceneryId::GATE_WOODEN_FISHING_CONTEST_KARAMJA_GLIDER_OPEN.id())
                                .await?;
                        } else {
                            let menu_options: List<String> = List::new();
                            menu_options.add("I don't have one of them".to_string());
                            menu_options.add("What do I need that for?".to_string());
                            if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                                && player
                                    .get_world(cx)?
                                    .get_server(cx)?
                                    .get_config(cx)?
                                    .locked_post_quest_regions_accessible(cx)?
                            {
                                menu_options.add("I just want to fish around".to_string());
                            }
                            let choice_options: Arr<Option<String>> = Arr::filled(menu_options.size(), None)?;
                            let m: i32 =
                                multi(cx, player, morris, &menu_options.to_array_into(&choice_options).to_vec())
                                    .await?;
                            if m == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    morris,
                                    &["This is the entrance to the Hementster fishing competition"],
                                )
                                .await?;
                                npcsay(cx, Some(player), morris, &["It's a high class competition"]).await?;
                                npcsay(cx, Some(player), morris, &["Invitation only"]).await?;
                            } else if ((m == 2) && (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1)))
                                && (choice_options.len() > 2)
                            {
                                npcsay(
                                    cx,
                                    Some(player),
                                    morris,
                                    &[
                                        "You are in luck champ",
                                        "there are currently no competitions",
                                        "feel free to use your usual fishing spot",
                                    ],
                                )
                                .await?;
                                do_gate(
                                    cx,
                                    player,
                                    obj,
                                    SceneryId::GATE_WOODEN_FISHING_CONTEST_KARAMJA_GLIDER_OPEN.id(),
                                )
                                .await?;
                                if !player.get_cache(cx)?.has_key(cx, Some("usable_carp_spot"))? {
                                    player.get_cache(cx)?.store(cx, Some("usable_carp_spot"), true)?;
                                }
                            }
                        }
                    } else {
                        system::err(cx)?.println(cx, "morris is null")?;
                    }
                } else if player.get_x(cx)? >= 565 {
                    if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 3 {
                        do_gate(cx, player, obj, SceneryId::GATE_WOODEN_FISHING_CONTEST_KARAMJA_GLIDER_OPEN.id())
                            .await?;
                        return Ok(());
                    }
                    if bonzo.is_some() && player.get_cache(cx)?.has_key(cx, Some("paid_contest_fee"))? {
                        npcsay(cx, Some(player), bonzo, &["so you're calling it quits here for now?"]).await?;
                        let leave_menu: i32 = multi(
                            cx,
                            player,
                            bonzo,
                            &["Yes I'll compete again another day", "Actually I'll go back and catch some more"],
                        )
                        .await?;
                        if leave_menu == 0 {
                            player.get_cache(cx)?.remove(cx, Some("paid_contest_fee"))?;
                            player.get_cache(cx)?.remove(cx, Some("contest_catches"))?;
                            do_gate(cx, player, obj, SceneryId::GATE_WOODEN_FISHING_CONTEST_KARAMJA_GLIDER_OPEN.id())
                                .await?;
                        } else if leave_menu == 1 {
                            npcsay(cx, Some(player), bonzo, &["Good luck"]).await?;
                        }
                    } else {
                        do_gate(cx, player, obj, SceneryId::GATE_WOODEN_FISHING_CONTEST_KARAMJA_GLIDER_OPEN.id())
                            .await?;
                        return Ok(());
                    }
                }
            }
            let sinister: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::SINISTER_STRANGER.id(), 10)?;
            let bonzo: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::BONZO.id(), 15)?;
            if obj.get_id(cx)? == SceneryId::FISH_BAIT_FISHING_CONTEST_REGULAR_SPOT.id() {
                // spot by tree (normal fish)
                if player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::HEMENSTER_FISHING_TROPHY.id(),
                    Some(false),
                )? {
                    player.message(cx, Some("you have already won the fishing competition"))?;
                    return Ok(());
                } else if bonzo.is_some() && (!player.get_cache(cx)?.has_key(cx, Some("paid_contest_fee"))?) {
                    self.bonzo_dialogue(cx, player, bonzo, false).await?;
                    return Ok(());
                }
                if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? > 0)
                    && (!player.get_cache(cx)?.has_key(cx, Some("garlic_activated"))?)
                {
                    //cases: not enough level
                    //no bait
                    //else do catch
                    if player.get_skills(cx)?.get_level(cx, skill::fishing(cx)?.id(cx)?)? < 10 {
                        player.message(cx, Some("You need at least level 10 fishing to lure these fish"))?;
                    } else if !player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::FISHING_ROD.id(),
                        Some(false),
                    )? {
                        // probably non-kosher
                        player.message(cx, Some("I don't have the equipment to catch a fish"))?;
                    } else if (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::FISHING_BAIT.id(),
                        Some(false),
                    )?) && (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::RED_VINE_WORMS.id(),
                        Some(false),
                    )?) {
                        player.message(cx, Some("you have no bait to catch fish here"))?;
                    } else {
                        // fishing using worm gives raw sardine
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::RED_VINE_WORMS.id(), Some(false))? {
                            player.message(cx, Some("You catch a sardine"))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .add(cx, Some(Item::new(cx, ItemId::RAW_SARDINE.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::RED_VINE_WORMS.id())?))?;
                            self.add_catch_cache(cx, player, ItemId::RAW_SARDINE.id())?;
                        } else if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::FISHING_BAIT.id(),
                            Some(false),
                        )? {
                            player.message(cx, Some("You catch some shrimps"))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .add(cx, Some(Item::new(cx, ItemId::RAW_SHRIMP.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::FISHING_BAIT.id())?))?;
                            self.add_catch_cache(cx, player, ItemId::RAW_SHRIMP.id())?;
                        }
                    }
                    if player.get_cache(cx)?.has_key(cx, Some("contest_catches"))? {
                        let num_catches: i32 =
                            text::split(&player.get_cache(cx)?.get_string(cx, "contest_catches")?, "-")?.len();
                        if (num_catches > 2) && bonzo.is_some() {
                            self.bonzo_times_up_dialogue(cx, player, bonzo).await?;
                        }
                    }
                } else {
                    if sinister.is_some() {
                        npcsay(cx, Some(player), sinister, &["I think you will find that is my spot"]).await?;
                    }
                }
            } else if obj.get_id(cx)? == SceneryId::FISH_BAIT_FISHING_CONTEST_CARPS_SPOT.id() {
                // spot by pipe (with carps)
                if !player.get_cache(cx)?.has_key(cx, Some("usable_carp_spot"))? {
                    // regular and post quest if !config().LOCKED_POST_QUEST_REGIONS_ACCESSIBLE
                    if player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::HEMENSTER_FISHING_TROPHY.id(),
                        Some(false),
                    )? {
                        player.message(cx, Some("you have already won the fishing competition"))?;
                        return Ok(());
                    } else if bonzo.is_some() && (!player.get_cache(cx)?.has_key(cx, Some("paid_contest_fee"))?) {
                        self.bonzo_dialogue(cx, player, bonzo, false).await?;
                        return Ok(());
                    }
                }
                if ((player.get_quest_stage(cx, self.get_quest_id(cx)?)? > 0)
                    && player.get_cache(cx)?.has_key(cx, Some("garlic_activated"))?)
                    || ((player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1))
                        && player.get_cache(cx)?.has_key(cx, Some("usable_carp_spot"))?)
                {
                    //cases: not enough level
                    //no rod
                    //no bait
                    //else do catch
                    if player.get_skills(cx)?.get_level(cx, skill::fishing(cx)?.id(cx)?)? < 10 {
                        player.message(cx, Some("You need at least level 10 fishing to lure these fish"))?;
                    } else if !player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::FISHING_ROD.id(),
                        Some(false),
                    )? {
                        // probably non-kosher
                        player.message(cx, Some("I don't have the equipment to catch a fish"))?;
                    } else if (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::FISHING_BAIT.id(),
                        Some(false),
                    )?) && (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::RED_VINE_WORMS.id(),
                        Some(false),
                    )?) {
                        player.message(cx, Some("you have no bait to catch fish here"))?;
                    } else {
                        // fishing using worm gives raw carp
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::RED_VINE_WORMS.id(), Some(false))? {
                            player.message(cx, Some("You catch a giant carp"))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .add(cx, Some(Item::new(cx, ItemId::RAW_GIANT_CARP.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::RED_VINE_WORMS.id())?))?;
                            if player.get_quest_stage(cx, self.get_quest_id(cx)?)? > 0 {
                                self.add_catch_cache(cx, player, ItemId::RAW_GIANT_CARP.id())?;
                            }
                        } else if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::FISHING_BAIT.id(),
                            Some(false),
                        )? {
                            player.message(cx, Some("You catch a sardine"))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .add(cx, Some(Item::new(cx, ItemId::RAW_SARDINE.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::FISHING_BAIT.id())?))?;
                            if player.get_quest_stage(cx, self.get_quest_id(cx)?)? > 0 {
                                self.add_catch_cache(cx, player, ItemId::RAW_SARDINE.id())?;
                            }
                        }
                    }
                    if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? > 0)
                        && player.get_cache(cx)?.has_key(cx, Some("contest_catches"))?
                    {
                        let num_catches: i32 =
                            text::split(&player.get_cache(cx)?.get_string(cx, "contest_catches")?, "-")?.len();
                        if (num_catches > 2) && bonzo.is_some() {
                            self.bonzo_times_up_dialogue(cx, player, bonzo).await?;
                        }
                    }
                } else if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1) {
                    player.message(cx, Some("you have already won the fishing competition"))?;
                } else {
                    npcsay(cx, Some(player), sinister, &["I think you will find that is my spot"]).await?;
                    say(cx, Some(player), sinister, &["Can't you go to another spot?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        sinister,
                        &["I like this place", "I like to savour the aroma coming from these pipes"],
                    )
                    .await?;
                }
            } else if obj.get_id(cx)? == SceneryId::FISH_BAIT_FISHING_CONTEST_DAVE_SPOT.id() {
                let dave: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::BIG_DAVE.id(), 10)?;
                if dave.is_some() {
                    self.big_dave_dialogue(cx, player, dave).await?;
                }
            } else if obj.get_id(cx)? == SceneryId::FISH_BAIT_FISHING_CONTEST_JOSHUA_SPOT.id() {
                let joshua: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::JOSHUA.id(), 10)?;
                if joshua.is_some() {
                    self.joshua_dialogue(cx, player, joshua).await?;
                }
            } else if obj.get_id(cx)? == SceneryId::STAIRS_STONE_WHITE_WOLF_PASS_DOWN.id() {
                if player.get_quest_stage(cx, self.get_quest_id(cx)?)? == (-1) {
                    player.message(cx, Some("You go down the stairs"))?;
                    if (obj.get_x(cx)? == 426) && (obj.get_y(cx)? == 458) {
                        player.teleport_i32_i32_bool(cx, 426, 3294, false)?;
                    } else {
                        player.teleport_i32_i32_bool(cx, 385, 3301, false)?;
                    }
                } else {
                    // from player's position
                    let dwarf: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MOUNTAIN_DWARF.id(), 25)?;
                    //final Npc dwarf = getWorld().getNpc(355, 375, 395, 445,
                    //		475);
                    if dwarf.is_some() {
                        if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                            npcsay(cx, Some(player), dwarf, &["Hoi there, halt", "You can't come in here"]).await?;
                            let stair_menu: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                dwarf,
                                false,
                                &[
                                    "why not?",
                                    "Oh sorry I hadn't realised it was private",
                                    "I'm bigger than you let me by",
                                ],
                            )
                            .await?;
                            //do not send over
                            if stair_menu == 0 {
                                npcsay(cx, Some(player), dwarf, &["Why not?"]).await?;
                                self.go_down_dialogue(cx, player, dwarf).await?;
                            } else if stair_menu == 1 {
                                say(cx, Some(player), dwarf, &["Oh sorry I hadn't realised it was private"]).await?;
                            } else if stair_menu == 2 {
                                say(cx, Some(player), dwarf, &["I'm bigger than you", "Let me by"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    dwarf,
                                    &["Go away", "You're not going to bully your way in here"],
                                )
                                .await?;
                            }
                        } else {
                            self.mountain_dwarf_dialogue(cx, player, dwarf).await?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for FishingContest {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        // joshua and big dave were not interested in talking directly
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::MOUNTAIN_DWARF.id(),
                NpcId::BONZO.id(),
                NpcId::SINISTER_STRANGER.id(),
                NpcId::GRANDPA_JACK.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::MOUNTAIN_DWARF.id() {
                self.mountain_dwarf_dialogue(cx, player, Some(n)).await?;
            } else if n.get_id(cx)? == NpcId::BONZO.id() {
                self.bonzo_dialogue(cx, player, Some(n), true).await?;
            } else if n.get_id(cx)? == NpcId::SINISTER_STRANGER.id() {
                self.sinister_dialogue(cx, player, n, -1).await?;
            } else if n.get_id(cx)? == NpcId::GRANDPA_JACK.id() {
                self.grandpa_jack_dialogue(cx, player, n).await?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for FishingContest {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == SceneryId::VINE_RED_FISHING_CONTEST.id())
            || (obj.get_id(cx)? == SceneryId::PIPE_FISHING_CONTEST.id()));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == SceneryId::VINE_RED_FISHING_CONTEST.id())
                && (item.get_catalog_id(cx)? == ItemId::SPADE.id())
            {
                // teleport coords:
                // 567, 451
                mes(cx, &["you dig in amoungst the vines"])?;
                delay(cx, 3).await?;
                mes(cx, &["You find a red vine worm"])?;
                delay(cx, 3).await?;
                give(cx, Some(player), ItemId::RED_VINE_WORMS.id(), 1)?;
            } else if (obj.get_id(cx)? == SceneryId::PIPE_FISHING_CONTEST.id())
                && (item.get_catalog_id(cx)? == ItemId::GARLIC.id())
            {
                let sinister: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::SINISTER_STRANGER.id(), 10)?;
                let bonzo: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::BONZO.id(), 15)?;
                //stashing garlics in pipes should not check if other
                //garlics have been stashed
                mes(cx, &["You stash the garlic in the pipe"])?;
                delay(cx, 3).await?;
                // The garlic may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::GARLIC.id())?))? == ((-1) as i64)
                {
                    return Ok(());
                }
                if player.get_cache(cx)?.has_key(cx, Some("paid_contest_fee"))?
                    && (!player.get_cache(cx)?.has_key(cx, Some("garlic_activated"))?)
                {
                    if sinister.is_some() {
                        npcsay(
                            cx,
                            Some(player),
                            sinister,
                            &["Arrgh what is that ghastly smell", "I think I will move over here instead"],
                        )
                        .await?;
                        nn(&sinister)?.teleport(cx, 570, 495)?;
                    }
                    if bonzo.is_some() {
                        npcsay(cx, Some(player), bonzo, &["Hmm you'd better go and take the area by the pipes then"])
                            .await?;
                    }
                    player.message(cx, Some("Your fishing competition spot has been moved to beside the pipes"))?;
                }
                if !player.get_cache(cx)?.has_key(cx, Some("garlic_activated"))? {
                    player.get_cache(cx)?.store(cx, Some("garlic_activated"), true)?;
                }
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for FishingContest {
    fn block_use_npc(&self, cx: &Cx, player: Player, n: Npc, i: Item) -> Result<bool> {
        //garlic on sinister stranger
        return Ok((n.get_id(cx)? == NpcId::SINISTER_STRANGER.id()) && (i.get_catalog_id(cx)? == ItemId::GARLIC.id()));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, i: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (n.get_id(cx)? == NpcId::SINISTER_STRANGER.id()) && (i.get_catalog_id(cx)? == ItemId::GARLIC.id()) {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "urrggh get zat horrible ving avay from me",
                        "How do people like to eat that stuff",
                        "I can't stand even to be near it for ten seconds",
                    ],
                )
                .await?;
            }
            Ok(())
        })
    }
}
pub struct SINISTER {
    me: Weak<SINISTER>,
}
impl SINISTER {
    pub const FISHING: i32 = 0;
    pub const VAMPIRE: i32 = 1;
    pub fn new(cx: &Cx) -> Result<Rc<SINISTER>> {
        Ok(Rc::new_cyclic(|me| SINISTER { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SINISTER> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
