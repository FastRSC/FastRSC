// Translated from fastrsc/content/plugins/authentic/npcs/ardougne/west/Mourner.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Mourner {
    me: Weak<Mourner>,
}
impl Mourner {
    pub const MOURNER_444: i32 = NpcId::MOURNER_BYALRENA.id();
    pub const MOURNER_491: i32 = NpcId::MOURNER_BYENTRANCE2.id();
    pub const MOURNER_451: i32 = NpcId::MOURNER_BYENTRANCE.id();
    pub const MOURNER_445: i32 = NpcId::MOURNER_WESTARDOUGNE.id();
    pub const HEAD_MOURNER: i32 = NpcId::HEAD_MOURNER.id();
    pub const DOOR_MOURNER: i32 = NpcId::MOURNER_DOOR.id();
    pub const ATTACK_MOURNER: i32 = NpcId::MOURNER_ATTACK.id();
    pub const ILL_MOURNER: i32 = NpcId::MOURNER_ILL.id();
    pub fn new(cx: &Cx) -> Result<Rc<Mourner>> {
        Ok(Rc::new_cyclic(|me| Mourner { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Mourner> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn head_mourner_dialogue(&self, cx: &Cx, player: Player, n: Npc, chosen_option: i32) -> Result<()> {
        if chosen_option == 0 {
            say(cx, Some(player), Some(n), &["I need clearance to enter a plague house"]).await?;
            say(cx, Some(player), Some(n), &["It's in the southeast corner of west ardougne"]).await?;
            npcsay(cx, Some(player), Some(n), &["You must be nuts, absolutely not"]).await?;
            let submenu: i32 = multi(
                cx,
                player,
                Some(n),
                &["There's a kidnap victim inside", "I've got a gasmask though", "Yes I'm utterly crazy"],
            )
            .await?;
            if submenu == 0 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Well they're as good as dead already then", "No point trying to save them"],
                )
                .await?;
            } else if submenu == 1 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["It's not regulation", "Anyway you're not properly trained to deal with the plague"],
                )
                .await?;
                say(cx, Some(player), Some(n), &["How do I get trained"]).await?;
                npcsay(cx, Some(player), Some(n), &["It requires a strict 18 months of training"]).await?;
                say(cx, Some(player), Some(n), &["I don't have that sort of time"]).await?;
            } else if submenu == 2 {
                npcsay(cx, Some(player), Some(n), &["You waste my time", "I have much work to do"]).await?;
            }
        } else if chosen_option == 1 {
            say(cx, Some(player), Some(n), &["So what's a mourner?"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "We're working for King Luthas of East ardougne",
                    "Trying to contain the accursed plague sweeping west Ardougne",
                    "We also do our best to ease these peoples suffering",
                    "We're nicknamed mourners",
                    "because we spend a lot of time at plague victims funerals",
                    "no one else is allowed to risk the funerals",
                    "It's a demanding job",
                    "And we get little thanks from the people here",
                ],
            )
            .await?;
        } else if chosen_option == 2 {
            say(cx, Some(player), Some(n), &["I've not got the plague though"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Can't risk you being a carrier",
                    "that protective clothing you have",
                    "isn't regulation issue",
                    "It won't meet safety standards",
                ],
            )
            .await?;
        } else if chosen_option == 3 {
            say(cx, Some(player), Some(n), &["I'm looking for a woman named Elena"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "ah yes I've heard of her",
                    "A missionary I believe",
                    "She must be mad coming over here voluntarily",
                    "I hear rumours she has probably caught the plague now",
                    "Very tragic stupid waste of life",
                ],
            )
            .await?;
        }
        Ok(())
    }
}
impl TalkNpcTrigger for Mourner {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == Mourner::MOURNER_444 {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PLAGUE_CITY)? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Do you a have problem traveller?"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["no i just wondered why your wearing that outfit", "is it fancy dress?"],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["no it's for protection"]).await?;
                        say(cx, Some(player), Some(n), &["protection from what"]).await?;
                        npcsay(cx, Some(player), Some(n), &["the plague of course"]).await?;
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["what do you want?"]).await?;
                        let mut menu: i32 =
                            multi(cx, player, Some(n), &["who are you?", "nothing just being polite"]).await?;
                        if menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I'm a mourner",
                                    "it's my job to help heal the plague victims of west ardougne",
                                    "and to make sure the disease is contained",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["who pays you?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["we feel as the kings henchmen it's our duty to help the people of ardougne"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["very noble of you"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "if you come down with any symptoms such as a flu or nightmares",
                                    "let me know immediately",
                                ],
                            )
                            .await?;
                        } else if menu == 1 {
                            npcsay(cx, Some(player), Some(n), &["hmm ok then", "be on your way"]).await?;
                        }
                    }
                    2 => {
                        if player.get_cache(cx)?.has_key(cx, Some("soil_soften"))? {
                            say(cx, Some(player), Some(n), &["hello"]).await?;
                            npcsay(cx, Some(player), Some(n), &["what are you up to with old man Edmond?"]).await?;
                            say(cx, Some(player), Some(n), &["nothing, we've just been chatting"]).await?;
                            npcsay(cx, Some(player), Some(n), &["what about, his daughter?"]).await?;
                            say(cx, Some(player), Some(n), &["oh, you know about that then"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "we know about everything that goes on in ardougne",
                                    "we have to if we are to contain the plague",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["have you seen his daughter recently"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "i imagine she's caught the plague",
                                    "either way she won't be allowed out of west Ardougne",
                                    "The risk is to great",
                                ],
                            )
                            .await?;
                            return Ok(());
                        }
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["are you ok"]).await?;
                        say(cx, Some(player), Some(n), &["yes I'm fine thanks"]).await?;
                        npcsay(cx, Some(player), Some(n), &["have you experienced any plague symptoms?"]).await?;
                        let menu_opt: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &[
                                "What are the symptoms?",
                                "No i feel fine",
                                "No, but tell me where did the plague come from?",
                            ],
                        )
                        .await?;
                        //do not send over
                        if menu_opt == 0 {
                            say(cx, Some(player), Some(n), &["What are the symptoms?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "firstly you'll come down with a heavy flu",
                                    "this is usually followed by horrifying nightmares",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["i used to have nightmares when i was younger"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "not like these i assure you",
                                    "soon after a thick black liquid will seep from your nose and eyes",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["yuck!"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["when it get's to this stage there's nothing we can do for you"],
                            )
                            .await?;
                        } else if menu_opt == 1 {
                            say(cx, Some(player), Some(n), &["no i feel fine"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["well if you take a turn for the worse let me know straight away"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["can you cure it then?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["no", "but you will have to be treated"]).await?;
                            say(cx, Some(player), Some(n), &["treated?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "we have to take measures to contain the disease",
                                    "that's why you must let us know immediately if you take a turn for the worst",
                                ],
                            )
                            .await?;
                        } else if menu_opt == 2 {
                            say(cx, Some(player), Some(n), &["no, but tell me where did the plague come from"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "many put it down to the low living standards of the west ardougnians",
                                    "however this is not the case",
                                    "the truth is the king Tyras of west ardougne",
                                    "unknowingly brought the plague into his kingdom",
                                    "when returning from one of his visits to the darklands in the north west",
                                ],
                            )
                            .await?;
                        }
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["been digging have we?"]).await?;
                        say(cx, Some(player), Some(n), &["what do you mean!"]).await?;
                        npcsay(cx, Some(player), Some(n), &["your hands are covered in mud"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["oh that", "I've just been helping Edmond with his allotment"],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["funny, you don't look like the gardening type"]).await?;
                        say(cx, Some(player), Some(n), &["oh no, i love gardening", "it's my favourite pass time"])
                            .await?;
                    }
                    4 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["what are you up to?"]).await?;
                        say(cx, Some(player), Some(n), &["what do you mean?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["you and that Edmond fella", "you're looking very suspicious"],
                        )
                        .await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["we're just gardening", "have you heard any news about west ardougne?"],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "just the usual",
                                "everyone's sick or dying",
                                "I'm furious at king tyras for bringing this plague to our lands",
                            ],
                        )
                        .await?;
                    }
                    5 | 6 | 7 | 8 | 9 | 10 | 11 | -1 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["what are you up to?"]).await?;
                        say(cx, Some(player), Some(n), &["nothing"]).await?;
                        npcsay(cx, Some(player), Some(n), &["i don't trust you"]).await?;
                        say(cx, Some(player), Some(n), &["you don't have to"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["if i find that you attempting to cross the wall", "I'll make sure you never return"],
                        )
                        .await?;
                    }
                    _ => {}
                }
            }
            if n.get_id(cx)? == Mourner::MOURNER_451 {
                let mut menu: i32 = 0;
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PLAGUE_CITY)? {
                    0 | 1 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["can I help you?"]).await?;
                        say(cx, Some(player), Some(n), &["what are you doing?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["I'm guarding the border to west ardougne", "no one except us mourners can pass through"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["why?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["the plague of course", "we can't risk cross contamination"],
                        )
                        .await?;
                        menu = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &[
                                "What brought the plague to ardougne?",
                                "What are the symptoms of the plague?",
                                "Ok then see you around",
                            ],
                        )
                        .await?;
                        //do not send over
                        if menu == 0 {
                            say(cx, Some(player), Some(n), &["what brought the plague to ardougne?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "it's all down to king tyras of west ardougne",
                                    "rather than protecting his people",
                                    "he spends his time in the lands to the west",
                                    "when he returned last he brought the plague with him",
                                    "then left before the problem became serious",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["does he know how bad the situation is now?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "if he did he wouldn't care",
                                    "i believe he wants his people to suffer",
                                    "he's an evil man",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["isn't that treason?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["he's not my king"]).await?;
                        } else if menu == 1 {
                            say(cx, Some(player), Some(n), &["what are the symptoms of the plague?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "the first signs are typical flu symptoms",
                                    "these tend to be followed by severe nightmares",
                                    "horrifying hallucinations which drive many to madness",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["sounds nasty"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "it gets worse",
                                    "next the victims blood supply changes into a thick black tar like liquid",
                                    "at this point they're past help",
                                    "their skin is cold to the touch",
                                    "the victim is now brain dead",
                                    "their body however lives on driven by the virus",
                                    "roaming like a zombie",
                                    "spreading itself further wherever possible",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["I think I've heard enough"]).await?;
                        } else if menu == 2 {
                            say(cx, Some(player), Some(n), &["ok then see you around"]).await?;
                            npcsay(cx, Some(player), Some(n), &["maybe"]).await?;
                        }
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["can i help you?"]).await?;
                        say(cx, Some(player), Some(n), &["just being polite"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I'm not here to chat",
                                "sorry, what is it you do?",
                                "i protect people like you from the plague",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["how?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["by making sure no one crosses the wall"]).await?;
                        say(cx, Some(player), Some(n), &["what if they do"]).await?;
                        npcsay(cx, Some(player), Some(n), &["then they must be treated immediately"]).await?;
                        say(cx, Some(player), Some(n), &["treated?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["any west ardougnians which cross the wall", "must be detained and disposed of safely"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["sound's like nasty work"]).await?;
                        npcsay(cx, Some(player), Some(n), &["some find it hard", "personally i quite enjoy it"])
                            .await?;
                        menu = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &[
                                "what brought the plague to ardougne",
                                "what are the symptoms of the plague",
                                "you're a very sick man",
                            ],
                        )
                        .await?;
                        //not actually known but guessed
                        if menu == 0 {
                            say(cx, Some(player), Some(n), &["what brought the plague to ardougne?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "it's all down to king tyras of west ardougne",
                                    "rather than protecting his people",
                                    "he spends his time in the lands to the west",
                                    "when he returned last he brought the plague with him",
                                    "then left before the problem became serious",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["does he know how bad the situation is now?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "if he did he wouldn't care",
                                    "i believe he wants his people to suffer",
                                    "he's an evil man",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["isn't that treason?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["he's not my king"]).await?;
                        } else if menu == 1 {
                            say(cx, Some(player), Some(n), &["what are the symptoms of the plague?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "the first signs are typical flu symptoms",
                                    "these tend to be followed by severe nightmares",
                                    "horrifying hallucinations which drive many to madness",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["sounds nasty"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "it gets worse",
                                    "next the victims blood supply changes into a thick black tar like liquid",
                                    "at this point they're past help",
                                    "their skin is cold to the touch",
                                    "the victim is now brain dead",
                                    "their body however lives on driven by the virus",
                                    "roaming like a zombie",
                                    "spreading itself further wherever possible",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["I think I've heard enough"]).await?;
                        } else if menu == 2 {
                            say(cx, Some(player), Some(n), &["you're a very sick man"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["What? I'm pretty sure I haven't caught the plague yet"],
                            )
                            .await?;
                        }
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["what do you want"]).await?;
                        say(cx, Some(player), Some(n), &["so how did you get into this line of work?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["as king lanthas's henchmen", "it is our duty to protect his people"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["i thought that was the job of the paladins"]).await?;
                        npcsay(cx, Some(player), Some(n), &["their swords and armour have no effect on the plague"])
                            .await?;
                        menu = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &[
                                "what brought the plague to ardougne?",
                                "what are the symptoms of the plague?",
                                "well keep up the good work",
                            ],
                        )
                        .await?;
                        //not actually known but possible
                        if menu == 0 {
                            say(cx, Some(player), Some(n), &["what brought the plague to ardougne?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "it's all down to king tyras of west ardougne",
                                    "rather than protecting his people",
                                    "he spends his time in the lands to the west",
                                    "when he returned last he brought the plague with him",
                                    "then left before the problem became serious",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["does he know how bad the situation is now?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "if he did he wouldn't care",
                                    "i believe he wants his people to suffer",
                                    "he's an evil man",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["isn't that treason?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["he's not my king"]).await?;
                        } else if menu == 1 {
                            say(cx, Some(player), Some(n), &["what are the symptoms of the plague?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "the first signs are typical flu symptoms",
                                    "these tend to be followed by severe nightmares",
                                    "horrifying hallucinations which drive many to madness",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["sounds nasty"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "it gets worse",
                                    "next the victims blood supply changes into a thick black tar like liquid",
                                    "at this point they're past help",
                                    "their skin is cold to the touch",
                                    "the victim is now brain dead",
                                    "their body however lives on driven by the virus",
                                    "roaming like a zombie",
                                    "spreading itself further wherever possible",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["I think I've heard enough"]).await?;
                        } else if menu == 2 {
                            say(cx, Some(player), Some(n), &["well keep up the good work"]).await?;
                            npcsay(cx, Some(player), Some(n), &["will do"]).await?;
                        }
                    }
                    4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | -1 => {
                        say(cx, Some(player), Some(n), &["hi"]).await?;
                        npcsay(cx, Some(player), Some(n), &["what are you up to?"]).await?;
                        say(cx, Some(player), Some(n), &["just sight seeing"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["this is no place for sight seeing", "don't you know there's been a plague outbreak?"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["yes i had heard"]).await?;
                        npcsay(cx, Some(player), Some(n), &["then i suggest you leave as soon as you can"]).await?;
                        menu = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &[
                                "What brought the plague to ardougne?",
                                "What are the symptoms of the plague?",
                                "thanks for the advice",
                            ],
                        )
                        .await?;
                        //do not send over
                        if menu == 0 {
                            say(cx, Some(player), Some(n), &["what brought the plague to ardougne?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "it's all down to king tyras of west ardougne",
                                    "rather than protecting his people",
                                    "he spends his time in the lands to the west",
                                    "when he returned last he brought the plague with him",
                                    "then left before the problem became serious",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["does he know how bad the situation is now?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "if he did he wouldn't care",
                                    "i believe he wants his people to suffer",
                                    "he's an evil man",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["isn't that treason?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["he's not my king"]).await?;
                        } else if menu == 1 {
                            say(cx, Some(player), Some(n), &["what are the symptoms of the plague?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "the first signs are typical flu symptoms",
                                    "these tend to be followed by severe nightmares",
                                    "horrifying hallucinations which drive many to madness",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["sounds nasty"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "it gets worse",
                                    "next the victims blood supply changes into a thick black tar like liquid",
                                    "at this point they're past help",
                                    "their skin is cold to the touch",
                                    "the victim is now brain dead",
                                    "their body however lives on driven by the virus",
                                    "roaming like a zombie",
                                    "spreading itself further wherever possible",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["I think I've heard enough"]).await?;
                        } else if menu == 2 {
                            say(cx, Some(player), Some(n), &["thanks for the advice"]).await?;
                        }
                    }
                    _ => {}
                }
            }
            if (n.get_id(cx)? == Mourner::MOURNER_445) || (n.get_id(cx)? == Mourner::HEAD_MOURNER) {
                if n.get_id(cx)? == Mourner::HEAD_MOURNER {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "How did you did get into West Ardougne?",
                            "Ah well you'll have to stay",
                            "Can't risk you spreading the plague outside",
                        ],
                    )
                    .await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "hmm how did you did get over here?",
                            "You're not one of this rabble",
                            "Ah well you'll have to stay",
                            "Can't risk you going back now",
                        ],
                    )
                    .await?;
                }
                let options: List<String> = List::new();
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PLAGUE_CITY)? >= 9)
                    && (n.get_id(cx)? == Mourner::HEAD_MOURNER)
                {
                    options.add("I need clearance to enter a plague house".to_string());
                }
                options.add("so what's a mourner?".to_string());
                options.add("I've not got the plague though".to_string());
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PLAGUE_CITY)? >= 0 {
                    options.add("I'm looking for a woman named Elena".to_string());
                }
                let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
                let mut menu: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &options.to_array_into(&final_options).to_vec(),
                )
                .await?; //do not send over
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PLAGUE_CITY)? >= 9)
                    && (n.get_id(cx)? == Mourner::HEAD_MOURNER)
                {
                    self.head_mourner_dialogue(cx, player, n, menu).await?;
                } else {
                    if menu >= 0 {
                        self.head_mourner_dialogue(cx, player, n, menu + 1).await?;
                    }
                }
            }
            if n.get_id(cx)? == Mourner::DOOR_MOURNER {
                if player.get_cache(cx)?.has_key(cx, Some("rotten_apples"))? {
                    say(cx, Some(player), Some(n), &["hello there"]).await?;
                    npcsay(cx, Some(player), Some(n), &["oh dear oh dear", "i feel terrible, i think it was the stew"])
                        .await?;
                    say(cx, Some(player), Some(n), &["you should be more careful with your ingredients"]).await?;
                    if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::DOCTORS_GOWN.id())? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "i need a doctor",
                                "the nurses' hut is to the south west",
                                "go now and bring us a doctor, that's an order",
                            ],
                        )
                        .await?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["there is one mourner who's really sick resting upstairs", "you should see to him first"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["ok i'll see what i can do"]).await?;
                    }
                } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)? != 0 {
                    say(cx, Some(player), Some(n), &["hello", "are these the mourner quarters?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["yes, why?, what do you want?"]).await?;
                    say(cx, Some(player), Some(n), &["i need to go inside"]).await?;
                    npcsay(cx, Some(player), Some(n), &["they'll be busy feasting all day"]).await?;
                    say(cx, Some(player), Some(n), &["really, even with the food shortages in west ardounge"]).await?;
                    npcsay(cx, Some(player), Some(n), &["we've no food shortage, just the civilians"]).await?;
                    let mut menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["can i join the feast?", "you should be ashamed of yourself", "well, enjoy your meal"],
                    )
                    .await?;
                    if menu == 0 {
                        npcsay(cx, Some(player), Some(n), &["don't be so obsurd"]).await?;
                        say(cx, Some(player), Some(n), &["but why not?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["because i don't like your face"]).await?;
                    } else if menu == 1 {
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["there are families here starving, you should be protecting them"],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "that sounds like a lot of hard work",
                                "i tell you what, i'll give it some consideration while i'm enjoying my stew",
                            ],
                        )
                        .await?;
                    } else if menu == 2 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "we will, oh and if you get hungry...",
                                "..there are some rotten apples around the corner - help yourself!",
                            ],
                        )
                        .await?;
                    }
                } else {
                    player.message(cx, Some("the mourner doesn't feel like talking"))?;
                }
            }
            if n.get_id(cx)? == Mourner::ATTACK_MOURNER {
                if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::DOCTORS_GOWN.id())? {
                    npcsay(cx, Some(player), Some(n), &["how did you get in here?", "this is a restricted area"])
                        .await?;
                    n.set_chasing(cx, Some(player))?;
                } else {
                    say(cx, Some(player), Some(n), &["hello"]).await?;
                    npcsay(cx, Some(player), Some(n), &["hello doc, i feel terrible", "i think it was the stew"])
                        .await?;
                    say(cx, Some(player), Some(n), &["be more careful with your ingredients next time"]).await?;
                }
            }
            if n.get_id(cx)? == Mourner::ILL_MOURNER {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)? > 4 {
                    mes(cx, &["the mourner is sick"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["he doesn't feel like talking"])?;
                    delay(cx, 3).await?;
                    return Ok(());
                }
                say(cx, Some(player), Some(n), &["hello there"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["you're here at last", "i don't know what i've eaten", "but i feel like i'm on death's door"],
                )
                .await?;
                say(cx, Some(player), Some(n), &["hmm... interesting, sounds like food poisoning"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["yes, i'd figured that out already", "what can you give me to help"],
                )
                .await?;
                let mut menu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "just hold your breath and count to ten",
                        "the best i can do is pray for you",
                        "there's nothing i can do, it's fatal",
                    ],
                )
                .await?;
                if menu == 0 {
                    npcsay(cx, Some(player), Some(n), &["what, how will that help?", "what kind of doctor are you?"])
                        .await?;
                    say(cx, Some(player), Some(n), &["erm .. i'm new, i just started"]).await?;
                    npcsay(cx, Some(player), Some(n), &["you're no doctor"]).await?;
                    n.start_combat(cx, Some(player.into()))?;
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &["prey for me?", "you're no doctor", "an impostor"]).await?;
                    n.start_combat(cx, Some(player.into()))?;
                } else if menu == 2 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["no, i'm too young to die", "i've never even had a girlfriend"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["that's life for you"]).await?;
                    npcsay(cx, Some(player), Some(n), &["wait a minute, where's your equipment?"]).await?;
                    say(cx, Some(player), Some(n), &["it's..erm , at home"]).await?;
                    npcsay(cx, Some(player), Some(n), &["you're no doctor"]).await?;
                    n.start_combat(cx, Some(player.into()))?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        if ((((((n.get_id(cx)? == Mourner::MOURNER_451) || (n.get_id(cx)? == Mourner::MOURNER_444))
            || (n.get_id(cx)? == Mourner::MOURNER_445))
            || (n.get_id(cx)? == Mourner::HEAD_MOURNER))
            || (n.get_id(cx)? == Mourner::DOOR_MOURNER))
            || (n.get_id(cx)? == Mourner::ATTACK_MOURNER))
            || (n.get_id(cx)? == Mourner::ILL_MOURNER)
        {
            return Ok(true);
        }
        return Ok(false);
    }
}
