// Translated from fastrsc/content/plugins/custom/minigames/ALumbridgeCarol.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `ALumbridgeCarol` that are no constants, one set per world.
pub struct ALumbridgeCarolStatics {
    pub dye_to_sweater: Field<Map<i32, i32>>,
}
impl Statics for ALumbridgeCarolStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_dye_to_sweater: Map<i32, i32> = {
            let made = Map::hash();
            // Colored capes
            made.put(ItemId::REDDYE.id(), ItemId::RED_CHRISTMAS_SWEATER.id());
            made.put(ItemId::YELLOWDYE.id(), ItemId::YELLOW_CHRISTMAS_SWEATER.id());
            made.put(ItemId::BLUEDYE.id(), ItemId::BLUE_CHRISTMAS_SWEATER.id());
            made.put(ItemId::ORANGEDYE.id(), ItemId::ORANGE_CHRISTMAS_SWEATER.id());
            made.put(ItemId::PURPLEDYE.id(), ItemId::PURPLE_CHRISTMAS_SWEATER.id());
            made.put(ItemId::GREENDYE.id(), ItemId::GREEN_CHRISTMAS_SWEATER.id());
            made
        };
        Ok(ALumbridgeCarolStatics { dye_to_sweater: Field::new(st_dye_to_sweater) })
    }
}
pub struct ALumbridgeCarol {
    me: Weak<ALumbridgeCarol>,
}
impl ALumbridgeCarol {
    pub const NOT_STARTED: i32 = 0;
    pub const GHOST_STORY: i32 = 1;
    pub const READ_BOOK: i32 = 2;
    pub const RECEIVED_PARCHMENT: i32 = 3;
    pub const LETTER_DELIVERY: i32 = 4;
    pub const DELIVERED_LETTER: i32 = 5;
    pub const FIND_TRAMP: i32 = 6;
    pub const FOUND_TRAMP: i32 = 7;
    pub const GET_CLOTHES: i32 = 8;
    pub const HELPED_TRAMP: i32 = 9;
    pub const FIND_SHILOP: i32 = 10;
    pub const GET_DAGGER: i32 = 11;
    pub const GET_LONGSWORD: i32 = 12;
    pub const GET_SWORD: i32 = 13;
    pub const HELPED_SHILOP: i32 = 14;
    pub const PARTY_TIME: i32 = 15;
    pub const TAKING_CREDIT: i32 = 16;
    pub const COMPLETED: i32 = -1;
    pub const CAPE_COLORS: &'static [&'static str] = &["yellow", "orange", "green", "purple"];
    pub const CAPE_IDS: &'static [i32] =
        &[ItemId::YELLOW_CAPE.id(), ItemId::ORANGE_CAPE.id(), ItemId::GREEN_CAPE.id(), ItemId::PURPLE_CAPE.id()];
    pub const SWEATER_IDS: &'static [i32] = &[
        ItemId::RED_CHRISTMAS_SWEATER.id(),
        ItemId::YELLOW_CHRISTMAS_SWEATER.id(),
        ItemId::BLUE_CHRISTMAS_SWEATER.id(),
        ItemId::ORANGE_CHRISTMAS_SWEATER.id(),
        ItemId::PURPLE_CHRISTMAS_SWEATER.id(),
        ItemId::GREEN_CHRISTMAS_SWEATER.id(),
        ItemId::FEMALE_RED_CHRISTMAS_SWEATER.id(),
        ItemId::FEMALE_YELLOW_CHRISTMAS_SWEATER.id(),
        ItemId::FEMALE_BLUE_CHRISTMAS_SWEATER.id(),
        ItemId::FEMALE_ORANGE_CHRISTMAS_SWEATER.id(),
        ItemId::FEMALE_PURPLE_CHRISTMAS_SWEATER.id(),
        ItemId::FEMALE_GREEN_CHRISTMAS_SWEATER.id(),
    ];
    pub const DYE_IDS: &'static [i32] = &[
        ItemId::REDDYE.id(),
        ItemId::YELLOWDYE.id(),
        ItemId::BLUEDYE.id(),
        ItemId::ORANGEDYE.id(),
        ItemId::PURPLEDYE.id(),
        ItemId::GREENDYE.id(),
    ];
    pub const PARTY_ROOM_MIN_X: i32 = 316;
    pub const PARTY_ROOM_MIN_Y: i32 = 1487;
    pub const PARTY_ROOM_MAX_X: i32 = 323;
    pub const PARTY_ROOM_MAX_Y: i32 = 1494;
    pub fn new(cx: &Cx) -> Result<Rc<ALumbridgeCarol>> {
        Ok(Rc::new_cyclic(|me| ALumbridgeCarol { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ALumbridgeCarol> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn duke_dialogue(cx: &Cx, player: Player, npc: Npc, dialogue: String) -> Result<()> {
        let mut option: i32 = 0;
        rune_script::say(cx, &[Some(dialogue.clone())]).await?;
        match ALumbridgeCarol::get_stage(cx, player)? {
            ALumbridgeCarol::NOT_STARTED => {
                rune_script::npcsay(cx, &["I haven't", "I've been up all night"]).await?;
                if rune_script::multi(cx, &["What happened?", "That's too bad"]).await? != 0 {
                    return Ok(());
                }
                rune_script::npcsay(
                    cx,
                    &[
                        "The strangest thing happened",
                        "Three spirits came to visit me during the night",
                        "I'm not even sure if it was real or a bad dream",
                        "Can you help me figure this out?",
                    ],
                )
                .await?;
                if rune_script::multi(cx, &["Sure, what did they want?", "Spirits? That's too scary for me"]).await?
                    != 0
                {
                    return Ok(());
                }
                rune_script::npcsay(
                    cx,
                    &[
                        "I don't know what they want exactly",
                        "But they did show me things",
                        "Each ghost had a different vision for me",
                        "I wrote down my experiences in this journal",
                        "Take a look and talk to me again when you've read it",
                    ],
                )
                .await?;
                rune_script::give(cx, ItemId::DUKES_JOURNAL.id(), 1)?;
                rune_script::mes(cx, &["The Duke hands you a journal"])?;
                ALumbridgeCarol::update_stage(cx, player, ALumbridgeCarol::GHOST_STORY)?;
            }
            ALumbridgeCarol::GHOST_STORY => {
                rune_script::npcsay(cx, &["I thought I gave you my journal to read so we could figure that out?"])
                    .await?;
                if !rune_script::ifheld(cx, ItemId::DUKES_JOURNAL.id(), 1)? {
                    rune_script::npcsay(
                        cx,
                        &[
                            "But it looks like you've lost it",
                            "Luckily I keep multiple copies of my journal for situations such as this",
                        ],
                    )
                    .await?;
                    rune_script::give(cx, ItemId::DUKES_JOURNAL.id(), 1)?;
                    rune_script::mes(cx, &["The Duke hands you a journal"])?;
                }
                rune_script::npcsay(cx, &["Take a look and talk to me again when you've read it"]).await?;
            }
            ALumbridgeCarol::READ_BOOK => {
                rune_script::npcsay(cx, &["So what do you think?"]).await?;
                if rune_script::multi(
                    cx,
                    &["I think the spirits want you to make amends", "I don't know I'll think about it some more"],
                )
                .await?
                    != 0
                {
                    return Ok(());
                }
                rune_script::npcsay(
                    cx,
                    &[
                        "Now that you mention that I think you're right",
                        "I guess I had forgotten to write this down after my long night",
                        "But the third spirit did show me another vision",
                        "He showed me a headstone",
                        "Cracked and overgrown",
                        "I looked at the name on the stone...",
                        "...And it was my own",
                        "The spirit told me I will live out my days alone",
                        "And die alone",
                        "I do not want my life to turn out like that",
                        "I guess I have not been so kind to some of the people in my life",
                        "It would be best to make amends",
                        "Would you help me?",
                    ],
                )
                .await?;
                if rune_script::multi(cx, &["Sure", "I don't have the time"]).await? != 0 {
                    return Ok(());
                }
                rune_script::npcsay(
                    cx,
                    &[
                        "Excellent thank you",
                        "We can work through this one vision at a time",
                        "Firstly, I need to make amends for the past",
                        "I treated my love so poorly",
                    ],
                )
                .await?;
                if rune_script::multi(cx, &["What did you have in mind?", "Yeah sounds like you were a jerk"]).await?
                    == (-1)
                {
                    return Ok(());
                }
                rune_script::npcsay(cx, &["I know", "We can write a letter"]).await?;
                option = rune_script::multi(cx, &["We?", "That's a good idea"]).await?;
                if option == (-1) {
                    return Ok(());
                } else if option == 0 {
                    rune_script::npcsay(cx, &["You're right", "You should do it"]).await?;
                }
                rune_script::npcsay(cx, &["Here is some parchment"]).await?;
                rune_script::mes(cx, &["The Duke hands you some parchment"])?;
                rune_script::give(cx, ItemId::DUKE_PARCHMENT.id(), 1)?;
                rune_script::delay(cx, 5).await?;
                rune_script::mes(cx, &["He then continues talking before you have a chance to interrupt"])?;
                rune_script::delay(cx, 5).await?;
                rune_script::npcsay(
                    cx,
                    &["When you're done, talk to me again", "I can tell you where she lives so you can deliver it"],
                )
                .await?;
                ALumbridgeCarol::update_stage(cx, player, ALumbridgeCarol::RECEIVED_PARCHMENT)?;
            }
            ALumbridgeCarol::RECEIVED_PARCHMENT => {
                if rune_script::ifheld(cx, ItemId::APOLOGY_LETTER.id(), 1)? {
                    rune_script::npcsay(cx, &["Excellent", "Can you go deliver it for me?"]).await?;
                    if rune_script::multi(cx, &["Don't you want to read it over?", "I can't right now"]).await? != 0 {
                        return Ok(());
                    }
                    rune_script::npcsay(
                        cx,
                        &[
                            "Do I need to?",
                            "I'm sure you've done just fine",
                            "The woman you're looking for still lives here in Lumbridge",
                            "She actually lives just outside the castle courtyard",
                            "Her house is right next to Bob's Axes",
                        ],
                    )
                    .await?;
                    ALumbridgeCarol::update_stage(cx, player, ALumbridgeCarol::LETTER_DELIVERY)?;
                } else if !rune_script::ifheld(cx, ItemId::DUKE_PARCHMENT.id(), 1)? {
                    rune_script::npcsay(cx, &["Here, take another"]).await?;
                    rune_script::mes(cx, &["The Duke hands you some parchment"])?;
                    rune_script::give(cx, ItemId::DUKE_PARCHMENT.id(), 1)?;
                }
            }
            ALumbridgeCarol::LETTER_DELIVERY => {
                let options: List<String> = List::new();
                options.add("Where can I find the recepient again?".to_string());
                options.add("Wait a minute...".to_string());
                if !rune_script::ifheld(cx, ItemId::APOLOGY_LETTER.id(), 1)? {
                    options.add("I dropped the letter".to_string());
                }
                options.add("Nevermind".to_string());
                option = rune_script::multi(cx, &options.to_array().to_vec()).await?;
                if (option == (-1)) || (option == (options.size() - 1)) {
                    return Ok(());
                } else if option == 0 {
                    rune_script::npcsay(
                        cx,
                        &[
                            "The woman you're looking for still lives here in Lumbridge",
                            "She actually lives just outside the castle courtyard",
                            "Her house is right next to Bob's Axes",
                        ],
                    )
                    .await?;
                } else if option == 1 {
                    rune_script::say(
                        cx,
                        &["The house you're describing...", "...Is my mum's house!", "Did you date my mom?"],
                    )
                    .await?;
                    rune_script::mes(cx, &["The Duke's face turns red, but he doesn't say anything"])?;
                } else if option == 2 {
                    rune_script::npcsay(
                        cx,
                        &["Luckily Hans found it on the ground and brought it back to me", "Here you go"],
                    )
                    .await?;
                    rune_script::mes(cx, &["The Duke hands you the apology letter"])?;
                    rune_script::give(cx, ItemId::APOLOGY_LETTER.id(), 1)?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::npcsay(cx, &["Please take it straight to her", "And don't lose it this time!"])
                        .await?;
                }
            }
            ALumbridgeCarol::DELIVERED_LETTER => {
                rune_script::npcsay(cx, &["Excellent", "What did she say?"]).await?;
                rune_script::say(
                    cx,
                    &[
                        "She said that she appreciated the gesture",
                        "But she doesn't think she could get back together with you",
                    ],
                )
                .await?;
                rune_script::npcsay(
                    cx,
                    &[
                        "That's fine",
                        "I am trying to make amends",
                        "Not court your mother",
                        "I'm glad she liked my letter though",
                    ],
                )
                .await?;
                option = rune_script::multi(cx, &["Well I was the one that wrote the letter", "What's next?"]).await?;
                if option == (-1) {
                    return Ok(());
                } else if option == 0 {
                    rune_script::npcsay(cx, &["Oh yes of course", "Anyway"]).await?;
                }
                rune_script::npcsay(
                    cx,
                    &[
                        "Next we should help the old cook",
                        "I guess I did sack him rather hastily",
                        "You should go find him in Varrock and offer him his old job back",
                        "I wouldn't mind having two cooks around here",
                        "Unfortunately, you'll probably find him in some alleyway begging for money",
                        "I heard he's living as a tramp now",
                    ],
                )
                .await?;
                ALumbridgeCarol::update_stage(cx, player, ALumbridgeCarol::FIND_TRAMP)?;
            }
            ALumbridgeCarol::FIND_TRAMP => {
                rune_script::npcsay(
                    cx,
                    &[
                        "You need to go to Varrock and find my old cook",
                        "Offer him his old job back",
                        "Unfortunately, you'll probably find him in some alleyway begging for money",
                        "I heard he's living as a tramp now",
                    ],
                )
                .await?;
            }
            ALumbridgeCarol::FOUND_TRAMP => {
                rune_script::npcsay(cx, &["Oh good", "So will he be coming back here to cook?"]).await?;
                rune_script::say(cx, &["No", "He said that he is fine where he is at"]).await?;
                rune_script::npcsay(cx, &["Well did you help him with something else then?"]).await?;
                rune_script::say(cx, &["What?", "No", "Is that my job?"]).await?;
                rune_script::npcsay(cx, &["Go back and see if you can help him with something"]).await?;
            }
            ALumbridgeCarol::HELPED_TRAMP => {
                rune_script::npcsay(cx, &["Oh good", "So will he be coming back here to cook?"]).await?;
                rune_script::say(
                    cx,
                    &[
                        "No",
                        "He said that he is fine where he is at",
                        "I did help him get ready for a job interview he has coming up",
                    ],
                )
                .await?;
                rune_script::npcsay(
                    cx,
                    &["Okay good", "So we were able to help him", "That should make the second spirit happy"],
                )
                .await?;
                rune_script::mes(cx, &["Before you can interrupt, the Duke continues"])?;
                rune_script::delay(cx, 5).await?;
                rune_script::npcsay(
                    cx,
                    &[
                        "Now there's only one more person to help out",
                        "Can you head back to Varrock and find Shilop?",
                        "Perhaps there is something you--",
                        "I mean, we--can help him with",
                    ],
                )
                .await?;
                ALumbridgeCarol::update_stage(cx, player, ALumbridgeCarol::FIND_SHILOP)?;
            }
            ALumbridgeCarol::FIND_SHILOP => {
                rune_script::npcsay(cx, &["You need to head to Varrock and see if we can help Shilop with anything"])
                    .await?;
            }
            ALumbridgeCarol::HELPED_SHILOP => {
                rune_script::npcsay(
                    cx,
                    &["Excellent!", "Then it sounds like I'm done", "I'm sure those spirits will be happy now"],
                )
                .await?;
                loop {
                    option = rune_script::multi(
                        cx,
                        &["Don't you want to know what happened?", "You didn't do anything", "So what now?"],
                    )
                    .await?;
                    if option == (-1) {
                        return Ok(());
                    } else if option == 0 {
                        rune_script::npcsay(cx, &["No", "I'm sure you helped him out just fine"]).await?;
                    } else if option == 1 {
                        rune_script::npcsay(
                            cx,
                            &[
                                "All the people that the spirits mentioned have been helped",
                                "I don't really think it matters who actually did the helping",
                                "Besides, I was the one that was telling you to do it",
                            ],
                        )
                        .await?;
                    }
                    if !(option != 2) {
                        break;
                    }
                }
                rune_script::npcsay(
                    cx,
                    &[
                        "This whole ordeal has really gotten me in the Christmas spirit",
                        "Ha ha, \"spirit,\" get it?",
                        "Anyway, I think I want to throw a big Christmas party",
                        "I think I'll invite everyone we helped today",
                        "From what the spirits showed me",
                        "It looks like the lot of them could use the Christmas cheer",
                        "And with the look that you're giving me",
                        "It looks like you could, too",
                        "So you're invited as well",
                        "The party will be at the Rising Sun Inn in Falador on the 1st floor",
                        "I hope to see you there!",
                    ],
                )
                .await?;
                ALumbridgeCarol::update_stage(cx, player, ALumbridgeCarol::PARTY_TIME)?;
            }
            ALumbridgeCarol::PARTY_TIME => {
                rune_script::npcsay(
                    cx,
                    &[
                        "Head to Falador",
                        "The Rising Sun Inn is located right in the center of the city",
                        "Everyone will be on the 1st floor",
                    ],
                )
                .await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn mum_dialogue(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        rune_script::mes(cx, &["Mum's face turns red"])?;
        rune_script::delay(cx, 5).await?;
        rune_script::npcsay(
            cx,
            &[
                "Yes",
                "Many years ago while you were off adventuring",
                "I was lonely and he kept me company",
                "But I left when I realized that he cared more for his title and riches than me",
                "I haven't spoken to him since",
            ],
        )
        .await?;
        if !rune_script::ifheld(cx, ItemId::APOLOGY_LETTER.id(), 1)? {
            return Ok(());
        }
        if rune_script::multi(cx, &["I have a letter for you", "I need to go think about this"]).await? != 0 {
            return Ok(());
        }
        rune_script::mes(cx, &["You hand the letter to your mother"])?;
        // The letter may be gone by the end of the menu, a deliberate deviation (design §2, U182).
        if !rune_script::ifheld(cx, ItemId::APOLOGY_LETTER.id(), 1)? {
            return Ok(());
        }
        rune_script::remove(cx, ItemId::APOLOGY_LETTER.id(), 1)?;
        rune_script::delay(cx, 5).await?;
        rune_script::mes(cx, &["She reads it..."])?;
        rune_script::delay(cx, 5).await?;
        rune_script::mes(cx, &["And starts to cry"])?;
        rune_script::delay(cx, 5).await?;
        rune_script::npcsay(
            cx,
            &[
                "This is very sweet",
                "I don't think I could ever get back together with the Duke",
                "But this is a very thoughtful gesture and I appreciate it",
                "Will you tell him that for me?",
            ],
        )
        .await?;
        ALumbridgeCarol::update_stage(cx, player, ALumbridgeCarol::DELIVERED_LETTER)?;
        Ok(())
    }
    pub async fn tramp_dialogue(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        match ALumbridgeCarol::get_stage(cx, player)? {
            ALumbridgeCarol::FIND_TRAMP => {
                rune_script::npcsay(
                    cx,
                    &[
                        "A job, eh?",
                        "Do you need me to \"take care\" of someone for you?",
                        "Because that'll cost you quite a lot",
                    ],
                )
                .await?;
                rune_script::say(cx, &["What?", "No", "Why would you assume that's what I meant?"]).await?;
                rune_script::npcsay(cx, &["I dunno"]).await?;
                rune_script::say(cx, &["The Duke of Lumbridge wants to offer you your old job back"]).await?;
                rune_script::npcsay(
                    cx,
                    &[
                        "That ol' git?",
                        "Why the bloody 'ell would he want to do that?",
                        "Practically threw me out the door, he did",
                    ],
                )
                .await?;
                let option: i32 = rune_script::multi(
                    cx,
                    &[
                        "A spirit told him to make amends for wrongs he's done",
                        "Do you want the job or not?",
                        "Nevermind then",
                    ],
                )
                .await?;
                if (option == (-1)) || (option == 2) {
                    return Ok(());
                } else if option == 0 {
                    rune_script::npcsay(
                        cx,
                        &["Oh did he now?", "Well forget about him", "He can stay doomed for all I care"],
                    )
                    .await?;
                }
                rune_script::npcsay(
                    cx,
                    &[
                        "No way I'm going back to that old job",
                        "You can tell the Duke to take his offer and stick it",
                        "Especially after what I found out after I left",
                        "I wouldn't've lasted much longer anyways",
                        "You ever wonder why those goblins are always holdin' on to so many chef's hats?",
                        "I actually feel sorry for the poor bloke that's working there now",
                        "Hope he keeps an eye out while walkin' home",
                        "Yeah, it's way safer here in this alleyway",
                    ],
                )
                .await?;
                rune_script::say(cx, &["Well alright then"]).await?;
                ALumbridgeCarol::update_stage(cx, player, ALumbridgeCarol::FOUND_TRAMP)?;
                let cape_color: i32 = data_conversions::random(cx, 0, 3)?;
                rune_script::npcsay(
                    cx,
                    &[
                        Some("Say you know what though".to_string()),
                        Some("I could actually use your help".to_string()),
                        Some(
                            "I've got me a job interview coming up and I need help to get some new clothes".to_string(),
                        ),
                        Some("My boots are all worn out so I'll need a new pair of those".to_string()),
                        Some(format!(
                            "And I also think a {} cape would look good",
                            str_arr(ALumbridgeCarol::CAPE_COLORS).get(cape_color)?
                        )),
                        Some("Could you find me those?".to_string()),
                    ],
                )
                .await?;
                if rune_script::multi(cx, &["Sure", "No way"]).await? != 0 {
                    return Ok(());
                }
                rune_script::npcsay(cx, &["Thanks mate"]).await?;
                player.get_cache(cx)?.set(cx, "arc_cape_color", cape_color)?;
                ALumbridgeCarol::update_stage(cx, player, ALumbridgeCarol::GET_CLOTHES)?;
            }
            ALumbridgeCarol::GET_CLOTHES => {
                let cape: i32 = player.get_cache(cx)?.get_int(cx, "arc_cape_color")?;
                if rune_script::ifheld(cx, ItemId::BOOTS.id(), 1)?
                    && rune_script::ifheld(cx, Arr::of(ALumbridgeCarol::CAPE_IDS).get(cape)?, 1)?
                {
                    rune_script::say(cx, &["I have what you asked for"]).await?;
                    rune_script::npcsay(cx, &["Good stuff, mate", "Give 'em here if you would"]).await?;
                    rune_script::mes(cx, &["You hand the tramp the clothes"])?;
                    // The boots or the cape may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                    if (!rune_script::ifheld(cx, ItemId::BOOTS.id(), 1)?)
                        || (!rune_script::ifheld(cx, Arr::of(ALumbridgeCarol::CAPE_IDS).get(cape)?, 1)?)
                    {
                        return Ok(());
                    }
                    rune_script::remove(cx, ItemId::BOOTS.id(), 1)?;
                    rune_script::remove(cx, Arr::of(ALumbridgeCarol::CAPE_IDS).get(cape)?, 1)?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::npcsay(cx, &["You've done me a great service, you have"]).await?;
                    ALumbridgeCarol::update_stage(cx, player, ALumbridgeCarol::HELPED_TRAMP)?;
                    player.get_cache(cx)?.remove(cx, Some("arc_cape_color"))?;
                } else {
                    rune_script::say(cx, &["What did you need again?"]).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            Some("How thick are you?".to_string()),
                            Some("I need a new pair of boots".to_string()),
                            Some(format!("And a {} cape", str_arr(ALumbridgeCarol::CAPE_COLORS).get(cape)?)),
                        ],
                    )
                    .await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn shilop_dialogue(cx: &Cx, player: Player, npc: Npc, stage: i32) -> Result<()> {
        let mut option: i32 = 0;
        match stage {
            ALumbridgeCarol::FIND_SHILOP => {
                rune_script::say(cx, &["Hello there, youngster"]).await?;
                rune_script::npcsay(cx, &["I don't know what you want from me", "I didn't do nothing"]).await?;
                rune_script::say(
                    cx,
                    &[
                        "The Duke of Lumbridge asked me to come find you",
                        "He felt bad for sending you away the other day",
                    ],
                )
                .await?;
                rune_script::npcsay(
                    cx,
                    &[
                        "Oh that guy?",
                        "Yeah he's a jerk",
                        "All I wanted was some stuff to get started adventuring",
                        "But he just had some grown up bring me back here",
                    ],
                )
                .await?;
                if rune_script::multi(cx, &["Well maybe I could help you out", "That's too bad"]).await? != 0 {
                    return Ok(());
                }
                rune_script::say(cx, &["What do you need to start adventuring?"]).await?;
                rune_script::npcsay(cx, &["What I really need is something to slay monsters with"]).await?;
                rune_script::say(cx, &["Are you sure your mum is okay with that?"]).await?;
                rune_script::npcsay(
                    cx,
                    &[
                        "Yeah she says it's fine",
                        "I'm away from home so much that it'll be good if I can protect myself",
                    ],
                )
                .await?;
                option =
                    rune_script::multi(cx, &["Well alright if you say so", "No way I'm getting you a weapon"]).await?;
                if option == (-1) {
                    return Ok(());
                } else if option == 1 {
                    rune_script::npcsay(cx, &["Fine suit yourself", "But I thought you wanted to help me"]).await?;
                }
                rune_script::say(cx, &["What did you have in mind?"]).await?;
                rune_script::npcsay(cx, &["Could you bring me a bronze dagger?", "I think that might work"]).await?;
                ALumbridgeCarol::update_stage(cx, player, ALumbridgeCarol::GET_DAGGER)?;
            }
            ALumbridgeCarol::GET_DAGGER => {
                rune_script::npcsay(cx, &["Do you have the bronze dagger yet?"]).await?;
                if rune_script::ifheld(cx, ItemId::BRONZE_DAGGER.id(), 1)? {
                    rune_script::say(cx, &["Yes, I have it right here"]).await?;
                    rune_script::mes(cx, &["You hand Shilop the bronze dagger"])?;
                    // The dagger may be gone by the end of the line, a deliberate deviation (design §2, U182).
                    if !rune_script::ifheld(cx, ItemId::BRONZE_DAGGER.id(), 1)? {
                        return Ok(());
                    }
                    rune_script::remove(cx, ItemId::BRONZE_DAGGER.id(), 1)?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::npcsay(cx, &["Hurray!"]).await?;
                    rune_script::mes(cx, &["Shilop holds the bronze dagger and swings it around for a bit"])?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::mes(cx, &["He suddenly doesn't seem as pleased"])?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::say(cx, &["What's wrong?"]).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "This is much too small",
                            "I won't be able to protect myself with this",
                            "You should bring me a bronze longsword instead",
                            "That would be much better",
                        ],
                    )
                    .await?;
                    ALumbridgeCarol::update_stage(cx, player, ALumbridgeCarol::GET_LONGSWORD)?;
                    loop {
                        option = rune_script::multi(
                            cx,
                            &["Alright, I'll be back", "There's no way I'm doing that", "Can I have my dagger back?"],
                        )
                        .await?;
                        if option == (-1) {
                            return Ok(());
                        } else if option == 2 {
                            rune_script::npcsay(
                                cx,
                                &["Oh I'll hang on to it", "I needed something to spread jam on my bread"],
                            )
                            .await?;
                        }
                        if !(option == 2) {
                            break;
                        }
                    }
                    rune_script::npcsay(cx, &["Well, I'll be waiting here"]).await?;
                } else {
                    rune_script::say(cx, &["No, not yet"]).await?;
                }
            }
            ALumbridgeCarol::GET_LONGSWORD => {
                rune_script::npcsay(cx, &["Do you have the bronze longsword yet?"]).await?;
                if rune_script::ifheld(cx, ItemId::BRONZE_LONG_SWORD.id(), 1)? {
                    rune_script::say(cx, &["Yes, I have it right here"]).await?;
                    rune_script::mes(cx, &["You hand Shilop the bronze longsword"])?;
                    // The longsword may be gone by the end of the line, a deliberate deviation (design §2, U182).
                    if !rune_script::ifheld(cx, ItemId::BRONZE_LONG_SWORD.id(), 1)? {
                        return Ok(());
                    }
                    rune_script::remove(cx, ItemId::BRONZE_LONG_SWORD.id(), 1)?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::npcsay(cx, &["Hurray!"]).await?;
                    rune_script::mes(cx, &["Shilop tries to lift the longsword to swing it but it is too heavy"])?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::mes(cx, &["He suddenly doesn't seem as pleased"])?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::say(cx, &["What's wrong?"]).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "This is too heavy",
                            "I can't even swing this",
                            "You should bring me a bronze short sword instead",
                            "That would be much better",
                        ],
                    )
                    .await?;
                    ALumbridgeCarol::update_stage(cx, player, ALumbridgeCarol::GET_SWORD)?;
                    loop {
                        option = rune_script::multi(
                            cx,
                            &[
                                "Alright, I'll be back",
                                "There's no way I'm doing that",
                                "Can I have my longsword back?",
                            ],
                        )
                        .await?;
                        if option == (-1) {
                            return Ok(());
                        } else if option == 2 {
                            rune_script::npcsay(cx, &["Oh I'll hang on to it", "I'll grow into it some day"]).await?;
                        }
                        if !(option == 2) {
                            break;
                        }
                    }
                    rune_script::npcsay(cx, &["Well, I'll be waiting here"]).await?;
                } else {
                    rune_script::say(cx, &["No, not yet"]).await?;
                }
            }
            ALumbridgeCarol::GET_SWORD => {
                rune_script::npcsay(cx, &["Do you have the bronze short sword yet?"]).await?;
                if rune_script::ifheld(cx, ItemId::BRONZE_SHORT_SWORD.id(), 1)? {
                    rune_script::say(cx, &["Yes, I have it right here"]).await?;
                    rune_script::mes(cx, &["You hand Shilop the bronze short sword"])?;
                    // The short sword may be gone by the end of the line, a deliberate deviation (design §2, U182).
                    if !rune_script::ifheld(cx, ItemId::BRONZE_SHORT_SWORD.id(), 1)? {
                        return Ok(());
                    }
                    rune_script::remove(cx, ItemId::BRONZE_SHORT_SWORD.id(), 1)?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::npcsay(cx, &["Hurray!"]).await?;
                    rune_script::mes(cx, &["Shilop holds the bronze short sword and swings it around for a bit"])?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::mes(cx, &["He looks very pleased!"])?;
                    rune_script::delay(cx, 5).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "This is just right",
                            "I'll be able to slay tons of monsters with this",
                            "Thanks a lot adventurer!",
                        ],
                    )
                    .await?;
                    ALumbridgeCarol::update_stage(cx, player, ALumbridgeCarol::HELPED_SHILOP)?;
                    rune_script::say(cx, &["I'm glad you like it", "Don't poke your eye out!"]).await?;
                } else {
                    rune_script::say(cx, &["No, not yet"]).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn party_dialogue(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        if npc.get_id(cx)? == NpcId::DUKE_OF_LUMBRIDGE.id() {
            rune_script::npcsay(cx, &["Hello and welcome to my Christmas party!"]).await?;
            if ALumbridgeCarol::get_stage(cx, player)? == ALumbridgeCarol::PARTY_TIME {
                rune_script::npcsay(
                    cx,
                    &[
                        "Listen",
                        "On my way over here I was thinking about how much you helped me today",
                        "And so I wanted to repay your kindness",
                    ],
                )
                .await?;
                let option: i32 = rune_script::multi(cx, &["You don't have to do that", "It's about time"]).await?;
                if option == (-1) {
                    return Ok(());
                } else if option == 0 {
                    rune_script::npcsay(cx, &["No I insist"]).await?;
                }
                rune_script::npcsay(
                    cx,
                    &[
                        "So I thought I would make sure you got something nice",
                        "When I sent your mother her invite I asked her to bring you something special",
                        "She says she would have brought it anyways",
                        "But I'm pretty sure she would have forgot if it weren't for me",
                        "So you're welcome!",
                    ],
                )
                .await?;
                rune_script::say(cx, &["Thanks..."]).await?;
                ALumbridgeCarol::update_stage(cx, player, ALumbridgeCarol::TAKING_CREDIT)?;
            }
        } else if npc.get_id(cx)? == NpcId::MUM.id() {
            rune_script::npcsay(cx, &["Hi sweetie!"]).await?;
            let stage: i32 = ALumbridgeCarol::get_stage(cx, player)?;
            if stage == ALumbridgeCarol::PARTY_TIME {
                rune_script::npcsay(cx, &["I think the Duke has something he wants to say to you"]).await?;
            } else if stage == ALumbridgeCarol::TAKING_CREDIT {
                rune_script::npcsay(
                    cx,
                    &[
                        "I hope you're having a lovely time",
                        "I've heard from these people that you did a lot of really nice things today",
                        "So I made you a Christmas present!",
                        "Here you go",
                    ],
                )
                .await?;
                rune_script::mes(cx, &["Your mum hands you a hand-knitted Christmas sweater"])?;
                if player.is_male(cx)? {
                    rune_script::give(cx, ItemId::RED_CHRISTMAS_SWEATER.id(), 1)?;
                } else {
                    rune_script::give(cx, ItemId::FEMALE_RED_CHRISTMAS_SWEATER.id(), 1)?;
                }
                rune_script::delay(cx, 5).await?;
                rune_script::npcsay(
                    cx,
                    &["I hope to see you wearing it for the rest of the party", "It'll keep you nice and warm"],
                )
                .await?;
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("@gre@Congratulations! You have completed A RuneScape Carol!"),
                )?;
                ALumbridgeCarol::update_stage(cx, player, ALumbridgeCarol::COMPLETED)?;
            } else {
                let mut wearing_sweater: bool = false;
                for id in Arr::of(ALumbridgeCarol::SWEATER_IDS).to_vec() {
                    if rune_script::ifworn(cx, id)? {
                        wearing_sweater = true;
                        break;
                    }
                }
                if wearing_sweater {
                    rune_script::npcsay(
                        cx,
                        &[
                            "I see you're wearing the Christmas sweater I knitted for you",
                            "I hope it's keeping you nice and warm!",
                            "I forgot to tell you earlier, but the material I used is great for dyeing",
                            "So if you wanted a different colour you could redye it yourself",
                        ],
                    )
                    .await?;
                } else {
                    rune_script::npcsay(
                        cx,
                        &[
                            "You aren't wearing your Christmas sweater?",
                            "Oh, I knew I should have made you something else",
                        ],
                    )
                    .await?;
                    rune_script::mes(cx, &["Your mum looks a bit sad"])?;
                }
            }
        } else if npc.get_id(cx)? == NpcId::TRAMP.id() {
            rune_script::npcsay(
                cx,
                &[
                    "Oi mate",
                    "Thanks again for the help with those clothes",
                    "Unfortunately on my way to the interview",
                    "I was jumped by some mugger and he took my cape",
                    "And then the interviewer told me I didn't dress professionally enough for the job",
                    "So you'll probably see me around the alleyways",
                    "But that's alright",
                    "It's not a bad life, it is",
                ],
            )
            .await?;
        } else if npc.get_id(cx)? == NpcId::SHILOP.id() {
            rune_script::npcsay(
                cx,
                &[
                    "Hello!",
                    "If you're wondering where my sword is my mom took it",
                    "I might have accidentally poked one of her cats",
                    "She said I could have it back after New Year's though",
                ],
            )
            .await?;
        }
        Ok(())
    }
    pub fn in_party_room(cx: &Cx, npc: Npc) -> Result<bool> {
        return Ok((((npc.get_x(cx)? >= ALumbridgeCarol::PARTY_ROOM_MIN_X)
            && (npc.get_x(cx)? <= ALumbridgeCarol::PARTY_ROOM_MAX_X))
            && (npc.get_y(cx)? >= ALumbridgeCarol::PARTY_ROOM_MIN_Y))
            && (npc.get_y(cx)? <= ALumbridgeCarol::PARTY_ROOM_MAX_Y));
    }
    pub fn has_sweater(cx: &Cx, player: Player) -> Result<bool> {
        for id in Arr::of(ALumbridgeCarol::SWEATER_IDS).to_vec() {
            if rune_script::ifheld(cx, id, 1)? {
                return Ok(true);
            }
            if rune_script::ifworn(cx, id)? {
                return Ok(true);
            }
            if nn(&player.get_bank(cx)?)?.has_item_id(cx, id)? {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    pub fn update_stage(cx: &Cx, player: Player, new_stage: i32) -> Result<()> {
        player.get_cache(cx)?.set(cx, "a_lumbridge_carol", new_stage)?;
        Ok(())
    }
    pub fn get_stage(cx: &Cx, player: Player) -> Result<i32> {
        return Ok(if player.get_cache(cx)?.has_key(cx, Some("a_lumbridge_carol"))? {
            player.get_cache(cx)?.get_int(cx, "a_lumbridge_carol")?
        } else {
            0
        });
    }
}
impl OpInvTrigger for ALumbridgeCarol {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::DUKES_JOURNAL.id() {
                rune_script::mes(cx, &["You open the Duke's journal"])?;
                rune_script::mes(cx, &["Which page would you like to turn to?"])?;
                let page: i32 = rune_script::multi(cx, &["page 1", "page 2", "page 3"]).await?;
                if page == 0 {
                    action_sender::send_box(cx, Some(player), &" %Tonight I was visited by three spirits %The first spirit told me that his name was Praeteritum %He then showed me a vision of a Christmas from my past %I remember it well %It was the Christmas that I lost the love of my life %I was young and stupid %She wanted me to spend time with her and her family %But I was too concerned with my dukedom and riches %And I turned her away %I broke her heart %And she never came around again".to_string(), true)?;
                } else if page == 1 {
                    action_sender::send_box(cx, Some(player), &" %The second spirit said his name was Praesens %He showed me a vision of a man that I recently banished from Lumbridge %I kicked him out because he ruined Thanksgiving dinner %He forgot to buy ingredients for the pie %Apparently he is now living as a tramp in Varrock".to_string(), true)?;
                } else if page == 2 {
                    action_sender::send_box(cx, Some(player), &"The third and final spirit told me his name was Futurum %The vision he had for me was the strangest of all %It seemed to be a vision of the future %In the vision, it was Christmas time like it is now %The ghost showed me a man %He was living at home, still with his elderly mother and her cats %You could tell they did not have much money %I didn't recognize the man, so I asked the spirit who he was %The ghost told me that this man was Shilop %I was astonished to see that the young lad had grown up to be so miserable %Why just the other day the young lad had come all the way down from Varrock %He asked me for a quest and some gear to get him started with adventuring %Of course I told him that he was being ridiculous %I told him that adventuring was not a life he should be persuing %I had Hans take him back home".to_string(), true)?;
                }
                if ALumbridgeCarol::get_stage(cx, player)? == ALumbridgeCarol::GHOST_STORY {
                    ALumbridgeCarol::update_stage(cx, player, ALumbridgeCarol::READ_BOOK)?;
                }
            } else if item.get_catalog_id(cx)? == ItemId::DUKE_PARCHMENT.id() {
                rune_script::mes(cx, &["You find a quill and ink bottle nearby on the ground"])?;
                rune_script::mes(cx, &["That's lucky!"])?;
                rune_script::delay(cx, 5).await?;
                rune_script::mes(cx, &["You begin to write an apology letter as if it were from the Duke"])?;
                rune_script::delay(cx, 5).await?;
                rune_script::mes(cx, &["Oh, rarely have words poured from your penny pencil--"])?;
                rune_script::delay(cx, 5).await?;
                rune_script::mes(cx, &["err, quill--"])?;
                rune_script::delay(cx, 5).await?;
                rune_script::mes(cx, &["with such feverish fluidity"])?;
                rune_script::delay(cx, 5).await?;
                rune_script::mes(cx, &["Before long, you have written a beautiful and heartfelt apology letter"])?;
                // The parchment may be gone by the end of the writing, a deliberate deviation (design §2, U179).
                if !rune_script::ifheld(cx, ItemId::DUKE_PARCHMENT.id(), 1)? {
                    return Ok(());
                }
                rune_script::remove(cx, ItemId::DUKE_PARCHMENT.id(), 1)?;
                rune_script::give(cx, ItemId::APOLOGY_LETTER.id(), 1)?;
            } else if item.get_catalog_id(cx)? == ItemId::APOLOGY_LETTER.id() {
                action_sender::send_box(cx, Some(player), &"My Love, % %I hope you're doing well. I've been reflecting on our past and the choices I made, and I want to sincerely apologize for my actions. I realize I made a terrible mistake by prioritizing my career over our relationship, especially during important moments like Christmas. % %I deeply regret the pain I caused you, and I now understand the importance of love and connection in life. I've made changes to my priorities, and I hope you can find it in your heart to forgive me. I miss you and would love the chance to make amends and rebuild what we once had. % %Horacio".to_string(), true)?;
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok((((item.get_catalog_id(cx)? == ItemId::DUKES_JOURNAL.id())
            || (item.get_catalog_id(cx)? == ItemId::APOLOGY_LETTER.id()))
            && fastrsc_java::string::equals_ignore_case(&command, "read"))
            || ((item.get_catalog_id(cx)? == ItemId::DUKE_PARCHMENT.id()) && (command == "write")));
    }
}
impl TalkNpcTrigger for ALumbridgeCarol {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let option: i32 = rune_script::multi(cx, &["Who are you?", "Is the Duke still doomed?"]).await?;
            if option == 0 {
                if npc.get_id(cx)? == NpcId::PRAETERITUM.id() {
                    rune_script::npcsay(
                        cx,
                        &[
                            "I am the ghost of Christmas past",
                            "People do not throw Christmas parties like they used to",
                            "Now the Christmas parties in the second age?",
                            "Those were where it was at!",
                        ],
                    )
                    .await?;
                } else if npc.get_id(cx)? == NpcId::PRAESENS.id() {
                    rune_script::npcsay(
                        cx,
                        &[
                            "I am the ghost of Christmas present",
                            "That's \"present\" as in the current time",
                            "Not \"presents\" as in gifts",
                            "People get that mixed up all the time",
                        ],
                    )
                    .await?;
                } else if npc.get_id(cx)? == NpcId::FUTURUM.id() {
                    rune_script::npcsay(
                        cx,
                        &["I am the ghost of Christmas future", "Would you mind getting me some eggnog?"],
                    )
                    .await?;
                    rune_script::say(cx, &["What's eggnog?"]).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "Oh yeah",
                            "They haven't invented that yet",
                            "Well, you'll have something to look forward to on future Christmases!",
                        ],
                    )
                    .await?;
                }
            } else if option == 1 {
                rune_script::npcsay(
                    cx,
                    &[
                        "Well he was",
                        "He didn't really seem to learn anything",
                        "And you did all the work of course",
                        "But then he invited us to this party",
                        "So we'll let him slide",
                        "The friends he makes here today will stick around for a long time",
                    ],
                )
                .await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(((npc.get_id(cx)? == NpcId::PRAETERITUM.id()) || (npc.get_id(cx)? == NpcId::PRAESENS.id()))
            || (npc.get_id(cx)? == NpcId::FUTURUM.id()));
    }
}
impl UseInvTrigger for ALumbridgeCarol {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut sweater: Item;
            let mut dye: Item;
            if data_conversions::in_array(cx, Some(Arr::of(ALumbridgeCarol::SWEATER_IDS)), item1.get_catalog_id(cx)?)? {
                sweater = item1;
                dye = item2;
            } else {
                sweater = item2;
                dye = item1;
            }
            let mut new_sweater_id: i32 =
                nn(&cx.statics::<ALumbridgeCarolStatics>()?.dye_to_sweater.get().get(&dye.get_catalog_id(cx)?))?;
            if !player.is_male(cx)? {
                let sweater_offset: i32 =
                    ItemId::FEMALE_RED_CHRISTMAS_SWEATER.id() - ItemId::RED_CHRISTMAS_SWEATER.id();
                new_sweater_id += sweater_offset;
            }
            rune_script::mes(cx, &["You dye the sweater"])?;
            rune_script::remove(cx, sweater.get_catalog_id(cx)?, 1)?;
            rune_script::remove(cx, dye.get_catalog_id(cx)?, 1)?;
            rune_script::give(cx, new_sweater_id, 1)?;
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        let mut sweater: bool = false;
        let mut dye: bool = false;
        for id in Arr::of(ALumbridgeCarol::SWEATER_IDS).to_vec() {
            if item1.get_catalog_id(cx)? == id {
                sweater = true;
                break;
            }
            if item2.get_catalog_id(cx)? == id {
                sweater = true;
                break;
            }
        }
        for id in Arr::of(ALumbridgeCarol::DYE_IDS).to_vec() {
            if item1.get_catalog_id(cx)? == id {
                dye = true;
                break;
            }
            if item2.get_catalog_id(cx)? == id {
                dye = true;
                break;
            }
        }
        return Ok(sweater && dye);
    }
}
