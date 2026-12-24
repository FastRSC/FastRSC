// Translated from fastrsc/content/plugins/retro/npcs/Guide.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Guide {
    me: Weak<Guide>,
}
impl Guide {
    pub fn new(cx: &Cx) -> Result<Rc<Guide>> {
        Ok(Rc::new_cyclic(|me| Guide { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Guide> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn guide_dialogue(&self, cx: &Cx, player: Player, npc: Npc, c_id: i32) -> Result<()> {
        if (npc.get_id(cx)? == NpcId::GUIDE.id()) || (npc.get_id(cx)? == NpcId::GUIDE_FEMALE.id()) {
            match c_id {
                GUIDE::WHERE_START => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "You are at Lumbridge castle.",
                            "There are not many creatures close to here that will attack you,",
                            "but there are always some.",
                            "When you go further away from the castle you will meet tougher",
                            "and stronger creatures, some will attack you if you go too close.",
                        ],
                    )
                    .await?;
                    let opt_start: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(npc),
                        false,
                        &[
                            "Are there any quests near here, and what will I need?",
                            "What are the best places to go to?",
                            "What are all the people and creatures around here? What do they do?",
                            "How do I become a better warrior?",
                        ],
                    )
                    .await?;
                    if opt_start == 0 {
                        say(cx, Some(player), Some(npc), &["Are there any quests near here, and what will I need?"])
                            .await?;
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::QUESTS_NEARBY)).await?;
                    } else if opt_start == 1 {
                        say(cx, Some(player), Some(npc), &["What are the best places to go to?"]).await?;
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::PLACES_TO_GO)).await?;
                    } else if opt_start == 2 {
                        say(
                            cx,
                            Some(player),
                            Some(npc),
                            &["What are all the people and creatures around here?", "What do they do?"],
                        )
                        .await?;
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::PEOPLE_AND_CREATURES)).await?;
                    } else if opt_start == 3 {
                        say(cx, Some(player), Some(npc), &["How do I become a better warrior?"]).await?;
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::GOOD_WARRIOR)).await?;
                    }
                }
                GUIDE::GOOD_WARRIOR => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "To be a good warrior takes practice, and good equipment.",
                            "Skill is only gained by fighting.",
                            "The more you win fights, the better you will become.",
                            "The tougher the fights you win, the quicker you will progress.",
                        ],
                    )
                    .await?;
                    let opt_warrior: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "How can I improve my weapons and my armour?",
                            "How can I choose who is best to fight?",
                            "What other skills will help me fight well?",
                            "How can I avoid dying?",
                        ],
                    )
                    .await?;
                    if opt_warrior == 0 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::IMPROVE_WEAPS_N_ARMOUR)).await?;
                    } else if opt_warrior == 1 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::BEST_TO_FIGHT)).await?;
                    } else if opt_warrior == 2 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::SKILLS_HELP)).await?;
                    } else if opt_warrior == 3 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::AVOID_DYING)).await?;
                    }
                }
                GUIDE::GETTING_KILLED => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "You are probably attacking people that are too strong for you.",
                            "Or going too near to dangerous creatures",
                        ],
                    )
                    .await?;
                    let opt_killed: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "How can I avoid dying?",
                            "How can I see who is best to attack?",
                            "What is my strength, and how can I improve it?",
                            "You have been a great help, thankyou",
                        ],
                    )
                    .await?;
                    if opt_killed == 0 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::AVOID_DYING)).await?;
                    } else if opt_killed == 1 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::BEST_TO_ATTACK)).await?;
                    } else if opt_killed == 2 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::IMPROVE_STRENGTH)).await?;
                    } else if opt_killed == 3 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::BEEN_GREAT_HELP)).await?;
                    }
                }
                GUIDE::QUESTS_NEARBY => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "A quest is simply a task to help someone or to prove your strength",
                            "There are a few quests near here to be done.",
                            "If you complete the quests you can gain experience and treasure",
                            "To find a quest, talk to anyone you can.",
                            "There are some items about that will help you too.",
                        ],
                    )
                    .await?;
                    let opt_quests: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(npc),
                        false,
                        &[
                            "What are the best places to go to?",
                            "What are all the people and creatures around here? What do they do?",
                            "How do I become a better warrior?",
                            "How can I avoid dying?",
                        ],
                    )
                    .await?;
                    if opt_quests == 0 {
                        say(cx, Some(player), Some(npc), &["What are the best places to go to?"]).await?;
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::PLACES_TO_GO)).await?;
                    } else if opt_quests == 1 {
                        say(
                            cx,
                            Some(player),
                            Some(npc),
                            &["What are all the people and creatures around here?", "What do they do?"],
                        )
                        .await?;
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::PEOPLE_AND_CREATURES)).await?;
                    } else if opt_quests == 2 {
                        say(cx, Some(player), Some(npc), &["How do I become a better warrior?"]).await?;
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::GOOD_WARRIOR)).await?;
                    } else if opt_quests == 3 {
                        say(cx, Some(player), Some(npc), &["How can I avoid dying?"]).await?;
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::AVOID_DYING)).await?;
                    }
                }
                GUIDE::PLACES_TO_GO => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "The city of Varrock is the main trading and living place.",
                            "It is where you can get anything you can afford,",
                            "but be careful, there are thieves and worse in Varrock",
                            "Eventually, all roads lead to the city.",
                            "There is a farm on the way to Varrock, just don't annoy the farmer!",
                            "There is a store near here that can sell you basic items.",
                            "The store is always open, so you can buy when you need something",
                            "There is a church, A mill, a graveyard, and a few other places to go",
                            "very close to here. You should find something useful in most of them",
                        ],
                    )
                    .await?;
                    let opt_places: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(npc),
                        false,
                        &[
                            "Are there any quests near here, and what will I need?",
                            "What are all the people and creatures around here? What do they do?",
                            "How do I become a better warrior?",
                            "How can I avoid dying?",
                        ],
                    )
                    .await?;
                    if opt_places == 0 {
                        say(cx, Some(player), Some(npc), &["Are there any quests near here, and what will I need?"])
                            .await?;
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::QUESTS_NEARBY)).await?;
                    } else if opt_places == 1 {
                        say(
                            cx,
                            Some(player),
                            Some(npc),
                            &["What are all the people and creatures around here?", "What do they do?"],
                        )
                        .await?;
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::PEOPLE_AND_CREATURES)).await?;
                    } else if opt_places == 2 {
                        say(cx, Some(player), Some(npc), &["How do I become a better warrior?"]).await?;
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::GOOD_WARRIOR)).await?;
                    } else if opt_places == 3 {
                        say(cx, Some(player), Some(npc), &["How can I avoid dying?"]).await?;
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::AVOID_DYING)).await?;
                    }
                }
                GUIDE::PEOPLE_AND_CREATURES => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Some characters here are other games players,",
                            "Some are creatures and people that live in runescape",
                            "You can talk and trade and fight with most of them, if you want to",
                        ],
                    )
                    .await?;
                    let opt_people: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "Why would I want to fight?",
                            "Would I benefit from speaking to other players?",
                            "Should I attack the other players?",
                            "How do I become a better warrior?",
                        ],
                    )
                    .await?;
                    if opt_people == 0 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::WHY_FIGHT)).await?;
                    } else if opt_people == 1 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::SPEAK_PLAYERS)).await?;
                    } else if opt_people == 2 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::ATTACK_PLAYERS)).await?;
                    } else if opt_people == 3 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::GOOD_WARRIOR)).await?;
                    }
                }
                GUIDE::IMPROVE_WEAPS_N_ARMOUR => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "To get better armour and weapons you will need to visit the stores.",
                            "In Varrock there are many weapon and armour makers who will sell to you.",
                            "They will also buy any weapons and armour you do not need,",
                            "so keep any you want to sell.",
                        ],
                    )
                    .await?;
                    let opt_weaps: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "How can I choose who is best to fight?",
                            "What other skills will help me fight well?",
                            "How can I avoid dying?",
                            "Thanks, I just want to go kill things now",
                        ],
                    )
                    .await?;
                    if opt_weaps == 0 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::BEST_TO_FIGHT)).await?;
                    } else if opt_weaps == 1 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::SKILLS_HELP)).await?;
                    } else if opt_weaps == 2 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::AVOID_DYING)).await?;
                    } else if opt_weaps == 3 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::KILL_THINGS_NOW)).await?;
                    }
                }
                GUIDE::BEST_TO_FIGHT => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Be careful that you do not fight anyone too strong.",
                            "The Palace guards around here are very tough for beginners,",
                            "They will probably kill you instantly. Better to fight weaker people.",
                            "There are some goblins just over the bridge that are not too tough",
                            "Mind you, some goblins are strong. Always check the strength",
                            "You can always run away, providing you have time to before you die.",
                        ],
                    )
                    .await?;
                    let opt_fight: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "How can I improve my weapons and my armour?",
                            "What other skills will help me fight well?",
                            "How can I avoid dying?",
                            "Thanks, I just want to go kill things now",
                        ],
                    )
                    .await?;
                    if opt_fight == 0 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::IMPROVE_WEAPS_N_ARMOUR)).await?;
                    } else if opt_fight == 1 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::SKILLS_HELP)).await?;
                    } else if opt_fight == 2 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::AVOID_DYING)).await?;
                    } else if opt_fight == 3 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::KILL_THINGS_NOW)).await?;
                    }
                }
                GUIDE::SKILLS_HELP => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "If you really want to be a good warrior,",
                            "you will find other skills are useful.",
                            "If you improve your magic you will find many battle spells",
                            "Cooking is also a good skill to have.",
                            "As feeding yourself will make you stronger when you need it.",
                            "If you can make your own weapons then you will find it much cheaper.",
                        ],
                    )
                    .await?;
                    let opt_skills: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "How can I improve my weapons and my armour?",
                            "How can I choose who is best to fight?",
                            "How can I avoid dying?",
                            "Thanks, I just want to go kill things now",
                        ],
                    )
                    .await?;
                    if opt_skills == 0 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::IMPROVE_WEAPS_N_ARMOUR)).await?;
                    } else if opt_skills == 1 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::BEST_TO_FIGHT)).await?;
                    } else if opt_skills == 2 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::AVOID_DYING)).await?;
                    } else if opt_skills == 3 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::KILL_THINGS_NOW)).await?;
                    }
                }
                GUIDE::AVOID_DYING => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "To start with, the castle area is safe",
                            "If you venture out, check your map for other creatures close",
                            "And if you think they may attack, move away",
                            "You will find which creatures and people attack, and which don't",
                            "If you get attacked, try to run back where you came from",
                            "most creatures won't chase you outside their own area",
                        ],
                    )
                    .await?;
                    let opt_dying: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "How can I see who is best to attack?",
                            "What is my strength, and how can I improve it?",
                            "You have been a great help, thankyou",
                        ],
                    )
                    .await?;
                    if opt_dying == 0 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::BEST_TO_ATTACK)).await?;
                    } else if opt_dying == 1 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::IMPROVE_STRENGTH)).await?;
                    } else if opt_dying == 2 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::BEEN_GREAT_HELP)).await?;
                    }
                }
                GUIDE::BEST_TO_ATTACK => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "When you put the mouse over a character, see if you can attack.",
                            "If the attack choice is red then it will be hard to win.",
                            "If the attack is green You should win unless you are already injured,",
                            "Try the goblins over the bridge, most people can beat them",
                            "Just be sure you are wearing your armour and wielding your best weapon",
                        ],
                    )
                    .await?;
                    let opt_attack: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "How can I avoid dying?",
                            "What is my strength, and how can I improve it?",
                            "You have been a great help, thankyou",
                        ],
                    )
                    .await?;
                    if opt_attack == 0 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::AVOID_DYING)).await?;
                    } else if opt_attack == 1 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::IMPROVE_STRENGTH)).await?;
                    } else if opt_attack == 2 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::BEEN_GREAT_HELP)).await?;
                    }
                }
                GUIDE::IMPROVE_STRENGTH => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "When you fight, your hit level is displayed in green over your head",
                            "This is your hit level, as in the statistics box",
                            "When you get injured, this will get lower. It will rise again",
                            "if you stay out of trouble. Eating will also help it return",
                            "As you win more fights, your hit level will increase",
                        ],
                    )
                    .await?;
                    let opt_strength: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "How can I avoid dying?",
                            "How can I see who is best to attack?",
                            "You have been a great help, thankyou",
                        ],
                    )
                    .await?;
                    if opt_strength == 0 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::AVOID_DYING)).await?;
                    } else if opt_strength == 1 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::BEST_TO_ATTACK)).await?;
                    } else if opt_strength == 2 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::BEEN_GREAT_HELP)).await?;
                    }
                }
                GUIDE::BEEN_GREAT_HELP => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["Go and use what you have learnt", "Soon you will be swarming the dungeons with the boldest"],
                    )
                    .await?;
                }
                GUIDE::WHY_FIGHT => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "If you fight when you can win, and search everywhere you go,",
                            "you will find your strength and treasure will increase.",
                            "Many characters drop treasure as they die.",
                        ],
                    )
                    .await?;
                    let opt_why_fight: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "Would I benefit from speaking to other players?",
                            "Should I attack the other players?",
                            "How do I become a better warrior?",
                            "How can I avoid dying?",
                        ],
                    )
                    .await?;
                    if opt_why_fight == 0 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::SPEAK_PLAYERS)).await?;
                    } else if opt_why_fight == 1 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::ATTACK_PLAYERS)).await?;
                    } else if opt_why_fight == 2 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::GOOD_WARRIOR)).await?;
                    } else if opt_why_fight == 3 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::AVOID_DYING)).await?;
                    }
                }
                GUIDE::SPEAK_PLAYERS => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "You can type to speak to other players. Anyone close to you will hear.",
                            "Just be careful about paying for player advice, Its not usually worth it.",
                            "You can spot the real players because you can trade directly with them.",
                            "Other players will have knowledge of the game, many will be happy to help",
                        ],
                    )
                    .await?;
                    let opt_speak: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "Why would I want to fight?",
                            "Should I attack the other players?",
                            "How do I become a better warrior?",
                            "How can I avoid dying?",
                        ],
                    )
                    .await?;
                    if opt_speak == 0 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::WHY_FIGHT)).await?;
                    } else if opt_speak == 1 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::ATTACK_PLAYERS)).await?;
                    } else if opt_speak == 2 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::GOOD_WARRIOR)).await?;
                    } else if opt_speak == 3 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::AVOID_DYING)).await?;
                    }
                }
                GUIDE::ATTACK_PLAYERS => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "To be fair, you cannot attack just any of the other players",
                            "You can fight with people about the same strength as you, and anyone tougher",
                            "If you die, you lose everything in your back pack,",
                            "so do not be persuaded to attack any player who asks you to",
                            "They will just be after your treasure. You can't run away immediately",
                        ],
                    )
                    .await?;
                    let opt_attack_p: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "Why would I want to fight?",
                            "Would I benefit from speaking to other players?",
                            "How do I become a better warrior?",
                            "How can I avoid dying?",
                        ],
                    )
                    .await?;
                    if opt_attack_p == 0 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::WHY_FIGHT)).await?;
                    } else if opt_attack_p == 1 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::SPEAK_PLAYERS)).await?;
                    } else if opt_attack_p == 2 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::GOOD_WARRIOR)).await?;
                    } else if opt_attack_p == 3 {
                        Box::pin(self.guide_dialogue(cx, player, npc, GUIDE::AVOID_DYING)).await?;
                    }
                }
                GUIDE::KILL_THINGS_NOW => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Okay, just take care of yourself.",
                            "However tough you get, there is always something tougher",
                        ],
                    )
                    .await?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}
