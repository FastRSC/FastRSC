// Translated from fastrsc/content/plugins/custom/minigames/ArmyOfObscurity.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::damage::Damage;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ArmyOfObscurity {
    me: Weak<ArmyOfObscurity>,
}
impl ArmyOfObscurity {
    pub const CACHE_KEY: &'static str = "army_of_obscurity";
    pub const STAGE_COMPLETED: i32 = -1;
    pub const STAGE_NOT_STARTED: i32 = 0;
    pub const STAGE_AGREED_TO_GET_BOOK: i32 = 1;
    pub const STAGE_TALKED_TO_RELDO: i32 = 2;
    pub const STAGE_ATTEMPTED_TO_TAKE_BOOK: i32 = 3;
    pub const STAGE_TOLD_ASH_WORDS_BAD: i32 = 4;
    pub const STAGE_GOT_NEW_WORD: i32 = 5;
    pub const STAGE_OBTAINED_NECRONOMICON: i32 = 6;
    pub const STAGE_OFF_TO_MUSEUM: i32 = 7;
    pub const STAGE_OBTAINED_AMULET: i32 = 8;
    pub fn new(cx: &Cx) -> Result<Rc<ArmyOfObscurity>> {
        Ok(Rc::new_cyclic(|me| ArmyOfObscurity { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ArmyOfObscurity> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn teleport_player(cx: &Cx, player: Player) -> Result<()> {
        rune_script::mes(cx, &["You reach for the book..."])?;
        rune_script::delay(cx, 5).await?;
        rune_script::mes(cx, &["As you do so you feel a low rumble"])?;
        rune_script::delay(cx, 5).await?;
        rune_script::mes(cx, &["An otherworldy voice cries out"])?;
        // this is ash's dad in the future reaching back into the past to chastize the player
        rune_script::delay(cx, 5).await?;
        rune_script::mes(cx, &["@yel@MORTAL FOOL! YOU HAVE USED THE WRONG WORDS!"])?;
        rune_script::delay(cx, 5).await?;
        player.teleport_i32_i32_bool(cx, 161, 453, true)?;
        Ok(())
    }
    pub async fn search_bookcase(cx: &Cx, player: Player, stage: i32) -> Result<()> {
        if stage == ArmyOfObscurity::STAGE_TALKED_TO_RELDO {
            rune_script::mes(cx, &["You search the bookcase..."])?;
            rune_script::delay(cx, 5).await?;
            rune_script::mes(cx, &["You see an odd-looking book"])?;
            rune_script::delay(cx, 5).await?;
            rune_script::mes(cx, &["Necronomicon ex mortis"])?;
            rune_script::delay(cx, 5).await?;
            rune_script::say(
                cx,
                &["This must be it", "Now what were the words...", "Klatoo...", "Verata...", "Nectar!"],
            )
            .await?;
            ArmyOfObscurity::teleport_player(cx, player).await?;
            ArmyOfObscurity::set_stage(cx, player, ArmyOfObscurity::STAGE_ATTEMPTED_TO_TAKE_BOOK)?;
        } else if stage == ArmyOfObscurity::STAGE_ATTEMPTED_TO_TAKE_BOOK {
            rune_script::mes(cx, &["As you reach for the book"])?;
            rune_script::delay(cx, 5).await?;
            rune_script::mes(cx, &["You stop to reconsider"])?;
            rune_script::delay(cx, 5).await?;
            rune_script::mes(cx, &["Perhaps it wouldn't be very smart to try taking the book again"])?;
            rune_script::delay(cx, 5).await?;
            rune_script::mes(cx, &["without knowing the correct words"])?;
        } else if stage == ArmyOfObscurity::STAGE_GOT_NEW_WORD {
            rune_script::mes(cx, &["You search the bookcase..."])?;
            rune_script::delay(cx, 5).await?;
            rune_script::mes(cx, &["And locate the book again"])?;
            rune_script::delay(cx, 5).await?;
            rune_script::mes(cx, &["Necronomicon ex mortis"])?;
            rune_script::delay(cx, 5).await?;
            rune_script::say(cx, &["Here it is", "Now what were the words..."]).await?;
            let mut words: Arr<Option<String>> =
                arr![Some("Kapo!".to_string()), Some("Klatoo!".to_string()), Some("Klomo!".to_string()),];
            let word1: i32 = rune_script::multi(cx, &words.to_vec()).await?;
            if word1 == (-1) {
                return Ok(());
            }
            rune_script::say(cx, &[words.get(word1)?]).await?;
            words.set(0, Some("Verata!".to_string()))?;
            words.set(1, Some("Veranda!".to_string()))?;
            words.set(2, Some("Vactata!".to_string()))?;
            let word2: i32 = rune_script::multi(cx, &words.to_vec()).await?;
            if word2 == (-1) {
                return Ok(());
            }
            rune_script::say(cx, &[words.get(word2)?]).await?;
            words = arr![
                Some("Necktie!".to_string()),
                Some("Nectar!".to_string()),
                Some("Nicto!".to_string()),
                Some("Nec-*cough*".to_string()),
            ];
            words.set(0, Some("Necktie!".to_string()))?;
            words.set(1, Some("Nectar!".to_string()))?;
            words.set(2, Some("Nicto!".to_string()))?;
            words.set(3, Some("Nec-*cough*".to_string()))?;
            let word3: i32 = rune_script::multi(cx, &words.to_vec()).await?;
            if word3 == (-1) {
                return Ok(());
            }
            rune_script::say(cx, &[words.get(word3)?]).await?;
            if ((word1 != 1) || (word2 != 0)) || (word3 != 2) {
                ArmyOfObscurity::teleport_player(cx, player).await?;
                return Ok(());
            }
            rune_script::mes(cx, &["You reach for the book..."])?;
            rune_script::delay(cx, 5).await?;
            rune_script::mes(cx, &["And remove it from the shelf"])?;
            rune_script::delay(cx, 5).await?;
            rune_script::give(cx, ItemId::NECRONOMICON.id(), 1)?;
            ArmyOfObscurity::set_stage(cx, player, ArmyOfObscurity::STAGE_OBTAINED_NECRONOMICON)?;
        } else if stage >= ArmyOfObscurity::STAGE_OBTAINED_NECRONOMICON {
            if rune_script::ifheld(cx, ItemId::NECRONOMICON.id(), 1)? {
                rune_script::mes(cx, &["There's nothing of interest now that you've taken the Necronomicon"])?;
                return Ok(());
            }
            rune_script::mes(cx, &["You search the bookcase..."])?;
            rune_script::delay(cx, 5).await?;
            rune_script::mes(cx, &["Somehow the Necronomicon returned!"])?;
            rune_script::delay(cx, 5).await?;
            rune_script::mes(cx, &["You reach out to take the book..."])?;
            rune_script::delay(cx, 5).await?;
            rune_script::mes(cx, &["But wait..."])?;
            rune_script::delay(cx, 5).await?;
            rune_script::mes(cx, &["Do you say the words again?"])?;
            rune_script::delay(cx, 5).await?;
            let option: i32 = rune_script::multi(cx, &["Yes", "No"]).await?;
            if option == 0 {
                rune_script::mes(cx, &["You've heard the words so many times at this point"])?;
                rune_script::mes(cx, &["you say them without really having to think"])?;
                rune_script::delay(cx, 5).await?;
                rune_script::say(cx, &["Klatoo!", "Verata!", "Nicto!"]).await?;
                rune_script::mes(cx, &["You remove the book from the shelf"])?;
                rune_script::give(cx, ItemId::NECRONOMICON.id(), 1)?;
                rune_script::delay(cx, 5).await?;
                rune_script::mes(cx, &["Good thing you said the words again"])?;
                rune_script::delay(cx, 5).await?;
                rune_script::mes(cx, &["Better safe than sorry"])?;
            } else if option == 1 {
                rune_script::mes(cx, &["You take the book from the shelf"])?;
                rune_script::give(cx, ItemId::NECRONOMICON.id(), 1)?;
                rune_script::delay(cx, 5).await?;
                rune_script::mes(cx, &["After waiting a few seconds"])?;
                rune_script::delay(cx, 5).await?;
                rune_script::mes(cx, &["Nothing happens"])?;
                rune_script::delay(cx, 5).await?;
                rune_script::mes(cx, &["Looks like you didn't need to say the words again after all!"])?;
                rune_script::delay(cx, 5).await?;
                rune_script::mes(cx, &["Good thing you didn't say them"])?;
                rune_script::mes(cx, &["You probably would've felt rather silly"])?;
            }
        }
        Ok(())
    }
    pub async fn reldo_dialogue(cx: &Cx, player: Player, npc: Npc, stage: i32) -> Result<()> {
        if stage == ArmyOfObscurity::STAGE_AGREED_TO_GET_BOOK {
            rune_script::say(cx, &["I was told to look for a particularly evil magic book"]).await?;
            rune_script::npcsay(
                cx,
                &[
                    "An evil magical book you say?",
                    "I don't think we have any books like that in my library",
                    "Although there was a strange fellow",
                    "who came by recently",
                    "He was messing with the books in the bookcase over there",
                    "and there has been a foul smell in that corner since",
                    "I suspect that he may have left something there",
                    "I just haven't been able to find it",
                ],
            )
            .await?;
            ArmyOfObscurity::set_stage(cx, player, ArmyOfObscurity::STAGE_TALKED_TO_RELDO)?;
        } else if stage == ArmyOfObscurity::STAGE_TALKED_TO_RELDO {
            rune_script::npcsay(
                cx,
                &[
                    "Did you find whatever was making that awful smell?",
                    "Perhaps try checking that bookcase in the corner",
                ],
            )
            .await?;
        } else if stage == ArmyOfObscurity::STAGE_GOT_NEW_WORD {
            rune_script::npcsay(
                cx,
                &["Oh you're back", "I honestly didn't even see you leave", "Did you get rid of that weird book yet?"],
            )
            .await?;
            rune_script::say(cx, &["no"]).await?;
        } else if rune_script::ifheld(cx, ItemId::NECRONOMICON.id(), 1)? {
            rune_script::npcsay(cx, &["Oh that smell...", "Thankyou for finding that, please make haste now"]).await?;
        }
        Ok(())
    }
    pub async fn recover_boomstick(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        rune_script::npcsay(
            cx,
            &[
                "Yes yes of course you did",
                "I have it",
                "Don't bother asking me how I got it",
                "Just take it back and get out of here",
            ],
        )
        .await?;
        rune_script::mes(cx, &["Father Urhney hands you the Boomstick"])?;
        rune_script::give(cx, ItemId::BOOMSTICK.id(), 1)?;
        Ok(())
    }
    pub async fn father_urhney_dialogue(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        let stage: i32 = ArmyOfObscurity::get_stage(cx, player)?;
        if (stage >= ArmyOfObscurity::STAGE_NOT_STARTED) && (stage <= ArmyOfObscurity::STAGE_ATTEMPTED_TO_TAKE_BOOK) {
            rune_script::npcsay(
                cx,
                &[
                    "Won't you simpletons leave me alone?",
                    "It's bad enough that this loudmouth braggart suddenly moved in",
                    "Now he's bringing his friends!",
                ],
            )
            .await?;
        } else if stage == ArmyOfObscurity::STAGE_TOLD_ASH_WORDS_BAD {
            rune_script::npcsay(
                cx,
                &[
                    "Of course I do!",
                    "It's a simple enchantment-breaking spell",
                    "But of course you got it wrong",
                    "I'm surprised this fool even knows his own name",
                    "Perhaps he hit his head when he \"travelled back to our time\"",
                    "Such nonsense",
                ],
            )
            .await?;
            rune_script::mes(cx, &["You decide to interrupt Father Urhney"])?;
            rune_script::delay(cx, 5).await?;
            rune_script::mes(cx, &["Otherwise this may go on for some time"])?;
            rune_script::delay(cx, 5).await?;
            rune_script::say(cx, &["What's the proper magic words then?"]).await?;
            rune_script::mes(cx, &["Father Urhney looks upset at being interrupted"])?;
            rune_script::delay(cx, 5).await?;
            rune_script::npcsay(
                cx,
                &[
                    "Well alright then you impatient baboon",
                    "The first two words you were given were surprisingly correct",
                    "Klatoo and Verata are indeed words that should be said",
                    "But this dunderheaded villain told you \"nectar\" for the third word",
                    "The actual third word is in fact",
                    "Nicto!",
                    "Saying those three words precisely should allow you to retrieve the book",
                ],
            )
            .await?;
            ArmyOfObscurity::set_stage(cx, player, ArmyOfObscurity::STAGE_GOT_NEW_WORD)?;
        } else if stage == ArmyOfObscurity::STAGE_GOT_NEW_WORD {
            rune_script::npcsay(
                cx,
                &["What about it?", "I've already given you the words!", "Or have you forgotten them now, too?"],
            )
            .await?;
            rune_script::mes(cx, &["Father Urhney lets out a huge sigh"])?;
            rune_script::delay(cx, 5).await?;
            rune_script::npcsay(
                cx,
                &["One more time", "The words are", "Klatoo!", "Verata!", "Nicto!", "Now leave my home!"],
            )
            .await?;
        } else if stage == ArmyOfObscurity::STAGE_COMPLETED {
            rune_script::npcsay(
                cx,
                &[
                    "Finally that troublesome fellow is gone",
                    "I'm not sure where he went, but at least he's not here anymore",
                    "Off with you too now, shoo",
                ],
            )
            .await?;
        }
        Ok(())
    }
    pub async fn ash_dialogue(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        let mut option: i32 = 0;
        let stage: i32 = ArmyOfObscurity::get_stage(cx, player)?;
        match stage {
            ArmyOfObscurity::STAGE_NOT_STARTED => {
                rune_script::npcsay(cx, &["Get inside!", "How did you make it past all the zombites?"]).await?;
                option =
                    rune_script::multi(cx, &["What are \"zombites\"?", "There's nothing out there", "I'm outta here"])
                        .await?;
                if (option == (-1)) || (option == 2) {
                    return Ok(());
                }
                rune_script::npcsay(
                    cx,
                    &[
                        "What are you talking about?",
                        "Obviously there's evil hellspawn all over the place",
                        "If we don't stop them they're gonna kill everyone!",
                        "And then I'll never be able to get back home",
                    ],
                )
                .await?;
                option = 0;
                while option != 2 {
                    option = rune_script::multi(
                        cx,
                        &[
                            "Who are you?",
                            "Where are you from?",
                            "Alright how can we stop the zombites?",
                            "You sound insane I'm leaving",
                        ],
                    )
                    .await?;
                    if (option == (-1)) || (option == 3) {
                        return Ok(());
                    } else if option == 0 {
                        rune_script::npcsay(
                            cx,
                            &["Name's Ash - housewares", "I'm the guy that's gonna save all our asses"],
                        )
                        .await?;
                    } else if option == 1 {
                        rune_script::npcsay(
                            cx,
                            &[
                                "I'm from a little place known as \"the future\"",
                                "And I'd kinda like to get back there as soon as possible",
                            ],
                        )
                        .await?;
                    }
                }
                rune_script::npcsay(
                    cx,
                    &[
                        "Well, we're going to need to get our hands on a special book",
                        "It's called the Necronomicon Ex-Mortis",
                        "The Book of the Dead",
                        "Thankfully I've got a lead on where we can find it",
                        "Apparently there's a library in some lousy castle",
                        "In some lousy town called \"Far-rock\" or something",
                        "You should head there and take a look",
                        "There's this guy named Reldo or something that can probably help you",
                    ],
                )
                .await?;
                option = rune_script::multi(cx, &["Alright I'll see what I can do", "No way you're crazy"]).await?;
                if (option == (-1)) || (option == 1) {
                    return Ok(());
                }
                rune_script::npcsay(
                    cx,
                    &[
                        "Before you go you need to know one more thing",
                        "In order to take the book",
                        "You need to say some magic words",
                        "Or at least that's what I was told",
                        "The words are",
                        "Klatoo!",
                        "Verata!",
                        "uhh...",
                        "Nectar!",
                        "Have fun",
                    ],
                )
                .await?;
                ArmyOfObscurity::set_stage(cx, player, ArmyOfObscurity::STAGE_AGREED_TO_GET_BOOK)?;
            }
            ArmyOfObscurity::STAGE_AGREED_TO_GET_BOOK | ArmyOfObscurity::STAGE_TALKED_TO_RELDO => {
                rune_script::npcsay(
                    cx,
                    &[
                        "What are you sitting around talking to me for?",
                        "Go get that book so I can get out of here!",
                        "And so that you can be rid of those zombites",
                        "Remember when you go to grab the book",
                        "you need to say the magic words",
                        "Klatoo!",
                        "Varata!",
                        "uhh...",
                        "Nectar!",
                        "Now get out of here",
                        "Go bother that Reldo guy I told you about",
                    ],
                )
                .await?;
            }
            ArmyOfObscurity::STAGE_ATTEMPTED_TO_TAKE_BOOK => {
                rune_script::npcsay(cx, &["I didn't expect to see you again", "Well did you get the book?"]).await?;
                if rune_script::multi(cx, &["The words you gave me were wrong", "No not yet"]).await? != 0 {
                    return Ok(());
                }
                rune_script::npcsay(
                    cx,
                    &[
                        "What?",
                        "That's ridiculous",
                        "Look maybe I don't remember every single syllable",
                        "but those are basically the words",
                        "Maybe you could try-",
                    ],
                )
                .await?;
                ArmyOfObscurity::set_stage(cx, player, ArmyOfObscurity::STAGE_TOLD_ASH_WORDS_BAD)?;
                // If Father Urhney is busy
                if !rune_script::ifnearnpc(cx, NpcId::URHNEY.id())? {
                    rune_script::mes(cx, &["Urhney suddenly looks very annoyed"])?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::mes(cx, &["Perhaps he has something to say"])?;
                    return Ok(());
                }
                // If we make it here, Urhney is now the interacting NPC
                rune_script::npcsay(
                    cx,
                    &[
                        "You're a couple of unschooled, uneducated charlatans",
                        "Neither of you know anything about getting rid of evil",
                        "I guess I will have to lend my expertise",
                    ],
                )
                .await?;
                // Try to switch back to Ash
                if rune_script::ifnearnpc(cx, NpcId::ASH.id())? {
                    rune_script::npcsay(
                        cx,
                        &["Well hello Mr. Fancy Pants", "Why don't you go talk to this guy then", "If he's so smart"],
                    )
                    .await?;
                }
            }
            ArmyOfObscurity::STAGE_TOLD_ASH_WORDS_BAD => {
                rune_script::npcsay(
                    cx,
                    &["Why don't you talk to Mr. Fancy Pants over there", "Obviously he has something to say"],
                )
                .await?;
            }
            ArmyOfObscurity::STAGE_GOT_NEW_WORD => {
                rune_script::npcsay(
                    cx,
                    &[
                        "Well you got the right word from Padre over there",
                        "didn't you?",
                        "See if you can get the book now",
                    ],
                )
                .await?;
            }
            ArmyOfObscurity::STAGE_OBTAINED_NECRONOMICON => {
                rune_script::say(cx, &["I got the book"]).await?;
                rune_script::npcsay(
                    cx,
                    &[
                        "You made it back again?",
                        "You seem to be pretty good at surviving out there",
                        "So it's time for another suicide mission",
                        "Now that you have the book",
                        "We need one more item to get rid of these zombites",
                        "Once and for all",
                        "And most importantly",
                        "To get me back home",
                    ],
                )
                .await?;
                if rune_script::multi(cx, &["What do we need?", "I'm done doing stuff right now"]).await? != 0 {
                    return Ok(());
                }
                rune_script::npcsay(cx, &["We need a special, ancient amulet", "Luckily I know where to get it"])
                    .await?;
                option = rune_script::multi(
                    cx,
                    &["How do you always know where to find the things we need?", "Alright, where should I look?"],
                )
                .await?;
                if option == (-1) {
                    return Ok(());
                } else if option == 0 {
                    rune_script::npcsay(cx, &["Because I'm just that good", "But anyway"]).await?;
                }
                rune_script::npcsay(
                    cx,
                    &[
                        "Where do you go to find old stuff?",
                        "That's right",
                        "A museum",
                        "There's a museum in that town where you found the book",
                        "Go talk to the curator there",
                        "That guy probably knows something",
                    ],
                )
                .await?;
                ArmyOfObscurity::set_stage(cx, player, ArmyOfObscurity::STAGE_OFF_TO_MUSEUM)?;
            }
            ArmyOfObscurity::STAGE_OFF_TO_MUSEUM => {
                rune_script::npcsay(
                    cx,
                    &["Aren't you supposed to be headed off to the museum?", "We need that amulet"],
                )
                .await?;
            }
            ArmyOfObscurity::STAGE_OBTAINED_AMULET => {
                if !rune_script::ifheld(cx, ItemId::ZOMBITE_AMULET.id(), 1)? {
                    rune_script::npcsay(cx, &["Did you get the amulet?"]).await?;
                    rune_script::say(cx, &["Well I did"]).await?;
                    if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::ZOMBITE_AMULET.id())? {
                        rune_script::say(cx, &["But it looked so sinister i just had to try it on"]).await?;
                        rune_script::npcsay(cx, &["Are you kidding me?"]).await?;
                        let just_kidding: i32 = rune_script::multi(
                            cx,
                            &["Right I'll get it off then", "Honestly i don't want to part with it"],
                        )
                        .await?;
                        if just_kidding != 1 {
                            return Ok(());
                        } else {
                            rune_script::npcsay(cx, &["Snap out of it!!", "Remember what we've been fighting for"])
                                .await?;
                            rune_script::say(cx, &["... We?"]).await?;
                            return Ok(());
                        }
                    } else {
                        rune_script::say(cx, &["But I seem to have misplaced it"]).await?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "Are you kidding me?",
                                "Well you'd best go find it",
                                "Or I'll never get home!",
                                "Oh",
                                "And we won't be able to stop the zombites",
                            ],
                        )
                        .await?;
                        rune_script::say(cx, &["Where should I look?"]).await?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "Why would I know?",
                                "Retrace your steps",
                                "Start by talking to the museum curator or something",
                            ],
                        )
                        .await?;
                    }
                    return Ok(());
                }
                rune_script::say(cx, &["I've got the amulet"]).await?;
                if !rune_script::ifheld(cx, ItemId::NECRONOMICON.id(), 1)? {
                    rune_script::npcsay(cx, &["Great", "Now just hand it to me", "Along with the book-"]).await?;
                    rune_script::mes(cx, &["Ash pauses"])?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::npcsay(cx, &["You do have the book right?"]).await?;
                    rune_script::say(cx, &["I did", "But I must have lost it at some point"]).await?;
                    rune_script::npcsay(
                        cx,
                        &["Well you'd better go find it again!", "Maybe try looking where you first got it?"],
                    )
                    .await?;
                    return Ok(());
                }
                rune_script::npcsay(
                    cx,
                    &[
                        "Great",
                        "Now we just need to say some more hocus pocus so I can go home",
                        "What were those words now...",
                        "Candy Salmon Robe... Nosferatu... Raising Arizona...",
                    ],
                )
                .await?;
                // We need Father Urhney for this next part, so if we can't grab him
                // we have to stop
                if !rune_script::ifnearnpc(cx, NpcId::URHNEY.id())? {
                    rune_script::mes(cx, &["Despite being occupied..."])?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::mes(cx, &["Father Urhney looks like he really wants to interject"])?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::mes(
                        cx,
                        &["Perhaps you should try to talk to Ash again when Father Urhney isn't busy"],
                    )?;
                    return Ok(());
                }
                // If we make it here, Father Urhney is now the interacting NPC
                rune_script::npcsay(
                    cx,
                    &[
                        "Are you at it again, you halfwitted macaque",
                        "If any spellcastings and incantations are to be done around here",
                        "Then let me handle it before you two send us all into the netherworld",
                        "It seems that you're trying to use ancient kharidian magic",
                        "I happen to have a book on the matter by one A. Al-Hazred",
                    ],
                )
                .await?;
                rune_script::mes(cx, &["Father Urhney finds a book and briefly flips through the pages"])?;
                rune_script::delay(cx, 5).await?;
                rune_script::npcsay(
                    cx,
                    &["Yes, here we are", "Place the book on the table and the amulet on top if you please"],
                )
                .await?;
                rune_script::mes(cx, &["You do as father Urhney instructs"])?;
                // The book or the amulet may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                if (!rune_script::ifheld(cx, ItemId::NECRONOMICON.id(), 1)?)
                    || (!ifheld(cx, player, ItemId::ZOMBITE_AMULET.id(), 1)?)
                {
                    return Ok(());
                }
                rune_script::remove(cx, ItemId::NECRONOMICON.id(), 1)?;
                rune_script::remove(cx, ItemId::ZOMBITE_AMULET.id(), 1)?;
                rune_script::delay(cx, 5).await?;
                rune_script::npcsay(
                    cx,
                    &[
                        "Now this should be the end of all this nonsense",
                        "Kanda! Samonda Roba Areda Gyes Indy En-zeen Nos-Feratos",
                    ],
                )
                .await?;
                rune_script::mes(cx, &["The ground begins to rumble"])?;
                rune_script::delay(cx, 5).await?;
                rune_script::npcsay(cx, &["Nos-Feratos Amen-non. Ak-adeem! Razin Arozonia!"]).await?;
                rune_script::mes(cx, &["The cabin begins to shake and you hear screams from the outside"])?;
                rune_script::delay(cx, 5).await?;
                rune_script::npcsay(cx, &["Kanda!"]).await?;
                rune_script::mes(cx, &["Everything immediately goes still"])?;
                rune_script::delay(cx, 5).await?;
                if rune_script::ifnearnpc(cx, NpcId::ASH.id())? {
                    // The interacting NPC is now Ash
                    rune_script::npcsay(cx, &["Hail to the king, baby"]).await?;
                    rune_script::mes(cx, &["Ash is teleported away"])?;
                    rune_script::delay(cx, 5).await?;
                } else {
                    // The interacting NPC is not Ash
                    rune_script::mes(cx, &["Ash begins to be teleported away"])?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::mes(cx, &["As this happens you hear him say something"])?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::mes(cx, &["@yel@Ash: Hail to the king, baby"])?;
                }
                // "Teleport" Ash
                ArmyOfObscurity::set_stage(cx, player, ArmyOfObscurity::STAGE_COMPLETED)?;
                // The "npc" will be Ash, regardless of who is the interacting NPC
                action_sender::send_tele_bubble(cx, Some(player), npc.get_x(cx)?, npc.get_y(cx)?, false)?;
                // Spawn Boomstick
                rune_script::setcoord(cx, Some(Point::new(cx, npc.get_x(cx)?, npc.get_y(cx)?)?))?;
                rune_script::addobject(cx, ItemId::BOOMSTICK.id(), 1, 200)?;
                // Spawn Bones
                let bone_spawns: Arr<Arr<i32>> = arr![
                    arr![120, 708,],
                    arr![118, 707,],
                    arr![116, 706,],
                    arr![114, 709,],
                    arr![111, 710,],
                    arr![112, 712,],
                    arr![112, 714,],
                    arr![116, 713,],
                    arr![118, 714,],
                    arr![120, 712,],
                    arr![121, 711,],
                ];
                for i in 0..bone_spawns.len() {
                    rune_script::setcoord(
                        cx,
                        Some(Point::new(cx, bone_spawns.get(i)?.get(0)?, bone_spawns.get(i)?.get(1)?)?),
                    )?;
                    rune_script::addobject(cx, ItemId::BONES.id(), 1, 200)?;
                }
                rune_script::mes(cx, &["An odd item falls to the ground where Ash once stood"])?;
                rune_script::delay(cx, 5).await?;
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("@gre@Congratulations! You have completed Army of Obscurity!"),
                )?;
            }
            ArmyOfObscurity::STAGE_COMPLETED => {
                // Admin only dialogue, Ash is invisible now otherwise.
                rune_script::npcsay(
                    cx,
                    &[
                        "Great Scott, why didn't that work?!",
                        "Urhney I thought you knew what you were doing!!",
                        "I'm supposed to be back to the future right now!",
                    ],
                )
                .await?;
                // === Trivia ===
                // * This is possibly a reference to the movie ''Back to The Future'' (1985)
                //   in which Doc's signature catchphrase was "Great Scott"
                let mut screaming: bool = false;
                if !rune_script::ifnearnpc(cx, NpcId::URHNEY.id())? {
                    rune_script::mes(cx, &["Despite being occupied..."])?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::mes(cx, &["Father Urhney looks like he really wants to interject"])?;
                    rune_script::delay(cx, 5).await?;
                    screaming = true;
                    rune_script::npcsay(cx, &["AAaaauaaugh"]).await?;
                } else {
                    // Urhney now
                    rune_script::delay(cx, 2).await?;
                    rune_script::npcsay(cx, &["I wish my mother had just spelled my name Ernie."]).await?;
                    rune_script::delay(cx, 2).await?;
                }
                if rune_script::ifnearnpc(cx, NpcId::ASH.id())? && (!screaming) {
                    // The interacting NPC is now Ash
                    rune_script::npcsay(cx, &["AAaaauaaugh"]).await?;
                }
                rune_script::mes(cx, &["Ash seems very distressed and confused."])?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn burn_necronomicon(cx: &Cx, player: Player) -> Result<()> {
        rune_script::mes(cx, &["You throw the book into the fire."])?;
        rune_script::delay(cx, 5).await?;
        rune_script::mes(cx, &["The book is unaffected by the flames"])?;
        rune_script::delay(cx, 5).await?;
        rune_script::mes(cx, &["Strange."])?;
        rune_script::delay(cx, 5).await?;
        rune_script::mes(cx, &["You feel like that should've worked"])?;
        Ok(())
    }
    pub fn get_stage(cx: &Cx, player: Player) -> Result<i32> {
        return Ok(if player.get_cache(cx)?.has_key(cx, Some(ArmyOfObscurity::CACHE_KEY))? {
            player.get_cache(cx)?.get_int(cx, ArmyOfObscurity::CACHE_KEY)?
        } else {
            0
        });
    }
    pub fn set_stage(cx: &Cx, player: Player, stage: i32) -> Result<()> {
        player.get_cache(cx)?.set(cx, ArmyOfObscurity::CACHE_KEY, stage)?;
        Ok(())
    }
}
impl OpInvTrigger for ArmyOfObscurity {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            rune_script::mes(cx, &["You try to read the Necronomicon..."])?;
            rune_script::delay(cx, 5).await?;
            if player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? > 3 {
                player.get_update_flags(cx)?.set_damage(cx, Damage::new(cx, Some(player.into()), 1)?)?;
                player.get_skills(cx)?.subtract_level(cx, skill::hits(cx)?.id(cx)?, 1)?;
                rune_script::mes(cx, &["The contents are so vile that it physically harms you"])?;
            } else {
                rune_script::mes(cx, &["but you cannot find the strength..."])?;
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::NECRONOMICON.id());
    }
}
impl TalkNpcTrigger for ArmyOfObscurity {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::ASH.id() {
                ArmyOfObscurity::ash_dialogue(cx, player, npc).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::ASH.id());
    }
}
impl UseInvTrigger for ArmyOfObscurity {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok(compare_items_ids(cx, item1, item2, ItemId::NECRONOMICON.id(), ItemId::ZOMBITE_AMULET.id())?);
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
            rune_script::mes(cx, &["It does kind of look like those would go together, eh?"])?;
            rune_script::delay(cx, 3).await?;
            rune_script::mes(cx, &["Uhrney would know how."])?;
            Ok(())
        })
    }
}
