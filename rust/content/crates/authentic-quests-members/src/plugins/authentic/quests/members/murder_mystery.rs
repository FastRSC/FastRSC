// Translated from fastrsc/content/plugins/authentic/quests/members/MurderMystery.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct MurderMystery {
    me: Weak<MurderMystery>,
}
impl MurderMystery {
    pub fn new(cx: &Cx) -> Result<Rc<MurderMystery>> {
        Ok(Rc::new_cyclic(|me| MurderMystery { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MurderMystery> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn sinclair_suspect_dialogue(cx: &Cx, player: Player, n: Npc) -> Result<()> {
        say(cx, Some(player), Some(n), &["I'm here to help the guards with their investigation"]).await?;
        if n.get_id(cx)? == NpcId::CAROL_SINCLAIR.id() {
            npcsay(cx, Some(player), Some(n), &["Well, ask what you want to know then"]).await?;
        } else if n.get_id(cx)? == NpcId::ELIZABETH_SINCLAIR.id() {
            npcsay(cx, Some(player), Some(n), &["What's so important you need to bother me with then?"]).await?;
        } else if n.get_id(cx)? == NpcId::ANNA_SINCLAIR.id() {
            npcsay(cx, Some(player), Some(n), &["Oh really? what do you want to know then?"]).await?;
        } else if n.get_id(cx)? == NpcId::FRANK_SINCLAIR.id() {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Good for you. Now what do you want?", "And can you spare me any money? I'm a little short..."],
            )
            .await?;
        } else if n.get_id(cx)? == NpcId::BOB_SINCLAIR.id() {
            npcsay(cx, Some(player), Some(n), &["I suppose I had better talk to you then."]).await?;
        } else if n.get_id(cx)? == NpcId::DAVID_SINCLAIR.id() {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["And? Make this quick, I have better things to", "do than be interrogated by halfwits all day"],
            )
            .await?;
        }
        let mut menu: i32 = 0;
        if player.get_cache(cx)?.has_key(cx, Some("poison_opt"))?
            && player.get_cache(cx)?.has_key(cx, Some("thread"))?
        {
            menu = multi(
                cx,
                player,
                Some(n),
                &[
                    "Who do you think was responsible?",
                    "Where were you when the murder happened?",
                    "Do you recognise this thread?",
                    "Why did you buy poison the other day?",
                ],
            )
            .await?;
        } else if player.get_cache(cx)?.has_key(cx, Some("poison_opt"))?
            && (!player.get_cache(cx)?.has_key(cx, Some("thread"))?)
        {
            menu = multi(
                cx,
                player,
                Some(n),
                &[
                    "Who do you think was responsible?",
                    "Where were you when the murder happened?",
                    "Why did you buy poison the other day?",
                ],
            )
            .await?;
        } else if player.get_cache(cx)?.has_key(cx, Some("thread"))? {
            menu = multi(
                cx,
                player,
                Some(n),
                &[
                    "Who do you think was responsible?",
                    "Where were you when the murder happened?",
                    "Do you recognise this thread?",
                ],
            )
            .await?;
        } else {
            menu = multi(
                cx,
                player,
                Some(n),
                &["Who do you think was responsible?", "Where were you when the murder happened?"],
            )
            .await?;
        }
        if menu == 0 {
            if n.get_id(cx)? == NpcId::CAROL_SINCLAIR.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I don't know. I think its very convenient",
                        "that you have arrived here so soon after it happened.",
                        "Maybe it was you",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::ELIZABETH_SINCLAIR.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Could have been anyone. The old man was an", "idiot. Hes been asking for it for years."],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::ANNA_SINCLAIR.id() {
                npcsay(cx, Some(player), Some(n), &["It was clearly an intruder."]).await?;
                say(cx, Some(player), Some(n), &["Well, I don't think it was"]).await?;
                npcsay(cx, Some(player), Some(n), &["It was one of our lazy servants then"]).await?;
            } else if n.get_id(cx)? == NpcId::FRANK_SINCLAIR.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I don't know.",
                        "You don't know how long it takes an inheritance",
                        "to come through do you? I could really use that",
                        "money pretty soon...",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::BOB_SINCLAIR.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I don't really care as long as noone thinks its me",
                        "Maybe that strange poison seller who headed towards the seers village.",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::DAVID_SINCLAIR.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I don't really know or care",
                        "Frankly, the old man deserved to die",
                        "There was a suspicious red headed man who came",
                        "to the house the other day selling poison now I",
                        "think about it. Last I saw he was headed towards",
                        "the tavern in the Seers village.",
                    ],
                )
                .await?;
            }
        } else if menu == 1 {
            if n.get_id(cx)? == NpcId::CAROL_SINCLAIR.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Why? Are you accusing me of something?",
                        "You seem to have a very high opinion of yourself",
                        "I was in my room if you must know, alone.",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::ELIZABETH_SINCLAIR.id() {
                npcsay(cx, Some(player), Some(n), &["I was out"]).await?;
                say(cx, Some(player), Some(n), &["Care to be any more specific?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "not really. I don't have to justify myself to the likes of you.",
                        "I know the king personally you know. Now are we finished here?",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::ANNA_SINCLAIR.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["in the library. Noone else was there so", "you'll just have to take my word for it"],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::FRANK_SINCLAIR.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I don't know, somewhere around here probably.",
                        "Could you spare me a few coins?",
                        "I'll be able to pay you double tomorrow",
                        "its just theres this poker night tonight in town...",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::BOB_SINCLAIR.id() {
                npcsay(cx, Some(player), Some(n), &["I was walking by myself in the garden."]).await?;
                say(cx, Some(player), Some(n), &["And can anyone vouch for that?"]).await?;
                npcsay(cx, Some(player), Some(n), &["No. But I was."]).await?;
            } else if n.get_id(cx)? == NpcId::DAVID_SINCLAIR.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "that is none of your business.",
                        "Are we finished now, or are you just going",
                        "to stand there irritating me with your",
                        "idiotic questions all day?",
                    ],
                )
                .await?;
            }
        } else if (menu == 2) && player.get_cache(cx)?.has_key(cx, Some("thread"))? {
            if (n.get_id(cx)? == NpcId::CAROL_SINCLAIR.id())
                && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_RED.id())?)
            {
                player.message(cx, Some("you show Carol the thread found at the crime scene"))?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Its some thread. Sorry, do you have a point here?",
                        "Or do you just enjoy wasting peoples time?",
                    ],
                )
                .await?;
            } else if (n.get_id(cx)? == NpcId::CAROL_SINCLAIR.id())
                && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_RED.id())?
            {
                player.message(cx, Some("You show her the thread from the study window"))?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Its some red thread... it kind of looks like the",
                        "Same material as my trousers. But obviously its not.",
                    ],
                )
                .await?;
            } else if (n.get_id(cx)? == NpcId::ELIZABETH_SINCLAIR.id())
                && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_BLUE.id())?)
            {
                player.message(cx, Some("You show her the thread from the study window"))?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Its some thread. You're not very good", "at this whole investigation thing are you?"],
                )
                .await?;
            } else if (n.get_id(cx)? == NpcId::ELIZABETH_SINCLAIR.id())
                && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_BLUE.id())?
            {
                player.message(cx, Some("You show her the thread from the study window"))?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Looks like Blue thread to me.",
                        "If you can't work that out for yourself I",
                        "don't hold much hope of you solving this crime",
                    ],
                )
                .await?;
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &["It looks a lot like the material your trousers", "are made of doesn't it?"],
                )
                .await?;
                npcsay(cx, Some(player), Some(n), &["I suppose it does. So what?"]).await?;
            } else if (n.get_id(cx)? == NpcId::ANNA_SINCLAIR.id())
                && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_GREEN.id())?)
            {
                player.message(cx, Some("You show Anna the thread from the study"))?;
                npcsay(cx, Some(player), Some(n), &["Not really, no. Thread is fairly common"]).await?;
            } else if (n.get_id(cx)? == NpcId::ANNA_SINCLAIR.id())
                && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_GREEN.id())?
            {
                player.message(cx, Some("You show Anna the thread from the study"))?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Its some Green thread. Its not exactly uncommon is it?",
                        "My trousers are made of the same material",
                    ],
                )
                .await?;
            } else if (n.get_id(cx)? == NpcId::FRANK_SINCLAIR.id())
                && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_BLUE.id())?)
            {
                player.message(cx, Some("Frank examines the thread from the crime scene"))?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "It looks like thread to me, but I'm not exactly",
                        "an expert. Is it worth something?",
                        "Can I have it? Actually, can you spare me a few gold?",
                    ],
                )
                .await?;
            } else if (n.get_id(cx)? == NpcId::FRANK_SINCLAIR.id())
                && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_BLUE.id())?
            {
                player.message(cx, Some("Frank examines the thread from the crime scene"))?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "it kind of looks like the same material as",
                        "my trousers are made of... same colour anyway",
                        "think its worth anything? Can I have it? Or just some money?",
                    ],
                )
                .await?;
            } else if (n.get_id(cx)? == NpcId::BOB_SINCLAIR.id())
                && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_RED.id())?)
            {
                player.message(cx, Some("you show him the thread you discovered"))?;
                npcsay(cx, Some(player), Some(n), &["Its some thread. great clue. No, really."]).await?;
            } else if (n.get_id(cx)? == NpcId::BOB_SINCLAIR.id())
                && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_RED.id())?
            {
                player.message(cx, Some("you show him the thread you discovered"))?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Its some red thread. I suppose you think",
                        "thats some kind of clue? It looks like",
                        "the material my trousers are made of",
                    ],
                )
                .await?;
            } else if (n.get_id(cx)? == NpcId::DAVID_SINCLAIR.id())
                && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_GREEN.id())?)
            {
                player.message(cx, Some("You show him the thread you found on the study window"))?;
                npcsay(cx, Some(player), Some(n), &["No. Can I go yet? your face irritates me."]).await?;
            } else if (n.get_id(cx)? == NpcId::DAVID_SINCLAIR.id())
                && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_GREEN.id())?
            {
                player.message(cx, Some("You show him the thread you found on the study window"))?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Its some Green thread, like my trousers are made of.",
                        "Are you finished? I'm not sure which I dislike more",
                        "about you, your face or your general bad odour",
                    ],
                )
                .await?;
            }
        } else if (menu == 3) || ((menu == 2) && (!player.get_cache(cx)?.has_key(cx, Some("thread"))?)) {
            if n.get_id(cx)? == NpcId::CAROL_SINCLAIR.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I don't see what on earth it has to",
                        "do with you, but the drain outside was",
                        "blocked, and as nobody else here has the",
                        "intelligence to even unblock a simple drain",
                        "I felt I had to do it myself",
                    ],
                )
                .await?;
                if player.get_cache(cx)?.has_key(cx, Some("murder_carol"))? {
                    player.get_cache(cx)?.store(cx, Some("p_carol"), true)?;
                    player.get_cache(cx)?.store(cx, Some("poison_opt2"), true)?;
                }
            } else if n.get_id(cx)? == NpcId::ELIZABETH_SINCLAIR.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "there was a nest of mosquitos under the fountain",
                        "in the garden, which I killed with poison the other day.",
                        "You can see for yourself if you're capable",
                        "of managing that, which I somehow doubt",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["I hate mosquitos"]).await?;
                npcsay(cx, Some(player), Some(n), &["Doesn't everyone?"]).await?;
                if player.get_cache(cx)?.has_key(cx, Some("murder_eliz"))? {
                    player.get_cache(cx)?.store(cx, Some("p_eliza"), true)?;
                    player.get_cache(cx)?.store(cx, Some("poison_opt2"), true)?;
                }
            } else if n.get_id(cx)? == NpcId::ANNA_SINCLAIR.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "That useless Gardener Stanford has let his",
                        "Compost heap fester. Its an eyesore to the garden",
                        "So I bought some poison from a travelling salesman",
                        "So that I could kill off some of the wildlife living in it",
                    ],
                )
                .await?;
                if player.get_cache(cx)?.has_key(cx, Some("murder_anna"))? {
                    player.get_cache(cx)?.store(cx, Some("p_anna"), true)?;
                    player.get_cache(cx)?.store(cx, Some("poison_opt2"), true)?;
                }
            } else if n.get_id(cx)? == NpcId::FRANK_SINCLAIR.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Would you like to buy some? I'm kind of strapped",
                        "for cash right now, I'll sell it to you cheap, its hardly",
                        "been used at all, I just used a bit to clean that family",
                        "crest outside up a bit. Do you think I can get much money",
                        "For the family crest, actually? Its cleaned up a bit now",
                    ],
                )
                .await?;
                if player.get_cache(cx)?.has_key(cx, Some("murder_frank"))? {
                    player.get_cache(cx)?.store(cx, Some("p_frank"), true)?;
                    player.get_cache(cx)?.store(cx, Some("poison_opt2"), true)?;
                }
            } else if n.get_id(cx)? == NpcId::BOB_SINCLAIR.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "what's it to you anyway?",
                        "If you absolutely must know, we had a problem",
                        "with the beehive in the garden, and as all of our",
                        "servants are so pathetically useless, I decided",
                        "I would deal with it myself. So I did.",
                    ],
                )
                .await?;
                if player.get_cache(cx)?.has_key(cx, Some("murder_bob"))? {
                    player.get_cache(cx)?.store(cx, Some("p_bob"), true)?;
                    player.get_cache(cx)?.store(cx, Some("poison_opt2"), true)?;
                }
            } else if n.get_id(cx)? == NpcId::DAVID_SINCLAIR.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "There was a nest of spiders upstairs between the",
                        "Two Servants quarters. Obviously I had to kill them before",
                        "our pathetic servants whined at my father some more",
                        "Honestly, its like they expect to be treated like royalty",
                        "If I had my way I would fire the whole workshy lot of them",
                    ],
                )
                .await?;
                if player.get_cache(cx)?.has_key(cx, Some("murder_david"))? {
                    player.get_cache(cx)?.store(cx, Some("p_david"), true)?;
                    player.get_cache(cx)?.store(cx, Some("poison_opt2"), true)?;
                }
            }
        }
        Ok(())
    }
    pub async fn who_you_suspect(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        player.message(cx, Some("You tell the guard who you suspect of the crime"))?;
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "Great work, show me the evidence",
                "and we'll take them to the dungeons",
                "you *DO* have evidence of their crime, right?",
            ],
        )
        .await?;
        say(cx, Some(player), Some(n), &["uh...."]).await?;
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "tch. You wouldn't last a day in the guards",
                "with sloppy thinking like that.",
                "come see me when you have some proof of your accusations",
            ],
        )
        .await?;
        Ok(())
    }
    pub async fn other_suspect_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        say(cx, Some(player), Some(n), &["I'm here to help the guards with their investigation"]).await?;
        npcsay(cx, Some(player), Some(n), &["How can I help?"]).await?;
        let mut menu: i32 = 0;
        if player.get_cache(cx)?.has_key(cx, Some("poison_opt"))? {
            menu = multi(
                cx,
                player,
                Some(n),
                &[
                    "Who do you think is responsible?",
                    "Where were you at the time of the murder?",
                    "Did you hear any suspicious noises at all?",
                    "Do you know why so much poison was bought recently?",
                ],
            )
            .await?;
        } else {
            menu = multi(
                cx,
                player,
                Some(n),
                &[
                    "Who do you think is responsible?",
                    "Where were you at the time of the murder?",
                    "Did you hear any suspicious noises at all?",
                ],
            )
            .await?;
        }
        if menu == 0 {
            if n.get_id(cx)? == NpcId::HOBBES_THE_BUTLER.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well, in my considered opinion it must be",
                        "David. The man is nothing more than a bully",
                        "And I happen to know that poor Lord Sinclair",
                        "and David had a massive argument about the way",
                        "he treats the staff in the living room the",
                        "other day. I did not intend to overhear their conversation",
                        "But they were shouting so loudly I could not help but",
                        "Overhear it. David definitely used the words",
                        "'I am going to kill you!' as well",
                        "I think he should be the prime suspect.",
                        "He has a nasty temper that one.",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::STANFORD_THE_GARDENER.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "It was Anna. She is seriously unbalanced.",
                        "She trashed the garden once then tried to blame it on me!",
                        "I bet it was her. Its just the kind of thing she'd do",
                        "She really hates me and was arguing with Lord Sinclair",
                        "about trashing the garden a few days ago.",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::PIERRE_THE_DOG_HANDLER.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "honestly? I think it was Carol.",
                        "I saw her in a huge argument with Lord Sinclair",
                        "in the library the other day. It was something",
                        "to do with stolen books. She definitely seemed",
                        "upset enough to have done it afterwards",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::LOUISA_THE_COOK.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Elizabeth.",
                        "Her father confronted her about her",
                        "constant petty thieving, and was",
                        "devestated to find she had stolen a silver",
                        "needle which meant a lot to him.",
                        "You could hear their argument from Lumbridge!",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::MARY_THE_MAID.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Oh I don't know...",
                        "Frank was acting kind of funny...",
                        "After that big argument him and the Lord",
                        "had the other day by the beehive... so",
                        "I guess maybe him... but its really scary",
                        "to think someone here might have been responsible.",
                        "I actually hope it was a burglar",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::DONOVAN_THE_HANDYMAN.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Oh... I really couldn't say.",
                        "I wouldn't really want to point any fingers at anybody",
                        "If I had to make a guess I'd have to say it was probably",
                        "Bob though. I saw him arguing with Lord Sinclair about",
                        "some missing silverware from the Kitchen",
                        "It was a very heated argument.",
                    ],
                )
                .await?;
            }
        } else if menu == 1 {
            if n.get_id(cx)? == NpcId::HOBBES_THE_BUTLER.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I was assisting the cook with the evening meal",
                        "I gave Mary His Lordships dinner, and sent her",
                        "to take it to him, then heard the scream as she",
                        "found the body.",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::STANFORD_THE_GARDENER.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Right here, by my little shed.", "Its very cosy to sit and think in"],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::PIERRE_THE_DOG_HANDLER.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I was in town at the inn. When I got back",
                        "The house was swarming with guards who told",
                        "me what had happened. Sorry.",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::LOUISA_THE_COOK.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["I was right here with Hobbes and Mary.", "You can't suspect me surely!"],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::MARY_THE_MAID.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I was with hobbes and Louisa in the Kitchen",
                        "helping to prepare Lord Sinclair's meal, and then",
                        "when I took it to his study...",
                        "I saw... oh, it was horrible... he was....",
                    ],
                )
                .await?;
                mes(cx, &["She seems to be on the verge of crying."])?;
                delay(cx, 3).await?;
                mes(cx, &["You decide not to push her anymore for details."])?;
                delay(cx, 3).await?;
            } else if n.get_id(cx)? == NpcId::DONOVAN_THE_HANDYMAN.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Me? I was sound asleep here in the servants",
                        "Quarters. Its very hard work as a handyman",
                        "around here, theres always something to do",
                    ],
                )
                .await?;
            }
        } else if menu == 2 {
            if n.get_id(cx)? == NpcId::HOBBES_THE_BUTLER.id() {
                npcsay(cx, Some(player), Some(n), &["how do you mean suspicious?"]).await?;
                say(cx, Some(player), Some(n), &["Any sounds of a struggle with Lord Sinclair?"]).await?;
                npcsay(cx, Some(player), Some(n), &["No, I definitely didn't hear anything like that."]).await?;
                say(cx, Some(player), Some(n), &["How about the guard dog barking at all?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "You know, now you come to mention it",
                        "I don't believe I did. I suppose that is",
                        "Proof enough that it could not have been an",
                        "intruder who is responsible.",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::STANFORD_THE_GARDENER.id() {
                npcsay(cx, Some(player), Some(n), &["Not that I remember."]).await?;
                say(cx, Some(player), Some(n), &["So no sounds of a struggle between Lord Sinclair and an intruder?"])
                    .await?;
                npcsay(cx, Some(player), Some(n), &["Not to the best of my recollection"]).await?;
                say(cx, Some(player), Some(n), &["How about the guard dog barking?"]).await?;
                npcsay(cx, Some(player), Some(n), &["Not that I can recall"]).await?;
            } else if n.get_id(cx)? == NpcId::PIERRE_THE_DOG_HANDLER.id() {
                npcsay(cx, Some(player), Some(n), &["well, like what?"]).await?;
                say(cx, Some(player), Some(n), &["Any sounds of a struggle with Lord Sinclair?"]).await?;
                npcsay(cx, Some(player), Some(n), &["No, I don't remember hearing anything like that."]).await?;
                say(cx, Some(player), Some(n), &["How about the guard dog barking at all?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I hear him bark all the time.",
                        "its one of his favorite things to do.",
                        "I can't say I did the night of the murder though",
                        "As I wasn't close enough to hear either way",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::LOUISA_THE_COOK.id() {
                npcsay(cx, Some(player), Some(n), &["suspicious? what do you mean suspicious?"]).await?;
                say(cx, Some(player), Some(n), &["Any sounds of a struggle with an intruder for example?"]).await?;
                npcsay(cx, Some(player), Some(n), &["No, I'm sure I don't recall any such thing."]).await?;
                say(cx, Some(player), Some(n), &["How about the guard dog barking at an intruder?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "No, I didn't.",
                        "If you don't have anything else to ask can",
                        "You go and leave me alone now? I have a lot",
                        "Of cooking to do for this evening.",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::MARY_THE_MAID.id() {
                npcsay(cx, Some(player), Some(n), &["I don't really remember hearing anything out of the ordinary"])
                    .await?;
                say(cx, Some(player), Some(n), &["no sounds of a struggle then?"]).await?;
                npcsay(cx, Some(player), Some(n), &["No, I don't remember hearing anything like that."]).await?;
                say(cx, Some(player), Some(n), &["How about the guard dog barking?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Oh that horrible dog is always barking at nothing", "but I don't think I did..."],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::DONOVAN_THE_HANDYMAN.id() {
                npcsay(cx, Some(player), Some(n), &["hmmm..... No, I didn't, but I sleep very soundly at night."])
                    .await?;
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "So you didn't hear any sounds of a struggle or any",
                        "barking from the guard dog next to his study window?",
                    ],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Now you mention it, no. it is odd I didn't hear anything",
                        "like that. But I do sleep very soundly as I said and",
                        "wouldn't necessarily have heard it if there was any such noise",
                    ],
                )
                .await?;
            }
        } else if menu == 3 {
            if n.get_id(cx)? == NpcId::HOBBES_THE_BUTLER.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well, I do know that Elizabeth was extremely",
                        "annoyed by the mosquito nest under the fountain",
                        "in the garden, and was going to do something about",
                        "it. I suspect any poison she bought would have been",
                        "to get rid of it. A Good job too,",
                        "I hate mosquitos.",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["Yeah, so do I"]).await?;
                npcsay(cx, Some(player), Some(n), &["you'd really have to ask her though."]).await?;
            } else if n.get_id(cx)? == NpcId::STANFORD_THE_GARDENER.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well, Bob mentioned to me the other day",
                        "he wanted to get rid of the bees in that hive",
                        "over there. I think I saw him buying poison",
                        "from that poison salesman the other day",
                        "I assume it was to sort out those bees",
                        "you'd really have to ask him though.",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::PIERRE_THE_DOG_HANDLER.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well, I know David said that he was",
                        "going to do something about the spiders nest thats",
                        "between the two servants quarters upstairs",
                        "He made a big deal about it to Mary the Maid, calling",
                        "her useless and incompetent. I felt quite sorry",
                        "for her actually.",
                        "you'd really have to ask him though.",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::LOUISA_THE_COOK.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I told Carol to buy some from that strange",
                        "poison salesman and clean the drains before they",
                        "began to smell any worse. She was the one who",
                        "blocked them in the first place with a load",
                        "of beans that she bought for some reason.",
                        "There were far too many to eat, and they",
                        "were almost rotten when she bought them anyway",
                        "you'd really have to ask her though.",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::MARY_THE_MAID.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I overheard Anna saying to Stanford",
                        "that if he didn't do something about the",
                        "state of his compost heap, she was going to.",
                        "She really doesn't get on well with Stanford",
                        "I really have no idea why",
                        "you'd really have to ask her though.",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::DONOVAN_THE_HANDYMAN.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well, I do know Frank bought some poison",
                        "recently to clean the family crest thats outside",
                        "Its very old and rusty, and I couldn't clean it",
                        "myself, so he said he would buy some cleaner and",
                        "clean it himself. He probably just got some from that",
                        "Poison Salesman who came to the door the other day",
                        "you'd really have to ask him though.",
                    ],
                )
                .await?;
            }
        }
        Ok(())
    }
    pub async fn thread_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        say(cx, Some(player), Some(n), &["I have proof that it wasn't any of the servants"]).await?;
        player.message(cx, Some("you show the guard the thread you found on the window"))?;
        say(cx, Some(player), Some(n), &["All the servants dress in black so", "it couldn't have been one of them"])
            .await?;
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "Thats some good work there. I guess it wasn't a servant.",
                "You still havent proved who did do it though",
            ],
        )
        .await?;
        Ok(())
    }
    pub async fn evidence_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        if player.get_cache(cx)?.has_key(cx, Some("p_anna2"))? {
            say(cx, Some(player), Some(n), &["I have proof that Anna is lying about the poison"]).await?;
            npcsay(cx, Some(player), Some(n), &["Oh really? How did you get that?"]).await?;
            player.message(cx, Some("you tell the guard about the compost heap"))?;
        } else if player.get_cache(cx)?.has_key(cx, Some("p_carol2"))? {
            say(cx, Some(player), Some(n), &["I have proof that Carol is lying about the poison"]).await?;
            npcsay(cx, Some(player), Some(n), &["Oh really? How did you get that?"]).await?;
            player.message(cx, Some("you tell the guard about the drain"))?;
        } else if player.get_cache(cx)?.has_key(cx, Some("p_eliza2"))? {
            say(cx, Some(player), Some(n), &["I have proof that Elizabeth is lying about the poison"]).await?;
            npcsay(cx, Some(player), Some(n), &["Oh really? How did you get that?"]).await?;
            player.message(cx, Some("you tell the guard about the mosquitos at the fountain"))?;
        } else if player.get_cache(cx)?.has_key(cx, Some("p_bob2"))? {
            say(cx, Some(player), Some(n), &["I have proof that Bob is lying about the poison"]).await?;
            npcsay(cx, Some(player), Some(n), &["Oh really? How did you get that?"]).await?;
            player.message(cx, Some("you tell the guard about the beehive"))?;
        } else if player.get_cache(cx)?.has_key(cx, Some("p_frank2"))? {
            say(cx, Some(player), Some(n), &["I have proof that Frank is lying about the poison"]).await?;
            npcsay(cx, Some(player), Some(n), &["Oh really? How did you get that?"]).await?;
            player.message(cx, Some("you tell the guard about the tarnished family crest"))?;
        } else if player.get_cache(cx)?.has_key(cx, Some("p_david2"))? {
            say(cx, Some(player), Some(n), &["I have proof that David is lying about the poison"]).await?;
            npcsay(cx, Some(player), Some(n), &["Oh really? How did you get that?"]).await?;
            player.message(cx, Some("you tell the guard about the spiders nest"))?;
        }
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "Hmm. thats some good detective work there.",
                "We need more evidence before we can close the case though",
                "Keep up the good work",
            ],
        )
        .await?;
        Ok(())
    }
    pub async fn fingerprint_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        say(cx, Some(player), Some(n), &["I have the fingerprints of the culprit"]).await?;
        if player.get_cache(cx)?.has_key(cx, Some("murder_david"))? {
            say(cx, Some(player), Some(n), &["I have Davids' Fingerprints here."]).await?;
        } else if player.get_cache(cx)?.has_key(cx, Some("murder_bob"))? {
            say(cx, Some(player), Some(n), &["I have Bobs' Fingerprints here."]).await?;
        } else if player.get_cache(cx)?.has_key(cx, Some("murder_anna"))? {
            say(cx, Some(player), Some(n), &["I have Annas' Fingerprints here."]).await?;
        } else if player.get_cache(cx)?.has_key(cx, Some("murder_eliz"))? {
            say(cx, Some(player), Some(n), &["I have Elizabeths' Fingerprints here."]).await?;
        } else if player.get_cache(cx)?.has_key(cx, Some("murder_frank"))? {
            say(cx, Some(player), Some(n), &["I have Franks' Fingerprints here."]).await?;
        } else if player.get_cache(cx)?.has_key(cx, Some("murder_carol"))? {
            say(cx, Some(player), Some(n), &["I have Carols' Fingerprints here."]).await?;
        }
        say(
            cx,
            Some(player),
            Some(n),
            &["You can see for yourself they match the", "Fingerprints on the murder weapon exactly"],
        )
        .await?;
        player.message(cx, Some("You show the guard the finger prints evidence"))?;
        npcsay(cx, Some(player), Some(n), &["..."]).await?;
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "I'm impressed. How on earth did you think",
                "of something like that? I've never heard",
                "of such a technique for finding criminals before",
                "This will come in very handy in the future",
                "But we can't arrest someone on just this.",
                "I'm afraid you'll still need to find more evidence",
                "Before we can close this case completely",
            ],
        )
        .await?;
        Ok(())
    }
}
impl QuestInterface for MurderMystery {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::MURDER_MYSTERY);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Murder Mystery (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.murder_mystery.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.murder_mystery.get().reward(cx)?;
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            player.message(cx, Some("You have completed the Murder Mystery Quest"))?;
            Ok(())
        })
    }
}
impl OpBoundTrigger for MurderMystery {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        /* WINDOW FOR THREAD **/
        return Ok(obj.get_id(cx)? == 205);
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 205 {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | -1 => {
                        player.message(cx, Some("You need the guards permission to do that"))?;
                    }
                    1 => {
                        mes(cx, &["Some thread seems to have been caught"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["on a loose nail on the window"])?;
                        delay(cx, 3).await?;
                        if (((!player.get_cache(cx)?.has_key(cx, Some("thread"))?)
                            && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_GREEN.id())?))
                            && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_RED.id())?))
                            && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_BLUE.id())?)
                        {
                            if player.get_cache(cx)?.has_key(cx, Some("murder_david"))? {
                                give(cx, Some(player), ItemId::THREAD_GREEN.id(), 1)?;
                            } else if player.get_cache(cx)?.has_key(cx, Some("murder_anna"))? {
                                give(cx, Some(player), ItemId::THREAD_GREEN.id(), 1)?;
                            } else if player.get_cache(cx)?.has_key(cx, Some("murder_carol"))? {
                                give(cx, Some(player), ItemId::THREAD_RED.id(), 1)?;
                            } else if player.get_cache(cx)?.has_key(cx, Some("murder_frank"))? {
                                give(cx, Some(player), ItemId::THREAD_BLUE.id(), 1)?;
                            } else if player.get_cache(cx)?.has_key(cx, Some("murder_eliz"))? {
                                give(cx, Some(player), ItemId::THREAD_BLUE.id(), 1)?;
                            } else if player.get_cache(cx)?.has_key(cx, Some("murder_bob"))? {
                                give(cx, Some(player), ItemId::THREAD_RED.id(), 1)?;
                            }
                            mes(cx, &["You take the thread"])?;
                            delay(cx, 3).await?;
                            player.get_cache(cx)?.store(cx, Some("thread"), true)?;
                            if !player.get_cache(cx)?.has_key(cx, Some("thread"))? {
                                player.get_cache(cx)?.store(cx, Some("thread"), true)?;
                            }
                            return Ok(());
                        } else if ((player.get_cache(cx)?.has_key(cx, Some("thread"))?
                            && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_GREEN.id())?))
                            && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_RED.id())?))
                            && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::THREAD_BLUE.id())?)
                        {
                            if player.get_cache(cx)?.has_key(cx, Some("murder_david"))? {
                                give(cx, Some(player), ItemId::THREAD_GREEN.id(), 1)?;
                            } else if player.get_cache(cx)?.has_key(cx, Some("murder_anna"))? {
                                give(cx, Some(player), ItemId::THREAD_GREEN.id(), 1)?;
                            } else if player.get_cache(cx)?.has_key(cx, Some("murder_carol"))? {
                                give(cx, Some(player), ItemId::THREAD_RED.id(), 1)?;
                            } else if player.get_cache(cx)?.has_key(cx, Some("murder_frank"))? {
                                give(cx, Some(player), ItemId::THREAD_BLUE.id(), 1)?;
                            } else if player.get_cache(cx)?.has_key(cx, Some("murder_eliz"))? {
                                give(cx, Some(player), ItemId::THREAD_BLUE.id(), 1)?;
                            } else if player.get_cache(cx)?.has_key(cx, Some("murder_bob"))? {
                                give(cx, Some(player), ItemId::THREAD_RED.id(), 1)?;
                            }
                            mes(cx, &["Lucky for you theres some thread left"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["You should be less careless in future"])?;
                            delay(cx, 3).await?;
                        } else {
                            player.message(cx, Some("You have already taken the thread"))?;
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for MurderMystery {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        // BARRELS / SACKS / FLOUR BARREL
        return Ok(((data_conversions::in_array(
            cx,
            Some(arr![1133, 1132, 1136, 1137, 1135, 1134,]),
            obj.get_id(cx)?,
        )? || (obj.get_id(cx)? == 1139))
            || (obj.get_id(cx)? == 1138))
            || data_conversions::in_array(
                cx,
                Some(arr![1126, 1130, 1127, 1128, 1140, 1131, 1129,]),
                obj.get_id(cx)?,
            )?);
        // COMPOST / FOUNTAIN / BEEHIVE / DRAIN / GATE TO DOG / SINCLAIR CREST / SPIDER NEST WEB
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((((((((((((((obj.get_id(cx)? == 1133) || (obj.get_id(cx)? == 1132))
                || (obj.get_id(cx)? == 1136))
                || (obj.get_id(cx)? == 1137))
                || (obj.get_id(cx)? == 1135))
                || (obj.get_id(cx)? == 1134))
                || (obj.get_id(cx)? == 1139))
                || (obj.get_id(cx)? == 1126))
                || (obj.get_id(cx)? == 1130))
                || (obj.get_id(cx)? == 1127))
                || (obj.get_id(cx)? == 1128))
                || (obj.get_id(cx)? == 1140))
                || (obj.get_id(cx)? == 1138))
                || (obj.get_id(cx)? == 1131))
                || (obj.get_id(cx)? == 1129)
            {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | -1 => {
                        player.message(cx, Some("You need the guards permission to do that"))?;
                    }
                    1 => {
                        if obj.get_id(cx)? == 1133 {
                            player.message(cx, Some("Theres something shiny hidden at the bottom"))?;
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::BOBS_SILVER_TEACUP.id(),
                                Some(false),
                            )? {
                                player.message(cx, Some("You take Bobs silver cup"))?;
                                give(cx, Some(player), ItemId::BOBS_SILVER_TEACUP.id(), 1)?;
                            } else {
                                player.message(cx, Some("You already have Bobs cup"))?;
                            }
                        } else if obj.get_id(cx)? == 1132 {
                            player.message(cx, Some("Theres something shiny hidden at the bottom"))?;
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::ANNAS_SILVER_NECKLACE.id(),
                                Some(false),
                            )? {
                                player.message(cx, Some("You take Annas Silver Necklace"))?;
                                give(cx, Some(player), ItemId::ANNAS_SILVER_NECKLACE.id(), 1)?;
                            } else {
                                player.message(cx, Some("You already have Annas Necklace"))?;
                            }
                        } else if obj.get_id(cx)? == 1136 {
                            player.message(cx, Some("Theres something shiny hidden at the bottom"))?;
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::ELIZABETHS_SILVER_NEEDLE.id(),
                                Some(false),
                            )? {
                                player.message(cx, Some("You take Elizabeths silver needle"))?;
                                give(cx, Some(player), ItemId::ELIZABETHS_SILVER_NEEDLE.id(), 1)?;
                            } else {
                                player.message(cx, Some("You already have Elizabeths Needle"))?;
                            }
                        } else if obj.get_id(cx)? == 1137 {
                            player.message(cx, Some("Theres something shiny hidden at the bottom"))?;
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::FRANKS_SILVER_POT.id(),
                                Some(false),
                            )? {
                                player.message(cx, Some("You take franks silver pot"))?;
                                give(cx, Some(player), ItemId::FRANKS_SILVER_POT.id(), 1)?;
                            } else {
                                player.message(cx, Some("You already have Franks pot"))?;
                            }
                        } else if obj.get_id(cx)? == 1135 {
                            player.message(cx, Some("Theres something shiny hidden at the bottom"))?;
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::DAVIDS_SILVER_BOOK.id(),
                                Some(false),
                            )? {
                                player.message(cx, Some("You take Davids silver book"))?;
                                give(cx, Some(player), ItemId::DAVIDS_SILVER_BOOK.id(), 1)?;
                            } else {
                                player.message(cx, Some("You already have Davids book"))?;
                            }
                        } else if obj.get_id(cx)? == 1134 {
                            player.message(cx, Some("Theres something shiny hidden at the bottom"))?;
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::CAROLS_SILVER_BOTTLE.id(),
                                Some(false),
                            )? {
                                player.message(cx, Some("You take Carols silver bottle"))?;
                                give(cx, Some(player), ItemId::CAROLS_SILVER_BOTTLE.id(), 1)?;
                            } else {
                                player.message(cx, Some("You already have Carols bottle"))?;
                            }
                        } else if obj.get_id(cx)? == 1139 {
                            player.message(cx, Some("Theres some flypaper in there."))?;
                            player.message(cx, Some("Do you take it?"))?;
                            let sack: i32 = multi_player_strs(
                                cx,
                                player,
                                &["Yes, it might be useful", "No, I don't see any need for it"],
                            )
                            .await?;
                            if sack == 0 {
                                player.message(cx, Some("You take a piece of fly paper"))?;
                                player.message(cx, Some("There is still plenty of fly paper left"))?;
                                give(cx, Some(player), ItemId::FLYPAPER.id(), 1)?;
                            } else if sack == 1 {
                                player.message(cx, Some("you leave the paper in the sack"))?;
                            }
                        } else if obj.get_id(cx)? == 1126 {
                            if player.get_cache(cx)?.has_key(cx, Some("poison_opt2"))?
                                && player.get_cache(cx)?.has_key(cx, Some("murder_anna"))?
                            {
                                mes(cx, &["The compost is teeming with maggots"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["Somebody should really do something about it"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["Its certainly clear nobodies used poison here."])?;
                                delay(cx, 3).await?;
                                player.get_cache(cx)?.store(cx, Some("evidence"), true)?;
                                player.get_cache(cx)?.store(cx, Some("p_anna2"), true)?;
                            } else if player.get_cache(cx)?.has_key(cx, Some("poison_opt2"))?
                                && (!player.get_cache(cx)?.has_key(cx, Some("murder_anna"))?)
                            {
                                mes(cx, &["There is a faint smell of poison behind the smell of the compost"])?;
                                delay(cx, 3).await?;
                            } else {
                                player.message(cx, Some("Its a heap of Compost"))?;
                            }
                        } else if obj.get_id(cx)? == 1130 {
                            if player.get_cache(cx)?.has_key(cx, Some("poison_opt2"))?
                                && player.get_cache(cx)?.has_key(cx, Some("murder_eliz"))?
                            {
                                mes(cx, &["The fountain is swarming with mosquitos"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["Theres a nest of them underneath the fountain"])?;
                                delay(cx, 3).await?;
                                say(cx, Some(player), None, &["I hate mosquitos, they're so annoying"]).await?;
                                mes(cx, &["Its certainly clear nobodies used poison here."])?;
                                delay(cx, 3).await?;
                                player.get_cache(cx)?.store(cx, Some("evidence"), true)?;
                                player.get_cache(cx)?.store(cx, Some("p_eliza2"), true)?;
                            } else if player.get_cache(cx)?.has_key(cx, Some("poison_opt2"))?
                                && (!player.get_cache(cx)?.has_key(cx, Some("murder_eliz"))?)
                            {
                                mes(cx, &["There are a lot of dead mosquitos around"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["the base of the fountain. A faint smell of"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["poison is in the air, but the water seems clean"])?;
                                delay(cx, 3).await?;
                            } else {
                                player.message(cx, Some("A fountain with large numbers of insects around the base"))?;
                            }
                        } else if obj.get_id(cx)? == 1127 {
                            if player.get_cache(cx)?.has_key(cx, Some("poison_opt2"))?
                                && player.get_cache(cx)?.has_key(cx, Some("murder_bob"))?
                            {
                                mes(cx, &["The beehive buzzes with activity"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["These bees definitely don't seem poisoned at all"])?;
                                delay(cx, 3).await?;
                                player.get_cache(cx)?.store(cx, Some("evidence"), true)?;
                                player.get_cache(cx)?.store(cx, Some("p_bob2"), true)?;
                            } else if player.get_cache(cx)?.has_key(cx, Some("poison_opt2"))?
                                && (!player.get_cache(cx)?.has_key(cx, Some("murder_bob"))?)
                            {
                                mes(cx, &["The hive is empty. There are a few dead bees and"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["a faint smell of poison"])?;
                                delay(cx, 3).await?;
                            } else {
                                player.message(cx, Some("Its a very old beehive"))?;
                            }
                        } else if obj.get_id(cx)? == 1128 {
                            if player.get_cache(cx)?.has_key(cx, Some("poison_opt2"))?
                                && player.get_cache(cx)?.has_key(cx, Some("murder_carol"))?
                            {
                                mes(cx, &["The drain is totally blocked"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["It really stinks. No, it *Really* smells bad."])?;
                                delay(cx, 3).await?;
                                mes(cx, &["Its certainly clear nobodies cleaned it recently."])?;
                                delay(cx, 3).await?;
                                player.get_cache(cx)?.store(cx, Some("evidence"), true)?;
                                player.get_cache(cx)?.store(cx, Some("p_carol2"), true)?;
                            } else if player.get_cache(cx)?.has_key(cx, Some("poison_opt2"))?
                                && (!player.get_cache(cx)?.has_key(cx, Some("murder_carol"))?)
                            {
                                mes(cx, &["The drain seems to have been recently cleaned"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["You can still smell the faint aroma of poison"])?;
                                delay(cx, 3).await?;
                            } else {
                                player.message(cx, Some("Its the drains from the kitchen"))?;
                            }
                        } else if obj.get_id(cx)? == 1140 {
                            mes(cx, &["As you approach the gate the Guard Dog starts barking loudly at you"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["There is no way an intruder could have committed the murder"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["It must have been someone the dog knew to get past it quietly"])?;
                            delay(cx, 3).await?;
                        } else if obj.get_id(cx)? == 1138 {
                            player.message(cx, Some("A barrel full of finely sifted flour"))?;
                            if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::POT.id(), Some(false))?)
                                && (!player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::MURDER_SCENE_POT.id(),
                                    Some(false),
                                )?)
                            {
                                player.message(cx, Some("You need something to put the flour in"))?;
                            } else if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::POT.id(), Some(false))? {
                                player.message(cx, Some("You take some flour from the barrel"))?;
                                let _ =
                                    player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POT.id())?))?;
                                let _ = player
                                    .get_carried_items(cx)?
                                    .get_inventory(cx)?
                                    .add(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?;
                                player.message(cx, Some("Theres still plenty of flour left"))?;
                            } else if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::MURDER_SCENE_POT.id(),
                                Some(false),
                            )? {
                                mes(cx, &["You probably shouldn't use evidence from a crime"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["scene to keep flour in..."])?;
                                delay(cx, 3).await?;
                            }
                        } else if obj.get_id(cx)? == 1131 {
                            if player.get_cache(cx)?.has_key(cx, Some("poison_opt2"))?
                                && player.get_cache(cx)?.has_key(cx, Some("murder_frank"))?
                            {
                                mes(cx, &["It looks like the Sinclair Family Crest"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["but it is very dirty."])?;
                                delay(cx, 3).await?;
                                mes(cx, &["you can barely make it out under all of the grime"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["Its certainly clear nobodies cleaned it recently."])?;
                                delay(cx, 3).await?;
                                player.get_cache(cx)?.store(cx, Some("evidence"), true)?;
                                player.get_cache(cx)?.store(cx, Some("p_frank2"), true)?;
                            } else if player.get_cache(cx)?.has_key(cx, Some("poison_opt2"))?
                                && (!player.get_cache(cx)?.has_key(cx, Some("murder_frank"))?)
                            {
                                mes(cx, &["The sinclair family crest"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["its shiny and freshly polished"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["And has a slight smell of poison"])?;
                                delay(cx, 3).await?;
                            } else {
                                player.message(cx, Some("The Sinclair Family Crest is hung up here"))?;
                            }
                        } else if obj.get_id(cx)? == 1129 {
                            if player.get_cache(cx)?.has_key(cx, Some("poison_opt2"))?
                                && player.get_cache(cx)?.has_key(cx, Some("murder_david"))?
                            {
                                mes(cx, &["There is a spiders nest here"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["You estimate there must be at least a few hundred spiders ready to hatch"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["Its certainly clear nobodies used poison here."])?;
                                delay(cx, 3).await?;
                                player.get_cache(cx)?.store(cx, Some("evidence"), true)?;
                                player.get_cache(cx)?.store(cx, Some("p_david2"), true)?;
                            } else if player.get_cache(cx)?.has_key(cx, Some("poison_opt2"))?
                                && (!player.get_cache(cx)?.has_key(cx, Some("murder_david"))?)
                            {
                                mes(cx, &["A faint smell of poison and a few dead spiders"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["is all that remains of the spiders nest"])?;
                                delay(cx, 3).await?;
                            } else {
                                player.message(cx, Some("It looks like a Spiders Nest of some kind"))?;
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for MurderMystery {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok((i.get_id(cx)? == ItemId::A_SILVER_DAGGER.id()) || (i.get_id(cx)? == ItemId::MURDER_SCENE_POT.id()));
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if i.get_id(cx)? == ItemId::A_SILVER_DAGGER.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 => {
                        player
                            .message(cx, Some("This knife doesn't seem sturdy enough to have killed Lord Sinclair"))?;
                        if !player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::A_SILVER_DAGGER.id(),
                            Some(false),
                        )? {
                            give(cx, Some(player), ItemId::A_SILVER_DAGGER.id(), 1)?;
                        } else {
                            player.message(cx, Some("You already have the murderweapon"))?;
                        }
                    }
                    -1 => {
                        player.message(cx, Some("you cannot take the flimsy dagger."))?;
                        player.message(cx, Some("The guards will need it as Evidence."))?;
                    }
                    _ => {}
                }
            } else if i.get_id(cx)? == ItemId::MURDER_SCENE_POT.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 => {
                        player
                            .message(cx, Some("It seems like Lord Sinclair was drinking from this before he died"))?;
                        if !player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::MURDER_SCENE_POT.id(),
                            Some(false),
                        )? {
                            give(cx, Some(player), ItemId::MURDER_SCENE_POT.id(), 1)?;
                        } else {
                            player.message(cx, Some("You already have the sickly smelling pot"))?;
                        }
                    }
                    -1 => {
                        player.message(cx, Some("you cannot take the strange smelling pot."))?;
                        player.message(cx, Some("The guards will need it as Evidence."))?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for MurderMystery {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::GUARD_SINCLAIR_MANSION.id(),
                NpcId::POISON_SALESMAN.id(),
                NpcId::DAVID_SINCLAIR.id(),
                NpcId::ANNA_SINCLAIR.id(),
                NpcId::FRANK_SINCLAIR.id(),
                NpcId::BOB_SINCLAIR.id(),
                NpcId::ELIZABETH_SINCLAIR.id(),
                NpcId::CAROL_SINCLAIR.id(),
                NpcId::HOBBES_THE_BUTLER.id(),
                NpcId::LOUISA_THE_COOK.id(),
                NpcId::STANFORD_THE_GARDENER.id(),
                NpcId::PIERRE_THE_DOG_HANDLER.id(),
                NpcId::DONOVAN_THE_HANDYMAN.id(),
                NpcId::MARY_THE_MAID.id(),
                NpcId::MAN_SINCLAIR_MANSION.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            /* Quest starter **/
            if n.get_id(cx)? == NpcId::GUARD_SINCLAIR_MANSION.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["What's going on here?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Oh, its terrible.",
                                "Lord Sinclair has been murdered",
                                "And we don't have any clues as to",
                                "who or why. We're totally baffled",
                                "If you can help us",
                                "we will be very grateful",
                            ],
                        )
                        .await?;
                        let mut menu: i32 =
                            multi(cx, player, Some(n), &["Sure, I'll help", "You should do your own dirty work"])
                                .await?;
                        if menu == 0 {
                            npcsay(cx, Some(player), Some(n), &["thanks a lot!"]).await?;
                            say(cx, Some(player), Some(n), &["What should I be doing to help?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Look around and investigate who might be responsible",
                                    "the sarge said every murder leaves clues to who done it",
                                    "but frankly we're out of our depth here",
                                ],
                            )
                            .await?;
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?; // QUEST STARTED: PERMISSION TO INVESTIGATE.
                            let random_murder: i32 = data_conversions::random(cx, 1, 6)?;
                            if random_murder == 1 {
                                player.get_cache(cx)?.store(cx, Some("murder_david"), true)?;
                            } else if random_murder == 2 {
                                player.get_cache(cx)?.store(cx, Some("murder_anna"), true)?;
                            } else if random_murder == 3 {
                                player.get_cache(cx)?.store(cx, Some("murder_carol"), true)?;
                            } else if random_murder == 4 {
                                player.get_cache(cx)?.store(cx, Some("murder_bob"), true)?;
                            } else if random_murder == 5 {
                                player.get_cache(cx)?.store(cx, Some("murder_frank"), true)?;
                            } else if random_murder == 6 {
                                player.get_cache(cx)?.store(cx, Some("murder_eliz"), true)?;
                            }
                        } else if menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "get lost then, this is private property.",
                                    "...unless you'd like to be taken for questioning yourself",
                                ],
                            )
                            .await?;
                        }
                    }
                    1 => {
                        let opt: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "What should I be doing to help again?",
                                "How did Lord Sinclair die?",
                                "I know who did it!",
                            ],
                        )
                        .await?;
                        if opt == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Look around and investigate who might be responsible",
                                    "the sarge said every murder leaves clues to who done it",
                                    "but frankly we're out of our depth here",
                                ],
                            )
                            .await?;
                        } else if opt == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "well its all very mysterious.",
                                    "Mary the maid found the body in the study next to his bedroom",
                                    "on the east wing of the ground floor, the door was found locked,",
                                    "from the inside, and he seemed to have been stabbed",
                                    "but there was an odd smell in the room. Frankly, I'm stumped",
                                ],
                            )
                            .await?;
                        } else if opt == 2 {
                            /*
                             * Cases
                             * 3 pieces - completes quest
                             * 2 pieces - menu dialogue
                             * 1 piece - jump straight away
                             * 0 - guesses
                             */
                            //0 pieces
                            if ((!player.get_cache(cx)?.has_key(cx, Some("thread"))?)
                                && (!player.get_cache(cx)?.has_key(cx, Some("evidence"))?))
                                && (!player.get_cache(cx)?.has_key(cx, Some("culprit"))?)
                            {
                                npcsay(cx, Some(player), Some(n), &["Really? That was quick work! Who?"]).await?;
                                let variable_d: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &[
                                        "It was an intruder!",
                                        "the butler did it!",
                                        "It was one of the servants",
                                        "It was one of his family",
                                    ],
                                )
                                .await?;
                                if variable_d == 0 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Thats what we were thinking too.",
                                            "That someone broke in, to steal something",
                                            "was discovered by Lord Sinclair, stabbed him and ran.",
                                            "Its odd that apparently nothing was stolen though.",
                                            "Find out something has been stolen, and the case is closed",
                                            "But the murdered man was a friend of the king",
                                            "and its more than my jobs worth not to investigate fully",
                                        ],
                                    )
                                    .await?;
                                } else if variable_d == 1 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "I hope you have proof to that effect.",
                                            "we have to arrest someone for this and it seems to me that",
                                            "only the actual murderer would gain by falsely accusing someone",
                                        ],
                                    )
                                    .await?;
                                    //kosher: small pause to continue dialogue
                                    delay(cx, 3).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["although having said that", "the butler is kind of shifty looking..."],
                                    )
                                    .await?;
                                } else if variable_d == 2 {
                                    npcsay(cx, Some(player), Some(n), &["Oh really? Which one?"]).await?;
                                    let variable_a: i32 = multi(
                                        cx,
                                        player,
                                        Some(n),
                                        &["It was one of the women", "It was one of the men"],
                                    )
                                    .await?;
                                    if variable_a == 0 {
                                        npcsay(cx, Some(player), Some(n), &["Oh really? Which one?"]).await?;
                                        //do not send over
                                        let variable_b: i32 = multi_player_npc_bool_strs(
                                            cx,
                                            player,
                                            Some(n),
                                            false,
                                            &["it was so obviously Louisa The Cook", "It must have been Mary The Maid"],
                                        )
                                        .await?;
                                        if variable_b >= 0 {
                                            self.who_you_suspect(cx, player, n).await?;
                                        }
                                    } else if variable_a == 1 {
                                        npcsay(cx, Some(player), Some(n), &["Oh really? Which one?"]).await?;
                                        //do not send over
                                        let variable_c: i32 = multi_player_npc_bool_strs(
                                            cx,
                                            player,
                                            Some(n),
                                            false,
                                            &[
                                                "it can only be Donovan the Handyman",
                                                "Pierre the Dog Handler. No question.",
                                                "Hobbes the Butler. the butler *always* did it",
                                                "you must know it was Stanford The Gardener",
                                            ],
                                        )
                                        .await?;
                                        if (variable_c >= 0) && (variable_c != 2) {
                                            self.who_you_suspect(cx, player, n).await?;
                                        } else {
                                            //butler has the same dialogue
                                            if variable_c == 2 {
                                                say(cx, Some(player), Some(n), &["the butler did it!"]).await?;
                                                npcsay(cx, Some(player), Some(n), &["I hope you have proof to that effect.", "we have to arrest someone for this and it seems to me that", "only the actual murderer would gain by falsely accusing someone", ]).await?;
                                                //kosher: small pause to continue dialogue
                                                delay(cx, 3).await?;
                                                npcsay(
                                                    cx,
                                                    Some(player),
                                                    Some(n),
                                                    &[
                                                        "although having said that",
                                                        "the butler is kind of shifty looking...",
                                                    ],
                                                )
                                                .await?;
                                            }
                                        }
                                    }
                                } else if variable_d == 3 {
                                    npcsay(cx, Some(player), Some(n), &["Oh really? Which one?"]).await?;
                                    let family: i32 = multi(
                                        cx,
                                        player,
                                        Some(n),
                                        &["It was one of the women", "It was one of the men"],
                                    )
                                    .await?;
                                    if family == 0 {
                                        npcsay(cx, Some(player), Some(n), &["Oh really? Which one?"]).await?;
                                        //do not send over
                                        let variable_i: i32 = multi_player_npc_bool_strs(
                                            cx,
                                            player,
                                            Some(n),
                                            false,
                                            &[
                                                "I know it was Anna",
                                                "I am so sure it was Carol",
                                                "Ill bet you anything it was Elizabeth",
                                            ],
                                        )
                                        .await?;
                                        if variable_i >= 0 {
                                            self.who_you_suspect(cx, player, n).await?;
                                        }
                                    } else if family == 1 {
                                        npcsay(cx, Some(player), Some(n), &["Oh really? Which one?"]).await?;
                                        //do not send over
                                        let variable_e: i32 = multi_player_npc_bool_strs(
                                            cx,
                                            player,
                                            Some(n),
                                            false,
                                            &[
                                                "I'm certain it was Bob",
                                                "It was David. No doubt about it.",
                                                "If it wasn't Frank I'll eat my shoes",
                                            ],
                                        )
                                        .await?;
                                        if variable_e >= 0 {
                                            self.who_you_suspect(cx, player, n).await?;
                                        }
                                    }
                                }
                            } else {
                                //3 pieces
                                if (player.get_cache(cx)?.has_key(cx, Some("thread"))?
                                    && player.get_cache(cx)?.has_key(cx, Some("evidence"))?)
                                    && player.get_cache(cx)?.has_key(cx, Some("culprit"))?
                                {
                                    player.get_cache(cx)?.remove(cx, Some("poison_opt"))?;
                                    say(cx, Some(player), Some(n), &["I have conclusive Proof who the killer was"])
                                        .await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["You do? thats excellent work. Lets hear it then"],
                                    )
                                    .await?;
                                    say(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "I don't think it was an intruder, and I don't think Lord",
                                            "Sinclair was killed by being stabbed.",
                                        ],
                                    )
                                    .await?;
                                    npcsay(cx, Some(player), Some(n), &["hmmm? really? why not?"]).await?;
                                    say(cx, Some(player), Some(n), &["nobody heard the guard dog barking, which it would have if", "it had been an intruder who was responsible.", "nobody heard any signs of a struggle either.", "I think the knife was there to throw suspicion away from the real culprit.", ]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["Yes, that makes sense. But who did do it then?"],
                                    )
                                    .await?;
                                    if player.get_cache(cx)?.has_key(cx, Some("murder_david"))? {
                                        player.message(
                                            cx,
                                            Some("You prove to the guard the thread matches Davids clothes"),
                                        )?;
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_anna"))? {
                                        player.message(
                                            cx,
                                            Some("You prove to the guard the thread matches Annas clothes"),
                                        )?;
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_carol"))? {
                                        player.message(
                                            cx,
                                            Some("You prove to the guard the thread matches Carols clothes"),
                                        )?;
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_bob"))? {
                                        player.message(
                                            cx,
                                            Some("You prove to the guard the thread matches Bobs clothes"),
                                        )?;
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_frank"))? {
                                        player.message(
                                            cx,
                                            Some("You prove to the guard the thread matches Franks clothes"),
                                        )?;
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_eliz"))? {
                                        player.message(
                                            cx,
                                            Some("You prove to the guard the thread matches Elizabeths clothes"),
                                        )?;
                                    }
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["Yes, I'd have to agree with that... but we need more evidence"],
                                    )
                                    .await?;
                                    if player.get_cache(cx)?.has_key(cx, Some("murder_david"))? {
                                        player.message(
                                            cx,
                                            Some("You prove to the guard David did not use poison on the spiders nest"),
                                        )?;
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_anna"))? {
                                        player.message(
                                            cx,
                                            Some("You prove to the guard Anna did not use poison on the compost heap"),
                                        )?;
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_carol"))? {
                                        player.message(
                                            cx,
                                            Some("You prove to the guard Carol did not use poison on the drain"),
                                        )?;
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_bob"))? {
                                        player.message(
                                            cx,
                                            Some("You prove to the guard Bob did not use poison on the beehive"),
                                        )?;
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_frank"))? {
                                        player.message(
                                            cx,
                                            Some(
                                                "You prove to the guard Frank did not use poison on the Sinclair Crest",
                                            ),
                                        )?;
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_eliz"))? {
                                        player.message(
                                            cx,
                                            Some("You prove to the guard Elizabeth did not use poison on the fountain"),
                                        )?;
                                    }
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Excellent work - have you considered a career as a detective?",
                                            "But i'm afraid its still not quite enough...",
                                        ],
                                    )
                                    .await?;
                                    if player.get_cache(cx)?.has_key(cx, Some("murder_david"))? {
                                        player.message(
                                            cx,
                                            Some("You match Davids fingerprints with those on the dagger"),
                                        )?;
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_anna"))? {
                                        player.message(
                                            cx,
                                            Some("You match Annas fingerprints with those on the dagger"),
                                        )?;
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_carol"))? {
                                        player.message(
                                            cx,
                                            Some("You match Carols fingerprints with those on the dagger"),
                                        )?;
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_bob"))? {
                                        player.message(
                                            cx,
                                            Some("You match Bobs fingerprints with those on the dagger"),
                                        )?;
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_frank"))? {
                                        player.message(
                                            cx,
                                            Some("You match Franks fingerprints with those on the dagger"),
                                        )?;
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_eliz"))? {
                                        player.message(
                                            cx,
                                            Some("You match Elizabeths fingerprints with those on the dagger"),
                                        )?;
                                    }
                                    player.message(cx, Some("Found in the body of Lord Sinclair"))?;
                                    npcsay(cx, Some(player), Some(n), &["...", "Yes. theres no doubt about it."])
                                        .await?;
                                    let mut obj_pronoun: String = "".to_string();
                                    if player.get_cache(cx)?.has_key(cx, Some("murder_david"))?
                                        && player.get_cache(cx)?.has_key(cx, Some("p_david2"))?
                                    {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &["It must have been David who killed his father"],
                                        )
                                        .await?;
                                        player.get_cache(cx)?.remove(cx, Some("murder_david"))?;
                                        obj_pronoun = "him".to_string();
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_anna"))?
                                        && player.get_cache(cx)?.has_key(cx, Some("p_anna2"))?
                                    {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &["It must have been Anna who killed her father"],
                                        )
                                        .await?;
                                        player.get_cache(cx)?.remove(cx, Some("murder_anna"))?;
                                        obj_pronoun = "her".to_string();
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_carol"))?
                                        && player.get_cache(cx)?.has_key(cx, Some("p_carol2"))?
                                    {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &["It must have been Carol who killed her father"],
                                        )
                                        .await?;
                                        player.get_cache(cx)?.remove(cx, Some("murder_carol"))?;
                                        obj_pronoun = "her".to_string();
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_bob"))?
                                        && player.get_cache(cx)?.has_key(cx, Some("p_bob2"))?
                                    {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &["It must have been Bob who killed his father"],
                                        )
                                        .await?;
                                        player.get_cache(cx)?.remove(cx, Some("murder_bob"))?;
                                        obj_pronoun = "him".to_string();
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_frank"))?
                                        && player.get_cache(cx)?.has_key(cx, Some("p_frank2"))?
                                    {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &["It must have been Frank who killed his father"],
                                        )
                                        .await?;
                                        player.get_cache(cx)?.remove(cx, Some("murder_frank"))?;
                                        obj_pronoun = "him".to_string();
                                    } else if player.get_cache(cx)?.has_key(cx, Some("murder_eliz"))?
                                        && player.get_cache(cx)?.has_key(cx, Some("p_eliza2"))?
                                    {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &["It must have been Elizabeth who killed her father"],
                                        )
                                        .await?;
                                        player.get_cache(cx)?.remove(cx, Some("murder_eliz"))?;
                                        obj_pronoun = "her".to_string();
                                    }
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            Some("All of the guards must congratulate you on your".to_string()),
                                            Some("Excellent work in helping us to solve this case".to_string()),
                                            Some("We don't have many murders here in RuneScape".to_string()),
                                            Some("And i'm afraid we wouldn't have been able to solve it".to_string()),
                                            Some(format!(
                                                "by ourselves. We will hold {} here under house arrest",
                                                obj_pronoun
                                            )),
                                            Some(format!("Until such time as we can bring {} to trial", obj_pronoun)),
                                            Some("You have our gratitude, and I'm sure the rest of the".to_string()),
                                            Some("families as well, in helping to apprehend the murderer".to_string()),
                                            Some("I'll just take the evidence from you now".to_string()),
                                        ],
                                    )
                                    .await?;
                                    player.message(cx, Some("You hand over all the evidence"))?;
                                    //remove murder mystery related items:
                                    let item_ids: Arr<i32> = arr![
                                        ItemId::THREAD_GREEN.id(),
                                        ItemId::THREAD_BLUE.id(),
                                        ItemId::THREAD_RED.id(),
                                        ItemId::MURDER_SCENE_POT.id(),
                                        ItemId::A_SILVER_DAGGER.id(),
                                        ItemId::MURDERERS_FINGERPRINT.id(),
                                        ItemId::ANNAS_FINGERPRINT.id(),
                                        ItemId::BOBS_FINGERPRINT.id(),
                                        ItemId::CAROLS_FINGERPRINT.id(),
                                        ItemId::DAVIDS_FINGERPRINT.id(),
                                        ItemId::ELIZABETHS_FINGERPRINT.id(),
                                        ItemId::FRANKS_FINGERPRINT.id(),
                                        ItemId::UNIDENTIFIED_FINGERPRINT.id(),
                                        ItemId::ANNAS_SILVER_NECKLACE.id(),
                                        ItemId::BOBS_SILVER_TEACUP.id(),
                                        ItemId::CAROLS_SILVER_BOTTLE.id(),
                                        ItemId::DAVIDS_SILVER_BOOK.id(),
                                        ItemId::ELIZABETHS_SILVER_NEEDLE.id(),
                                        ItemId::FRANKS_SILVER_POT.id(),
                                        ItemId::ANNAS_SILVER_NECKLACE_FLOUR.id(),
                                        ItemId::BOBS_SILVER_TEACUP_FLOUR.id(),
                                        ItemId::CAROLS_SILVER_BOTTLE_FLOUR.id(),
                                        ItemId::DAVIDS_SILVER_BOOK_FLOUR.id(),
                                        ItemId::ELIZABETHS_SILVER_NEEDLE_FLOUR.id(),
                                        ItemId::FRANKS_SILVER_POT_FLOUR.id(),
                                    ];
                                    //threads + fingerprints + scene items
                                    //original family items
                                    //coated with flour
                                    let mut amt: i32 = 0;
                                    //removes all
                                    for item_id in item_ids.to_vec() {
                                        amt = player
                                            .get_carried_items(cx)?
                                            .get_inventory(cx)?
                                            .count_id_i32(cx, item_id)?
                                            .max(0);
                                        let _ = player
                                            .get_carried_items(cx)?
                                            .remove(cx, Some(Item::new_i32_i32(cx, item_id, amt)?))?;
                                    }
                                    player
                                        .send_quest_complete(
                                            cx,
                                            fastrsc_content_api::api::constants::quests::MURDER_MYSTERY,
                                        )
                                        .await?;
                                    npcsay(cx, Some(player), Some(n), &["Please accept this reward from the family!"])
                                        .await?;
                                    player.message(cx, Some("You received 2000 gold!"))?;
                                    give(cx, Some(player), ItemId::COINS.id(), 2000)?;
                                    player.get_cache(cx)?.remove_strs(
                                        cx,
                                        &[
                                            "evidence", "culprit", "p_anna", "p_bob", "p_carol", "p_eliza", "p_david",
                                            "p_frank",
                                        ],
                                    )?;
                                    player.get_cache(cx)?.remove_strs(
                                        cx,
                                        &["p_anna2", "p_bob2", "p_carol2", "p_eliza2", "p_david2", "p_frank2"],
                                    )?;
                                    player.get_cache(cx)?.remove_strs(
                                        cx,
                                        &["murder_anna", "murder_bob", "murder_frank", "murder_eliz", "murder_david"],
                                    )?;
                                    player.get_cache(cx)?.remove_strs(cx, &["thread", "poison_opt", "poison_opt2"])?;
                                } else {
                                    //1 piece
                                    if ((player.get_cache(cx)?.has_key(cx, Some("thread"))?
                                        ^ player.get_cache(cx)?.has_key(cx, Some("evidence"))?)
                                        ^ player.get_cache(cx)?.has_key(cx, Some("culprit"))?)
                                        ^ ((player.get_cache(cx)?.has_key(cx, Some("thread"))?
                                            && player.get_cache(cx)?.has_key(cx, Some("evidence"))?)
                                            && player.get_cache(cx)?.has_key(cx, Some("culprit"))?)
                                    {
                                        if player.get_cache(cx)?.has_key(cx, Some("thread"))? {
                                            self.thread_dialogue(cx, player, n).await?;
                                            return Ok(());
                                        } else if player.get_cache(cx)?.has_key(cx, Some("evidence"))? {
                                            self.evidence_dialogue(cx, player, n).await?;
                                            return Ok(());
                                        } else if player.get_cache(cx)?.has_key(cx, Some("culprit"))? {
                                            self.fingerprint_dialogue(cx, player, n).await?;
                                            return Ok(());
                                        }
                                    } else {
                                        //2 pieces
                                        if player.get_cache(cx)?.has_key(cx, Some("thread"))?
                                            && player.get_cache(cx)?.has_key(cx, Some("evidence"))?
                                        {
                                            //do not send over
                                            let subopt: i32 = multi_player_npc_bool_strs(
                                                cx,
                                                player,
                                                Some(n),
                                                false,
                                                &[
                                                    "I have proof that it wasn't any of the servants",
                                                    "I have proof one of the family lied about the poison",
                                                ],
                                            )
                                            .await?;
                                            if subopt == 0 {
                                                self.thread_dialogue(cx, player, n).await?;
                                                return Ok(());
                                            } else if subopt == 1 {
                                                self.evidence_dialogue(cx, player, n).await?;
                                                return Ok(());
                                            }
                                        } else if player.get_cache(cx)?.has_key(cx, Some("thread"))?
                                            && player.get_cache(cx)?.has_key(cx, Some("culprit"))?
                                        {
                                            let subopt: i32 = multi_player_npc_bool_strs(
                                                cx,
                                                player,
                                                Some(n),
                                                false,
                                                &[
                                                    "I have proof that it wasn't any of the servants",
                                                    "I have the fingerprints of the culprit",
                                                ],
                                            )
                                            .await?;
                                            if subopt == 0 {
                                                self.thread_dialogue(cx, player, n).await?;
                                                return Ok(());
                                            } else if subopt == 1 {
                                                self.fingerprint_dialogue(cx, player, n).await?;
                                                return Ok(());
                                            }
                                        } else if player.get_cache(cx)?.has_key(cx, Some("evidence"))?
                                            && player.get_cache(cx)?.has_key(cx, Some("culprit"))?
                                        {
                                            let subopt: i32 = multi_player_npc_bool_strs(
                                                cx,
                                                player,
                                                Some(n),
                                                false,
                                                &[
                                                    "I have proof one of the family lied about the poison",
                                                    "I have the fingerprints of the culprit",
                                                ],
                                            )
                                            .await?;
                                            if subopt == 0 {
                                                self.evidence_dialogue(cx, player, n).await?;
                                                return Ok(());
                                            } else if subopt == 1 {
                                                self.fingerprint_dialogue(cx, player, n).await?;
                                                return Ok(());
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    -1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Excellent work on solving the murder",
                                "All of the guards I know are very impressed",
                                "And don't worry, we have the murderer under guard",
                                "until they can be taken to trial",
                            ],
                        )
                        .await?;
                    }
                    _ => {}
                }
            } else {
                /* START SINCLAIRS **/
                if ((n.get_id(cx)? == NpcId::BOB_SINCLAIR.id()) || (n.get_id(cx)? == NpcId::FRANK_SINCLAIR.id()))
                    || (n.get_id(cx)? == NpcId::DAVID_SINCLAIR.id())
                {
                    if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                        player.message(cx, Some("he is ignoring you"))?;
                    } else if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                        npcsay(cx, Some(player), Some(n), &["Apparently you aren't as stupid as you look"]).await?;
                    } else {
                        MurderMystery::sinclair_suspect_dialogue(cx, player, n).await?;
                    }
                } else if ((n.get_id(cx)? == NpcId::ANNA_SINCLAIR.id())
                    || (n.get_id(cx)? == NpcId::ELIZABETH_SINCLAIR.id()))
                    || (n.get_id(cx)? == NpcId::CAROL_SINCLAIR.id())
                {
                    if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                        player.message(cx, Some("she is ignoring you"))?;
                    } else if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                        npcsay(cx, Some(player), Some(n), &["Apparently you aren't as stupid as you look"]).await?;
                    } else {
                        MurderMystery::sinclair_suspect_dialogue(cx, player, n).await?;
                    }
                } else {
                    /* START OTHER NPCS **/
                    if n.get_id(cx)? == NpcId::HOBBES_THE_BUTLER.id() {
                        if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                            npcsay(cx, Some(player), Some(n), &["This is private property! Please leave!"]).await?;
                        } else if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                            npcsay(cx, Some(player), Some(n), &["Thank you for all your help in solving the murder"])
                                .await?;
                        } else {
                            self.other_suspect_dialogue(cx, player, n).await?;
                        }
                    } else if n.get_id(cx)? == NpcId::LOUISA_THE_COOK.id() {
                        if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["I'm far too upset to talk to random people right now"],
                            )
                            .await?;
                        } else if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                            npcsay(cx, Some(player), Some(n), &["Thank you for all your help in solving the murder"])
                                .await?;
                        } else {
                            self.other_suspect_dialogue(cx, player, n).await?;
                        }
                    } else if n.get_id(cx)? == NpcId::STANFORD_THE_GARDENER.id() {
                        if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Have you no shame? we are all grieving at the moment"],
                            )
                            .await?;
                        } else if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                            npcsay(cx, Some(player), Some(n), &["Thank you for all your help in solving the murder"])
                                .await?;
                        } else {
                            self.other_suspect_dialogue(cx, player, n).await?;
                        }
                    } else if n.get_id(cx)? == NpcId::PIERRE_THE_DOG_HANDLER.id() {
                        if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                            npcsay(cx, Some(player), Some(n), &["The Guards told me not to talk to anyone"]).await?;
                        } else if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                            npcsay(cx, Some(player), Some(n), &["Thank you for all your help in solving the murder"])
                                .await?;
                        } else {
                            self.other_suspect_dialogue(cx, player, n).await?;
                        }
                    } else if n.get_id(cx)? == NpcId::MAN_SINCLAIR_MANSION.id() {
                        if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Theres some kind of commotion up at the Sinclair place",
                                    "I hear. Not surprising all things considered",
                                ],
                            )
                            .await?;
                        } else if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["I heard you solved the murder", "Was I of any help to you at all?"],
                            )
                            .await?;
                        } else {
                            say(cx, Some(player), Some(n), &["I'm investigating the murder up at the Sinclair place"])
                                .await?;
                            npcsay(cx, Some(player), Some(n), &["Murder is it?", "Well, i'm not really surprised..."])
                                .await?;
                            let mut menu: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &[
                                    "What can you tell me about the Sinclairs?",
                                    "Who do you think was responsible?",
                                    "Why do the Sinclairs live so far from town?",
                                    "I think the butler did it",
                                    "I am so confused about who did it",
                                ],
                            )
                            .await?;
                            if menu == 0 {
                                npcsay(cx, Some(player), Some(n), &["Well, what do you want to know?"]).await?;
                                let menu2: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &[
                                        "Tell me about Lord Sinclair",
                                        "what can you tell me about his sons?",
                                        "what can you tell me about his daughters?",
                                    ],
                                )
                                .await?;
                                if menu2 == 0 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Old Lord Sinclair was a great man with a lot of",
                                            "respect in these parts. More than his worthless",
                                            "children have anyway",
                                        ],
                                    )
                                    .await?;
                                    say(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["His children? They have something to gain by his death?"],
                                    )
                                    .await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["yes. you could say that. not that im one to gossip"],
                                    )
                                    .await?;
                                } else if menu2 == 1 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "His sons eh? They all have their own skeletons",
                                            "In their cupboards. You'll have to be more specific.",
                                            "Who are you interested in exactly?",
                                        ],
                                    )
                                    .await?;
                                    let menu3: i32 = multi(
                                        cx,
                                        player,
                                        Some(n),
                                        &["Tell me about Bob", "Tell me about David", "Tell me about Frank"],
                                    )
                                    .await?;
                                    if menu3 == 0 {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "Bob is an odd character indeed...",
                                                "I'm not one to gossip, but I heard",
                                                "Bob is addicted to Tea. He can't make it through the day",
                                                "Without having at least 20 cups!",
                                                "You might not think thats such a big thing,",
                                                "But he has spent thousands of gold to feed his habit",
                                                "At one point he stole a lot of silverware from the kitchen",
                                                "and pawned it just so he could afford to buy his daily",
                                                "tea allowance. If his father ever found out, he would",
                                                "be in so much trouble... he might even get disowned",
                                            ],
                                        )
                                        .await?;
                                    } else if menu3 == 1 {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "David... oh david...",
                                                "not many people know this, but David really",
                                                "has an anger problem. Hes always screaming and shouting",
                                                "at the household servants when hes angry, and they live",
                                                "in a state of fear, always walking on eggshells around him",
                                                "but none of them have the courage to talk to his father about",
                                                "his behaviour. If they did Lord Sinclair would almost certainly",
                                                "kick him out of the house, as some of the servants have",
                                                "been there longer than he has, and he definitely",
                                                "has no right to treat them like he does... but",
                                                "I'm not one to gossip about people.",
                                            ],
                                        )
                                        .await?;
                                    } else if menu3 == 2 {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "I'm not one to talk ill of people behind their back",
                                                "but frank is a real piece of work. He is an absolutely",
                                                "terrible gambler... he can't pass 2 dogs in the street",
                                                "without putting a bet on which one will bark first",
                                                "He has already squandered all of his allowance, and I heard",
                                                "he had stolen a number of paintings of his Fathers to sell",
                                                "to try and cover his debts, but he still owes a lot of",
                                                "people a lot of money. If his Father ever found out, he would",
                                                "stop his income, and then he would be in serious trouble",
                                            ],
                                        )
                                        .await?;
                                    }
                                } else if menu2 == 2 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "His daughters eh? They're all nasty pieces of work",
                                            "which of them specifically did you want to know about?",
                                        ],
                                    )
                                    .await?;
                                    let menu4: i32 = multi(
                                        cx,
                                        player,
                                        Some(n),
                                        &["Tell me about Anna", "Tell me about Carol", "Tell me about Elizabeth"],
                                    )
                                    .await?;
                                    if menu4 == 0 {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "Anna... ah yes...",
                                                "Anna has 2 great loves:",
                                                "Sewing and Gardening. But one thing",
                                                "she has kept secret is that she once had",
                                                "an affair with Stanford the gardener",
                                                "and tried to get him fired when they broke up",
                                                "by killing all of the flowers in the garden",
                                                "If her father ever found out she had done that",
                                                "He would be so furious he would probably disown her",
                                            ],
                                        )
                                        .await?;
                                    } else if menu4 == 1 {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "Oh Carol... she is such a fool",
                                                "You didn't hear this from me, but I heard",
                                                "a while ago she was conned out of a lot of money",
                                                "by a travelling salesman who sold her a box full",
                                                "of beans by telling her they were magic. But they weren't.",
                                                "She sold some rare books from the library to cover her debts",
                                                "But her father would be incredibly annoyed",
                                                "If he ever found out - he might even throw her out of the house",
                                            ],
                                        )
                                        .await?;
                                    } else if menu4 == 2 {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "Elizabeth? Elizabeth has a strange problem",
                                                "She cannot help herself, but is always stealing small",
                                                "objects - its pretty sad that she is rich enough to afford",
                                                "to buy things, but would rather steal them instead.",
                                                "Now, I don't want to spread stories, but I heard",
                                                "She even stole a silver needle from her father that",
                                                "had great sentimental value for him. He was devestated when",
                                                "it was lost, and cried for a week thinking he had lost it",
                                                "If he ever found out that it was her who had stolen it",
                                                "He would go absolutely mental, maybe even disowning her",
                                            ],
                                        )
                                        .await?;
                                    }
                                }
                            } else if menu == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "well, I guess it could have been an intruder",
                                        "but with that big guard dog of theirs",
                                        "I seriously doubt it.",
                                        "I suspect it was someone closer to home...",
                                        "Especially as I heard that that poison salesman",
                                        "in the seers village made a big sale to one",
                                        "of the family the other day.",
                                    ],
                                )
                                .await?;
                            } else if menu == 2 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Well, they used to live in the big castle",
                                        "but old Lord Sinclair gave it up so that those",
                                        "strange knights could live there instead",
                                        "So the king built him a new house to the North",
                                        "Its more cramped than his old place, but he seemed to like it",
                                        "his children were furious at him for doing it though",
                                    ],
                                )
                                .await?;
                            } else if menu == 3 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "And I think you've been reading too many",
                                        "cheap detective novels",
                                        "Hobbes is kind of uptight, but his loyalty",
                                        "to Old Lord Sinclair is beyond question",
                                    ],
                                )
                                .await?;
                            } else if menu == 4 {
                                say(cx, Some(player), Some(n), &["think you could give me any hints?"]).await?;
                                let hint: i32 = data_conversions::random(cx, 0, 4)?;
                                match hint {
                                    0 => {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "well, I dont know if its related",
                                                "But I heard from that Poison Salesman in town",
                                                "That he sold some poison to one of the family the other day",
                                                "I don't think he has any stock left now though...",
                                            ],
                                        )
                                        .await?;
                                    }
                                    1 => {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "Well I don't know how much help this is",
                                                "but I heard that their guard dog will bark loudly at anyone",
                                                "it doesn't recognise",
                                                "maybe you should find out if anyone heard anything suspicious?",
                                            ],
                                        )
                                        .await?;
                                    }
                                    2 => {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "Well, this might be of some help to you",
                                                "My father was in the guards when he was younger",
                                                "and he always said that there isn't a crime that can't be",
                                                "solved through careful examination of the crime scene",
                                                "and all surrounding areas",
                                            ],
                                        )
                                        .await?;
                                    }
                                    3 => {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "I don't know how much help this is to you",
                                                "but my dad was in the guard once",
                                                "and he told me that the marks on your hands",
                                                "Are totally unique. He called them 'finger prints'",
                                                "He said you can find them easily on any shiny metallic surface",
                                                "By using a fine powder to mark out where the marks are",
                                                "and then using some sticky paper to lift the print from the object",
                                                "I bet if you could find a way to get everyones 'finger prints'",
                                                "you could solve the crime pretty easily",
                                            ],
                                        )
                                        .await?;
                                    }
                                    4 => {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "My father used to be in the guard.",
                                                "He always wrote himself notes on a piece of paper",
                                                "so he could keep track of information easily.",
                                                "Maybe you should try that?",
                                                "Don't forget to thank me if I help you solve the case!",
                                            ],
                                        )
                                        .await?;
                                    }
                                    _ => {}
                                }
                            }
                        }
                    } else if n.get_id(cx)? == NpcId::DONOVAN_THE_HANDYMAN.id() {
                        if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                            npcsay(cx, Some(player), Some(n), &["I have no interest in talking to gawkers"]).await?;
                        } else if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                            npcsay(cx, Some(player), Some(n), &["Thank you for all your help in solving the murder"])
                                .await?;
                        } else {
                            self.other_suspect_dialogue(cx, player, n).await?;
                        }
                    } else if n.get_id(cx)? == NpcId::MARY_THE_MAID.id() {
                        if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                            player.message(cx, Some("she is ignoring you"))?;
                        } else if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                            npcsay(cx, Some(player), Some(n), &["Thank you for all your help in solving the murder"])
                                .await?;
                        } else {
                            self.other_suspect_dialogue(cx, player, n).await?;
                        }
                    } else if n.get_id(cx)? == NpcId::POISON_SALESMAN.id() {
                        match player.get_quest_stage_quest_interface(cx, self.rc())? {
                            0 => {
                                say(cx, Some(player), Some(n), &["Hi."]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "I'm afraid I'm all sold out of poison at the moment.",
                                        "People know a bargain when they see it!",
                                    ],
                                )
                                .await?;
                            }
                            1 => {
                                say(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["I'm investigating the murder at the Sinclair house."],
                                )
                                .await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "There was a murder at the Sinclair House???",
                                        "Thats terrible! And I was only there the other day too",
                                        "They bought the last of my Patented Multi Purpose Poison!",
                                    ],
                                )
                                .await?;
                                let mut menu: i32 = 0;
                                if player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::MURDER_SCENE_POT.id(),
                                    Some(false),
                                )? {
                                    menu = multi(
                                        cx,
                                        player,
                                        Some(n),
                                        &[
                                            "Patented Multi Purpose Poison?",
                                            "Who did you sell Poison to at the house?",
                                            "Can I buy some Poison?",
                                            "I have this pot I found at the murder scene...",
                                        ],
                                    )
                                    .await?;
                                } else {
                                    menu = multi(
                                        cx,
                                        player,
                                        Some(n),
                                        &[
                                            "Patented Multi Purpose Poison?",
                                            "Who did you sell Poison to at the house?",
                                            "Can I buy some Poison?",
                                        ],
                                    )
                                    .await?;
                                }
                                if menu == 0 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Aaaaah... a miracle of modern apothecarys, this exclusive",
                                            "concoction has been tested on all known forms of life",
                                            "and been proven to kill them all in varying dilutions",
                                            "from cockroaches to king dragons",
                                            "so incredibly versatile, it can be used as pest",
                                            "control, a cleansing agent, drain cleaner, metal polish",
                                            "and washes whiter than white, all with our uniquely",
                                            "fragrant concoction that is immediately recognisable",
                                            "across the land as Peter Potters Patented Poison potion",
                                        ],
                                    )
                                    .await?;
                                    mes(cx, &["The salesman stops for breath"])?;
                                    delay(cx, 3).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "I'd love to sell you some but I've sold out recently",
                                            "Thats just how good it is! Three hundred and Twenty",
                                            "Eight people in this area alone cannot be wrong!",
                                            "Nine out of Ten poisoners prefer it in controlled tests!",
                                            "Can I help you with anything else?",
                                            "Perhaps I can take your name and add it to our mailing list",
                                            "Of poison users? We will only send you information related to",
                                            "the use of poison and other Peter Potter Products",
                                        ],
                                    )
                                    .await?;
                                    say(cx, Some(player), Some(n), &["uh... no, its ok"]).await?;
                                } else if menu == 1 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Well, Peter Potters Patented Multi Purpose Poison",
                                            "is a product of such obvious quality that I am",
                                            "glad to say I managed to sell a bottle to each of the",
                                            "Sinclairs - Anna, Bob, Carol, David, Elizabeth and Frank",
                                            "all bought a bottle - in fact they bought the last of my supplies",
                                            "Maybe I can take your name and address, and I will",
                                            "personally come and visit you when stocks return?",
                                        ],
                                    )
                                    .await?;
                                    if !player.get_cache(cx)?.has_key(cx, Some("poison_opt"))? {
                                        player.get_cache(cx)?.store(cx, Some("poison_opt"), true)?;
                                    }
                                    say(cx, Some(player), Some(n), &["uh... no, its ok"]).await?;
                                } else if menu == 2 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "I'm afraid I am totally out of stock at the moment",
                                            "After my successful trip to the Sinclair's House the other day",
                                            "but don't worry, our factories are working overtime",
                                            "to produce Peter Potters Patented Multi Purpose Poison",
                                            "possibly the finest multi purpose poison and cleaner yet",
                                            "available to the general market. And its unique fragrance",
                                            "makes it the number one choice for cleaners, and exterminators",
                                            "the whole country over",
                                        ],
                                    )
                                    .await?;
                                } else if menu == 3 {
                                    player.message(cx, Some("You show the poison salesman the pot you found at"))?;
                                    player.message(cx, Some("The murder scene with the unusual smell"))?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "hmmm... yes, that smells exactly like my",
                                            "Patented Multi Purpose Poison, but I don't see how it could be",
                                            "It quite clearly says on the label of all bottles",
                                            "not to be taken internally - extremely poisonous",
                                        ],
                                    )
                                    .await?;
                                    say(cx, Some(player), Some(n), &["Perhaps someone else put it in his wine?"])
                                        .await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["yes... I suppose that could have happened..."],
                                    )
                                    .await?;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