impl TalkNpcTrigger for Guide {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(npc), &["Hello Adventurer, can I guide you on your journeys?"]).await?;
            let option: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(npc),
                false,
                &[
                    "I just got here, where should I start?",
                    "I just want to fight, how can I be a good warrior?",
                    "I keep getting killed. It's annoying me. What should I do?",
                    "I am happy to just try things on my own, thanks",
                ],
            )
            .await?;
            // do not send over
            if option == 0 {
                say(cx, Some(player), Some(npc), &["I just got here, where should I start?"]).await?;
                self.guide_dialogue(cx, player, npc, GUIDE::WHERE_START).await?;
            } else if option == 1 {
                say(cx, Some(player), Some(npc), &["How do I become a better warrior?"]).await?;
                self.guide_dialogue(cx, player, npc, GUIDE::GOOD_WARRIOR).await?;
            } else if option == 2 {
                // https://web.archive.org/web/20010805112653/http://runescapeplace.homestead.com:80/files/0101rune.jpg
                // this line of dialogue got slightly revised grammar
                say(cx, Some(player), Some(npc), &["I keep getting killed. It's annoying me. What should I do?"])
                    .await?;
                self.guide_dialogue(cx, player, npc, GUIDE::GETTING_KILLED).await?;
            } else if option == 3 {
                say(cx, Some(player), Some(npc), &["I am happy to just try things on my own, thanks"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["I wish you luck on your travels, adventurer", "I am usually here if you think I can help you"],
                )
                .await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::GUIDE.id()) || (npc.get_id(cx)? == NpcId::GUIDE_FEMALE.id()));
    }
}
pub struct GUIDE {
    me: Weak<GUIDE>,
}
impl GUIDE {
    pub const WHERE_START: i32 = 0;
    pub const GOOD_WARRIOR: i32 = 1;
    pub const GETTING_KILLED: i32 = 2;
    pub const QUESTS_NEARBY: i32 = 3;
    pub const PLACES_TO_GO: i32 = 4;
    pub const PEOPLE_AND_CREATURES: i32 = 5;
    pub const IMPROVE_WEAPS_N_ARMOUR: i32 = 6;
    pub const BEST_TO_FIGHT: i32 = 7;
    pub const SKILLS_HELP: i32 = 8;
    pub const AVOID_DYING: i32 = 9;
    pub const BEST_TO_ATTACK: i32 = 10;
    pub const IMPROVE_STRENGTH: i32 = 11;
    pub const BEEN_GREAT_HELP: i32 = 12;
    pub const WHY_FIGHT: i32 = 13;
    pub const SPEAK_PLAYERS: i32 = 14;
    pub const ATTACK_PLAYERS: i32 = 15;
    pub const KILL_THINGS_NOW: i32 = 16;
    pub fn new(cx: &Cx) -> Result<Rc<GUIDE>> {
        Ok(Rc::new_cyclic(|me| GUIDE { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GUIDE> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