impl UseInvTrigger for MurderMystery {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok((((((((((((((((compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::A_SILVER_DAGGER.id(),
            ItemId::POT_OF_FLOUR.id(),
        )? || compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::ANNAS_SILVER_NECKLACE.id(),
            ItemId::POT_OF_FLOUR.id(),
        )?) || compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::BOBS_SILVER_TEACUP.id(),
            ItemId::POT_OF_FLOUR.id(),
        )?) || compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::CAROLS_SILVER_BOTTLE.id(),
            ItemId::POT_OF_FLOUR.id(),
        )?) || compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::DAVIDS_SILVER_BOOK.id(),
            ItemId::POT_OF_FLOUR.id(),
        )?) || compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::ELIZABETHS_SILVER_NEEDLE.id(),
            ItemId::POT_OF_FLOUR.id(),
        )?) || compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::FRANKS_SILVER_POT.id(),
            ItemId::POT_OF_FLOUR.id(),
        )?) || compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::MURDER_SCENE_POT.id(),
            ItemId::POT_OF_FLOUR.id(),
        )?) || compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::A_SILVER_DAGGER_FLOUR.id(),
            ItemId::FLYPAPER.id(),
        )?) || compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::ANNAS_SILVER_NECKLACE_FLOUR.id(),
            ItemId::FLYPAPER.id(),
        )?) || compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::BOBS_SILVER_TEACUP_FLOUR.id(),
            ItemId::FLYPAPER.id(),
        )?) || compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::CAROLS_SILVER_BOTTLE_FLOUR.id(),
            ItemId::FLYPAPER.id(),
        )?) || compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::DAVIDS_SILVER_BOOK_FLOUR.id(),
            ItemId::FLYPAPER.id(),
        )?) || compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::ELIZABETHS_SILVER_NEEDLE_FLOUR.id(),
            ItemId::FLYPAPER.id(),
        )?) || compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::FRANKS_SILVER_POT_FLOUR.id(),
            ItemId::FLYPAPER.id(),
        )?) || ((item1.get_catalog_id(cx)? == ItemId::UNIDENTIFIED_FINGERPRINT.id())
            && data_conversions::in_array(
                cx,
                Some(arr![
                    ItemId::ANNAS_FINGERPRINT.id(),
                    ItemId::BOBS_FINGERPRINT.id(),
                    ItemId::CAROLS_FINGERPRINT.id(),
                    ItemId::DAVIDS_FINGERPRINT.id(),
                    ItemId::ELIZABETHS_FINGERPRINT.id(),
                    ItemId::FRANKS_FINGERPRINT.id(),
                ]),
                item2.get_catalog_id(cx)?,
            )?))
            || ((item2.get_catalog_id(cx)? == ItemId::UNIDENTIFIED_FINGERPRINT.id())
                && data_conversions::in_array(
                    cx,
                    Some(arr![
                        ItemId::ANNAS_FINGERPRINT.id(),
                        ItemId::BOBS_FINGERPRINT.id(),
                        ItemId::CAROLS_FINGERPRINT.id(),
                        ItemId::DAVIDS_FINGERPRINT.id(),
                        ItemId::ELIZABETHS_FINGERPRINT.id(),
                        ItemId::FRANKS_FINGERPRINT.id(),
                    ]),
                    item1.get_catalog_id(cx)?,
                )?));
    }
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if compare_items_ids(cx, item1, item2, ItemId::A_SILVER_DAGGER.id(), ItemId::POT_OF_FLOUR.id())? {
                player.message(cx, Some("You sprinkle a small amount of flour on the murderweapon"))?;
                player.message(cx, Some("the murderweapon is now coated with a thin layer of flour"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?;
                let _ =
                    player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::POT.id())?))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::A_SILVER_DAGGER.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::A_SILVER_DAGGER_FLOUR.id())?))?;
            } else if compare_items_ids(cx, item1, item2, ItemId::A_SILVER_DAGGER_FLOUR.id(), ItemId::FLYPAPER.id())? {
                player.message(cx, Some("You use the flypaper on the floury dagger"))?;
                player.message(cx, Some("You have a clean impression of the murderers finger prints"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::A_SILVER_DAGGER_FLOUR.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::A_SILVER_DAGGER.id())?))?;
                give(cx, Some(player), ItemId::UNIDENTIFIED_FINGERPRINT.id(), 1)?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FLYPAPER.id())?))?;
            } else if compare_items_ids(
                cx,
                item1,
                item2,
                ItemId::ANNAS_SILVER_NECKLACE.id(),
                ItemId::POT_OF_FLOUR.id(),
            )? {
                player.message(cx, Some("You sprinkle the flour on Annas Necklace"))?;
                player.message(cx, Some("the necklace is now coated with a thin layer of flour"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?;
                let _ =
                    player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::POT.id())?))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::ANNAS_SILVER_NECKLACE.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::ANNAS_SILVER_NECKLACE_FLOUR.id())?))?;
            } else if compare_items_ids(
                cx,
                item1,
                item2,
                ItemId::ANNAS_SILVER_NECKLACE_FLOUR.id(),
                ItemId::FLYPAPER.id(),
            )? {
                player.message(cx, Some("You use the flypaper on the flour covered Necklace"))?;
                player.message(cx, Some("You have a clean impression of Annas finger prints"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::ANNAS_SILVER_NECKLACE_FLOUR.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::ANNAS_SILVER_NECKLACE.id())?))?;
                give(cx, Some(player), ItemId::ANNAS_FINGERPRINT.id(), 1)?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FLYPAPER.id())?))?;
            } else if compare_items_ids(cx, item1, item2, ItemId::BOBS_SILVER_TEACUP.id(), ItemId::POT_OF_FLOUR.id())? {
                player.message(cx, Some("You sprinkle the flour on Bobs Cup"))?;
                player.message(cx, Some("the cup is now coated with a thin layer of flour"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?;
                let _ =
                    player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::POT.id())?))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ =
                    player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BOBS_SILVER_TEACUP.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::BOBS_SILVER_TEACUP_FLOUR.id())?))?;
            } else if compare_items_ids(cx, item1, item2, ItemId::BOBS_SILVER_TEACUP_FLOUR.id(), ItemId::FLYPAPER.id())?
            {
                player.message(cx, Some("You use the flypaper on the flour covered Cup"))?;
                player.message(cx, Some("You have a clean impression of Bobs finger prints"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::BOBS_SILVER_TEACUP_FLOUR.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::BOBS_SILVER_TEACUP.id())?))?;
                give(cx, Some(player), ItemId::BOBS_FINGERPRINT.id(), 1)?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FLYPAPER.id())?))?;
            } else if compare_items_ids(cx, item1, item2, ItemId::CAROLS_SILVER_BOTTLE.id(), ItemId::POT_OF_FLOUR.id())?
            {
                player.message(cx, Some("You sprinkle the flour on Carols Bottle"))?;
                player.message(cx, Some("the bottle is now coated with a thin layer of flour"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?;
                let _ =
                    player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::POT.id())?))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::CAROLS_SILVER_BOTTLE.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::CAROLS_SILVER_BOTTLE_FLOUR.id())?))?;
            } else if compare_items_ids(
                cx,
                item1,
                item2,
                ItemId::CAROLS_SILVER_BOTTLE_FLOUR.id(),
                ItemId::FLYPAPER.id(),
            )? {
                player.message(cx, Some("You use the flypaper on the flour covered Bottle"))?;
                player.message(cx, Some("You have a clean impression of Carols finger prints"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::CAROLS_SILVER_BOTTLE_FLOUR.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::CAROLS_SILVER_BOTTLE.id())?))?;
                give(cx, Some(player), ItemId::CAROLS_FINGERPRINT.id(), 1)?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FLYPAPER.id())?))?;
            } else if compare_items_ids(cx, item1, item2, ItemId::DAVIDS_SILVER_BOOK.id(), ItemId::POT_OF_FLOUR.id())? {
                player.message(cx, Some("You sprinkle the flour on Davids Book"))?;
                player.message(cx, Some("the book is now coated with a thin layer of flour"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?;
                let _ =
                    player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::POT.id())?))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ =
                    player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DAVIDS_SILVER_BOOK.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::DAVIDS_SILVER_BOOK_FLOUR.id())?))?;
            } else if compare_items_ids(cx, item1, item2, ItemId::DAVIDS_SILVER_BOOK_FLOUR.id(), ItemId::FLYPAPER.id())?
            {
                player.message(cx, Some("You use the flypaper on the flour covered Book"))?;
                player.message(cx, Some("You have a clean impression of Davids finger prints"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::DAVIDS_SILVER_BOOK_FLOUR.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::DAVIDS_SILVER_BOOK.id())?))?;
                give(cx, Some(player), ItemId::DAVIDS_FINGERPRINT.id(), 1)?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FLYPAPER.id())?))?;
            } else if compare_items_ids(
                cx,
                item1,
                item2,
                ItemId::ELIZABETHS_SILVER_NEEDLE.id(),
                ItemId::POT_OF_FLOUR.id(),
            )? {
                player.message(cx, Some("You sprinkle the flour on Elizabeths Needle"))?;
                player.message(cx, Some("the needle is now coated with a thin layer of flour"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?;
                let _ =
                    player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::POT.id())?))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::ELIZABETHS_SILVER_NEEDLE.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::ELIZABETHS_SILVER_NEEDLE_FLOUR.id())?))?;
            } else if compare_items_ids(
                cx,
                item1,
                item2,
                ItemId::ELIZABETHS_SILVER_NEEDLE_FLOUR.id(),
                ItemId::FLYPAPER.id(),
            )? {
                player.message(cx, Some("You use the flypaper on the flour covered Needle"))?;
                player.message(cx, Some("You have a clean impression of Elizabeths finger prints"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::ELIZABETHS_SILVER_NEEDLE_FLOUR.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::ELIZABETHS_SILVER_NEEDLE.id())?))?;
                give(cx, Some(player), ItemId::ELIZABETHS_FINGERPRINT.id(), 1)?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FLYPAPER.id())?))?;
            } else if compare_items_ids(cx, item1, item2, ItemId::FRANKS_SILVER_POT.id(), ItemId::POT_OF_FLOUR.id())? {
                player.message(cx, Some("You sprinkle the flour on Franks Pot"))?;
                player.message(cx, Some("the pot is now coated with a thin layer of flour"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?;
                let _ =
                    player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::POT.id())?))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ =
                    player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FRANKS_SILVER_POT.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::FRANKS_SILVER_POT_FLOUR.id())?))?;
            } else if compare_items_ids(cx, item1, item2, ItemId::FRANKS_SILVER_POT_FLOUR.id(), ItemId::FLYPAPER.id())?
            {
                player.message(cx, Some("You use the flypaper on the flour covered Pot"))?;
                player.message(cx, Some("You have a clean impression of Franks finger prints"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::FRANKS_SILVER_POT_FLOUR.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::FRANKS_SILVER_POT.id())?))?;
                give(cx, Some(player), ItemId::FRANKS_FINGERPRINT.id(), 1)?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FLYPAPER.id())?))?;
            } else if compare_items_ids(cx, item1, item2, ItemId::MURDER_SCENE_POT.id(), ItemId::POT_OF_FLOUR.id())? {
                player.message(cx, Some("You sprinkle a small amount of flour on the strange smelling pot"))?;
                player.message(cx, Some("The surface isn't shiny enough to take a fingerprint from"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?;
                let _ =
                    player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, ItemId::POT.id())?))?;
            } else if ((item1.get_catalog_id(cx)? == ItemId::UNIDENTIFIED_FINGERPRINT.id())
                && data_conversions::in_array(
                    cx,
                    Some(arr![
                        ItemId::ANNAS_FINGERPRINT.id(),
                        ItemId::BOBS_FINGERPRINT.id(),
                        ItemId::CAROLS_FINGERPRINT.id(),
                        ItemId::DAVIDS_FINGERPRINT.id(),
                        ItemId::ELIZABETHS_FINGERPRINT.id(),
                        ItemId::FRANKS_FINGERPRINT.id(),
                    ]),
                    item2.get_catalog_id(cx)?,
                )?)
                || ((item2.get_catalog_id(cx)? == ItemId::UNIDENTIFIED_FINGERPRINT.id())
                    && data_conversions::in_array(
                        cx,
                        Some(arr![
                            ItemId::ANNAS_FINGERPRINT.id(),
                            ItemId::BOBS_FINGERPRINT.id(),
                            ItemId::CAROLS_FINGERPRINT.id(),
                            ItemId::DAVIDS_FINGERPRINT.id(),
                            ItemId::ELIZABETHS_FINGERPRINT.id(),
                            ItemId::FRANKS_FINGERPRINT.id(),
                        ]),
                        item1.get_catalog_id(cx)?,
                    )?)
            {
                if (item1.get_catalog_id(cx)? == ItemId::DAVIDS_FINGERPRINT.id())
                    || (item2.get_catalog_id(cx)? == ItemId::DAVIDS_FINGERPRINT.id())
                {
                    if player.get_cache(cx)?.has_key(cx, Some("murder_david"))? {
                        player.message(cx, Some("The fingerprints are an exact match to Davids"))?;
                        // The trigger's item is still carried at the plugin's first run (design §2, U178).
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::UNIDENTIFIED_FINGERPRINT.id())?))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::MURDERERS_FINGERPRINT.id())?))?;
                        if !player.get_cache(cx)?.has_key(cx, Some("culprit"))? {
                            player.get_cache(cx)?.store(cx, Some("culprit"), true)?;
                        }
                    } else {
                        player.message(cx, Some("They don't seem to be the same"))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::DAVIDS_FINGERPRINT.id())?))?;
                        player.message(cx, Some("I guess that clears David of the crime"))?;
                        delay(cx, 2).await?;
                        player.message(cx, Some("You destroy the useless fingerprint"))?;
                    }
                } else if (item1.get_catalog_id(cx)? == ItemId::BOBS_FINGERPRINT.id())
                    || (item2.get_catalog_id(cx)? == ItemId::BOBS_FINGERPRINT.id())
                {
                    if player.get_cache(cx)?.has_key(cx, Some("murder_bob"))? {
                        player.message(cx, Some("The fingerprints are an exact match to Bobs"))?;
                        // The trigger's item is still carried at the plugin's first run (design §2, U178).
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::UNIDENTIFIED_FINGERPRINT.id())?))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::MURDERERS_FINGERPRINT.id())?))?;
                        if !player.get_cache(cx)?.has_key(cx, Some("culprit"))? {
                            player.get_cache(cx)?.store(cx, Some("culprit"), true)?;
                        }
                    } else {
                        player.message(cx, Some("They don't seem to be the same"))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::BOBS_FINGERPRINT.id())?))?;
                        player.message(cx, Some("I guess that clears Bob of the crime"))?;
                        delay(cx, 2).await?;
                        player.message(cx, Some("You destroy the useless fingerprint"))?;
                    }
                } else if (item1.get_catalog_id(cx)? == ItemId::ELIZABETHS_FINGERPRINT.id())
                    || (item2.get_catalog_id(cx)? == ItemId::ELIZABETHS_FINGERPRINT.id())
                {
                    if player.get_cache(cx)?.has_key(cx, Some("murder_eliz"))? {
                        player.message(cx, Some("The fingerprints are an exact match to Elizabeths"))?;
                        // The trigger's item is still carried at the plugin's first run (design §2, U178).
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::UNIDENTIFIED_FINGERPRINT.id())?))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::MURDERERS_FINGERPRINT.id())?))?;
                        if !player.get_cache(cx)?.has_key(cx, Some("culprit"))? {
                            player.get_cache(cx)?.store(cx, Some("culprit"), true)?;
                        }
                    } else {
                        player.message(cx, Some("They don't seem to be the same"))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::ELIZABETHS_FINGERPRINT.id())?))?;
                        player.message(cx, Some("I guess that clears Elizabeth of the crime"))?;
                        delay(cx, 2).await?;
                        player.message(cx, Some("You destroy the useless fingerprint"))?;
                    }
                } else if (item1.get_catalog_id(cx)? == ItemId::ANNAS_FINGERPRINT.id())
                    || (item2.get_catalog_id(cx)? == ItemId::ANNAS_FINGERPRINT.id())
                {
                    if player.get_cache(cx)?.has_key(cx, Some("murder_anna"))? {
                        player.message(cx, Some("The fingerprints are an exact match to Annas"))?;
                        // The trigger's item is still carried at the plugin's first run (design §2, U178).
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::UNIDENTIFIED_FINGERPRINT.id())?))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::MURDERERS_FINGERPRINT.id())?))?;
                        if !player.get_cache(cx)?.has_key(cx, Some("culprit"))? {
                            player.get_cache(cx)?.store(cx, Some("culprit"), true)?;
                        }
                    } else {
                        player.message(cx, Some("They don't seem to be the same"))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::ANNAS_FINGERPRINT.id())?))?;
                        player.message(cx, Some("I guess that clears Anna of the crime"))?;
                        delay(cx, 2).await?;
                        player.message(cx, Some("You destroy the useless fingerprint"))?;
                    }
                } else if (item1.get_catalog_id(cx)? == ItemId::CAROLS_FINGERPRINT.id())
                    || (item2.get_catalog_id(cx)? == ItemId::CAROLS_FINGERPRINT.id())
                {
                    if player.get_cache(cx)?.has_key(cx, Some("murder_carol"))? {
                        player.message(cx, Some("The fingerprints are an exact match to Carols"))?;
                        // The trigger's item is still carried at the plugin's first run (design §2, U178).
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::UNIDENTIFIED_FINGERPRINT.id())?))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::MURDERERS_FINGERPRINT.id())?))?;
                        if !player.get_cache(cx)?.has_key(cx, Some("culprit"))? {
                            player.get_cache(cx)?.store(cx, Some("culprit"), true)?;
                        }
                    } else {
                        player.message(cx, Some("They don't seem to be the same"))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::CAROLS_FINGERPRINT.id())?))?;
                        player.message(cx, Some("I guess that clears Carol of the crime"))?;
                        delay(cx, 2).await?;
                        player.message(cx, Some("You destroy the useless fingerprint"))?;
                    }
                } else if (item1.get_catalog_id(cx)? == ItemId::FRANKS_FINGERPRINT.id())
                    || (item2.get_catalog_id(cx)? == ItemId::FRANKS_FINGERPRINT.id())
                {
                    if player.get_cache(cx)?.has_key(cx, Some("murder_frank"))? {
                        player.message(cx, Some("The fingerprints are an exact match to Franks"))?;
                        // The trigger's item is still carried at the plugin's first run (design §2, U178).
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::UNIDENTIFIED_FINGERPRINT.id())?))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::MURDERERS_FINGERPRINT.id())?))?;
                        if !player.get_cache(cx)?.has_key(cx, Some("culprit"))? {
                            player.get_cache(cx)?.store(cx, Some("culprit"), true)?;
                        }
                    } else {
                        player.message(cx, Some("They don't seem to be the same"))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::FRANKS_FINGERPRINT.id())?))?;
                        player.message(cx, Some("I guess that clears Frank of the crime"))?;
                        delay(cx, 2).await?;
                        player.message(cx, Some("You destroy the useless fingerprint"))?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for MurderMystery {
    fn on_use_loc<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        game_object: GameObject,
        item: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // barrel of flour
            if game_object.get_id(cx)? == 1138 {
                if item.get_catalog_id(cx)? == ItemId::MURDER_SCENE_POT.id() {
                    mes(cx, &["You probably shouldn't use evidence from a crime"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["scene to keep flour in..."])?;
                    delay(cx, 3).await?;
                    return Ok(());
                }
                if item.get_catalog_id(cx)? == ItemId::POT.id() {
                    player.message(cx, Some("You take some flour from the barrel"))?;
                    // The trigger's item is still carried at the plugin's first run (design §2, U178).
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::POT.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?;
                    player.message(cx, Some("Theres still plenty of flour left"))?;
                    return Ok(());
                }
            }
            Ok(())
        })
    }
    fn block_use_loc(&self, cx: &Cx, player: Player, game_object: GameObject, item: Item) -> Result<bool> {
        // barrel of flour
        if game_object.get_id(cx)? == 1138 {
            return Ok((item.get_catalog_id(cx)? == ItemId::MURDER_SCENE_POT.id())
                || (item.get_catalog_id(cx)? == ItemId::POT.id()));
        }
        return Ok(false);
    }
}
