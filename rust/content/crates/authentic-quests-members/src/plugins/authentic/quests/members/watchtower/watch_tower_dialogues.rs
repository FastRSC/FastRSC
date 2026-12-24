// Translated from fastrsc/content/plugins/authentic/quests/members/watchtower/WatchTowerDialogues.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delnpc;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::combat_odyssey::CombatOdyssey;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;

pub struct WatchTowerDialogues {
    me: Weak<WatchTowerDialogues>,
}
impl WatchTowerDialogues {
    pub fn new(cx: &Cx) -> Result<Rc<WatchTowerDialogues>> {
        Ok(Rc::new_cyclic(|me| WatchTowerDialogues { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WatchTowerDialogues> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn finger_nails_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        if player.get_quest_stage_quest_interface(cx, self.rc())? == 1 {
            say(cx, Some(player), Some(n), &["Have a look at these"]).await?;
            // The fingernails may be gone by the end of the line, a deliberate deviation (design §2, U182).
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::FINGERNAILS.id())?))?
                == ((-1) as i64)
            {
                return Ok(());
            }
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Interesting, very interesting",
                    "Long nails...grey in colour",
                    "Well chewed...",
                    "Of course, they belong to a skavid",
                ],
            )
            .await?;
            say(cx, Some(player), Some(n), &["A skavid ?"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "A servant race to the ogres",
                    "Gray depressed looking creatures",
                    "Always loosing nails, teeth and hair",
                    "They inhabit the caves in the mendip hills",
                    "They normally keep to themselves though",
                    "It's unusual for them to venture from their caves",
                ],
            )
            .await?;
            let m: i32 =
                multi(cx, player, Some(n), &["What do you suggest that I do ?", "Shall I search the caves ?"]).await?;
            if m == 0 {
                Box::pin(self.watchtower_wizard_dialogue(cx, player, n, WatchTowerWizard::SEARCHINGTHECAVES)).await?;
            } else if m == 1 {
                Box::pin(self.watchtower_wizard_dialogue(cx, player, n, WatchTowerWizard::SEARCHINGTHECAVES)).await?;
            }
        } else {
            player.message(cx, Some("The wizard has no need for more evidence"))?;
        }
        Ok(())
    }
    pub async fn stolen_gold_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(cx, Some(player), Some(n), &["Where is my gold from that traitor toban?"]).await?;
        let sub_menu: i32 =
            multi(cx, player, Some(n), &["I have your gold", "I haven't got it yet", "I have lost the key!"]).await?;
        if sub_menu == 0 {
            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::STOLEN_GOLD.id(), Some(false))? {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well well, the little rat has got it!",
                        "take this to show the little rat is a friend to the ogres",
                        "Hahahahaha!",
                    ],
                )
                .await?;
                // The gold may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::STOLEN_GOLD.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                player.message(cx, Some("The ogre gives you part of a horrible statue"))?;
                give(cx, Some(player), ItemId::OGRE_RELIC_PART_HEAD.id(), 1)?;
                if player.get_cache(cx)?.has_key(cx, Some("ogre_og"))? {
                    player.get_cache(cx)?.remove(cx, Some("ogre_og"))?;
                }
                if !player.get_cache(cx)?.has_key(cx, Some("ogre_relic_part_3"))? {
                    /* Very strange setup of quest tbh, but that's what it is **/
                    player.get_cache(cx)?.store(cx, Some("ogre_relic_part_3"), true)?;
                }
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["That is not what I want rat!", "If you want to impress me", "Then get the gold I asked for!"],
                )
                .await?;
            }
        } else if sub_menu == 1 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Don't come back until you have it", "Unless you want to be on tonight's menu!"],
            )
            .await?;
        } else if sub_menu == 2 {
            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::KEY.id(), Some(false))? {
                npcsay(cx, Some(player), Some(n), &["Oh yeah! what's that then ?"]).await?;
                player.message(cx, Some("It seems you still have the key..."))?;
            } else {
                npcsay(cx, Some(player), Some(n), &["Idiot! take another and don't lose it!"]).await?;
                give(cx, Some(player), ItemId::KEY.id(), 1)?;
            }
        }
        Ok(())
    }
    pub async fn tooth_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(cx, Some(player), Some(n), &["The morsel is back", "Does it have our tooth for us ?"]).await?;
        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::OGRE_TOOTH.id(), Some(false))? {
            say(cx, Some(player), Some(n), &["I have it"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["It's got it, good good", "That should annoy gorad wonderfully", "Heheheheh!"],
            )
            .await?;
            // The tooth may be gone by the end of the talk, a deliberate deviation (design §2, U179).
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::OGRE_TOOTH.id())?))? == ((-1) as i64)
            {
                return Ok(());
            }
            npcsay(cx, Some(player), Some(n), &["Heres a token of my gratitude"]).await?;
            give(cx, Some(player), ItemId::OGRE_RELIC_PART_BASE.id(), 1)?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Some old gem I stole from Gorad...", "And an old part of a statue", "Heheheheh!"],
            )
            .await?;
            player.message(cx, Some("The ogre hands you a large crystal"))?;
            player.message(cx, Some("The ogre gives you part of a statue"))?;
            give(cx, Some(player), ItemId::POWERING_CRYSTAL1.id(), 1)?;
            if player.get_cache(cx)?.has_key(cx, Some("ogre_grew"))? {
                player.get_cache(cx)?.remove(cx, Some("ogre_grew"))?;
            }
            if !player.get_cache(cx)?.has_key(cx, Some("ogre_relic_part_2"))? {
                player.get_cache(cx)?.store(cx, Some("ogre_relic_part_2"), true)?;
            }
        } else {
            say(cx, Some(player), Some(n), &["Err, I don't have it"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Morsel, you dare to return without the tooth!", "Either you are a fool, or want to be eaten!"],
            )
            .await?;
        }
        Ok(())
    }
    pub async fn dragon_bone_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(cx, Some(player), Some(n), &["Ha ha ha! small thing returns", "Did you bring the dragon bone ?"])
            .await?;
        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DRAGON_BONES.id(), Some(false))? {
            say(cx, Some(player), Some(n), &["When I say I will get something I get it!"]).await?;
            // The dragon bones may be gone by the end of the talk, a deliberate deviation (design §2, U179).
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DRAGON_BONES.id())?))?
                == ((-1) as i64)
            {
                return Ok(());
            }
            npcsay(cx, Some(player), Some(n), &["Ha ha ha! small thing has done it", "Toban is glad, take this..."])
                .await?;
            player.message(cx, Some("The ogre gives you part of a statue"))?;
            give(cx, Some(player), ItemId::OGRE_RELIC_PART_BODY.id(), 1)?;
            if player.get_cache(cx)?.has_key(cx, Some("ogre_toban"))? {
                player.get_cache(cx)?.remove(cx, Some("ogre_toban"))?;
            }
            if !player.get_cache(cx)?.has_key(cx, Some("ogre_relic_part_1"))? {
                player.get_cache(cx)?.store(cx, Some("ogre_relic_part_1"), true)?;
            }
        } else {
            say(cx, Some(player), Some(n), &["I have nothing for you"]).await?;
            npcsay(cx, Some(player), Some(n), &["Then you shall get nothing from me!"]).await?;
        }
        Ok(())
    }
    pub async fn watchtower_wizard_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if n.get_id(cx)? == NpcId::WATCHTOWER_WIZARD.id() {
            if c_id == (-1) {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    -1 => {
                        if player.get_cache(cx)?.has_key(cx, Some("watchtower_scroll"))? {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Greetings friend", "I trust all is well with you ?", "Yanilee is safe at last!"],
                            )
                            .await?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Hello again adventurer", "Thanks again for your help in keeping us safe"],
                            )
                            .await?;
                            let finish: i32 =
                                multi(cx, player, Some(n), &["I lost the scroll you gave me", "That's okay"]).await?;
                            if finish == 0 {
                                if (!nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::SPELL_SCROLL.id())?)
                                    && (!player
                                        .get_carried_items(cx)?
                                        .has_catalog_id_i32(cx, ItemId::SPELL_SCROLL.id())?)
                                {
                                    npcsay(cx, Some(player), Some(n), &["Never mind, have another..."]).await?;
                                    give(cx, Some(player), ItemId::SPELL_SCROLL.id(), 1)?;
                                } else if nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::SPELL_SCROLL.id())? {
                                    //maybe non-kosher message though it was also bank restricted
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["Ho ho ho! a comedian to the finish!", "There it is, in your bank!"],
                                    )
                                    .await?;
                                } else {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["Ho ho ho! a comedian to the finish!", "There it is, in your backpack!"],
                                    )
                                    .await?;
                                }
                            } else if finish == 1 {
                                npcsay(cx, Some(player), Some(n), &["We are always in your debt..."]).await?;
                            }
                        }
                    }
                    0 => {
                        npcsay(cx, Some(player), Some(n), &["Oh my Oh my!"]).await?;
                        let menu: i32 =
                            multi(cx, player, Some(n), &["What's the matter ?", "You wizards are always complaining"])
                                .await?;
                        if menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Oh dear oh dear",
                                    "Darn and drat",
                                    "We try hard to keep this town protected",
                                    "But how can we do that when the watchtower isn't working ?",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["What do you mean it isn't working ?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "The watchtower here works by the power of a magical device",
                                    "An ancient spell designed to ward off ogres",
                                    "That has been in place here for many moons",
                                    "The exact knowledge of the spell is lost to us now",
                                    "But the essence of the spell",
                                    "Has been infused into 4 powering crystals",
                                    "To keep the tower protected from the hordes in the mendips...",
                                ],
                            )
                            .await?;
                            let menu2: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &[
                                    "So how come the spell dosen't work ?",
                                    "I'm not interested in the rantings of an old wizard",
                                ],
                            )
                            .await?;
                            if menu2 == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["The crystals! the crystals!", "They have been taken!"],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["Taken..."]).await?;
                                npcsay(cx, Some(player), Some(n), &["Stolen!"]).await?;
                                say(cx, Some(player), Some(n), &["Stolen..."]).await?;
                                npcsay(cx, Some(player), Some(n), &["Yes, yes! do I have to repeat myself ?"]).await?;
                                player.message(cx, Some("The wizard seems very stressed..."))?;
                                let menu3: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &["Can I be of help ?", "I'm not sure I can help", "I'm not interested"],
                                )
                                .await?;
                                if menu3 == 0 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Help ?",
                                            "Oh wonderful dear traveller",
                                            "Yes I could do with an extra pair of eyes here",
                                        ],
                                    )
                                    .await?;
                                    say(cx, Some(player), Some(n), &["???"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "There must be some evidence of what has happened somewhere",
                                            "Perhaps you could assist me in searching for clues",
                                        ],
                                    )
                                    .await?;
                                    say(cx, Some(player), Some(n), &["I would be happy to"]).await?;
                                    npcsay(cx, Some(player), Some(n), &["Try searching the surrounding area"]).await?;
                                    /* QUEST START - STAGE 1 **/
                                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                                } else if menu3 == 1 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["Oh dear what am I to do ?", "The safety of this whole area is in jeopardy!"],
                                    )
                                    .await?;
                                } else if menu3 == 2 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["That's typical nowadays", "Its left to us wizards to do all the work..."],
                                    )
                                    .await?;
                                    player.message(cx, Some("The wizard is not impressed"))?;
                                }
                            } else if menu2 == 1 {
                                player.message(cx, Some("The wizard gives you a suspicious look"))?;
                            }
                        } else if menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Complaining ?.... complaining !",
                                    "What folks these days don't realize",
                                    "Is that if it wasn't for us wizards",
                                    "This entire world would be overrun",
                                    "With every creature that walks this world!",
                                ],
                            )
                            .await?;
                            player.message(cx, Some("The wizard angrily walks away"))?;
                        }
                    }
                    1 => {
                        npcsay(cx, Some(player), Some(n), &["Hello again", "Did you find anything of interest ?"])
                            .await?;
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::FINGERNAILS.id(), Some(false))? {
                            Box::pin(self.finger_nails_dialogue(cx, player, n)).await?;
                        } else {
                            /* EASTER EGG? IN OFFICIAL RSC THE RELATED QUEST ITEMS WERE NOT CHECKED
                             * BUT INSTEAD THE REGULAR ONES (see wiki)
                             * **/
                            if ((player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::EYE_PATCH.id(),
                                Some(false),
                            )? || player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::GOBLIN_ARMOUR.id(),
                                Some(false),
                            )?) || player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::IRON_DAGGER.id(),
                                Some(false),
                            )?) || player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::WIZARDS_ROBE.id(),
                                Some(false),
                            )? {
                                if player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::EYE_PATCH.id(),
                                    Some(false),
                                )? {
                                    say(cx, Some(player), Some(n), &["I found this eye patch"]).await?;
                                } else if player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::GOBLIN_ARMOUR.id(),
                                    Some(false),
                                )? {
                                    say(cx, Some(player), Some(n), &["Have a look at this goblin armour"]).await?;
                                } else if player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::IRON_DAGGER.id(),
                                    Some(false),
                                )? {
                                    say(cx, Some(player), Some(n), &["I found a dagger"]).await?;
                                } else if player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::WIZARDS_ROBE.id(),
                                    Some(false),
                                )? {
                                    say(cx, Some(player), Some(n), &["I have this robe"]).await?;
                                }
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Let me see...",
                                        "No, sorry this is not evidence",
                                        "You need to keep searching im afraid",
                                    ],
                                )
                                .await?;
                            } else {
                                say(cx, Some(player), Some(n), &["No nothing yet"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Oh dear oh dear", "There must be something somewhere"],
                                )
                                .await?;
                            }
                        }
                    }
                    2 => {
                        npcsay(cx, Some(player), Some(n), &["How's it going ?"]).await?;
                        let new_m: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "I am having difficulty with the tribes",
                                "I have everything under control",
                                "I have lost something the ogres gave to me",
                            ],
                        )
                        .await?;
                        if new_m == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Talk to them face to face",
                                    "And don't show any fear",
                                    "Make sure you are rested and well-fed",
                                    "And fight the good fight!",
                                ],
                            )
                            .await?;
                        } else if new_m == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Good, good! I will expect the crystals back shortly then..."],
                            )
                            .await?;
                        } else if new_m == 2 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Oh deary me!",
                                    "Well there's nothing I can do about it",
                                    "You will have to go back to them i'm afraid",
                                ],
                            )
                            .await?;
                        }
                    }
                    3 => {
                        if (!player.get_cache(cx)?.has_key(cx, Some("has_ogre_companionship"))?)
                            && (!player.get_cache(cx)?.has_key(cx, Some("city_guard_riddle"))?)
                        {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Ah the warrior returns", "Have you found a way into Gu'Tanoth yet ?"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["I can't get past the guards"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well, ogres dislike others apart from their kind",
                                    "What you need is some form of proof of friendship",
                                    "Something to trick them into believing you are their friend",
                                    "...Which shouldn't be too hard considering their intelligence!",
                                ],
                            )
                            .await?;
                            if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::OGRE_RELIC.id(), None)? {
                                let lost_relic_menu: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &["I have lost the relic you gave me", "I will find my way in, no problem"],
                                )
                                .await?;
                                if lost_relic_menu == 0 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "What! lost the relic ? How careless!",
                                            "It's a good job I copied that design then...",
                                            "You can take this copy instead, its just as good",
                                        ],
                                    )
                                    .await?;
                                    give(cx, Some(player), ItemId::OGRE_RELIC.id(), 1)?;
                                } else if lost_relic_menu == 1 {
                                    npcsay(cx, Some(player), Some(n), &["Yes, I'm sure you will...good luck"]).await?;
                                }
                            }
                        } else if player.get_cache(cx)?.has_key(cx, Some("has_ogre_companionship"))?
                            && (!player.get_cache(cx)?.has_key(cx, Some("city_guard_riddle"))?)
                        {
                            npcsay(cx, Some(player), Some(n), &["How are you doing with the ogres ?"]).await?;
                            say(cx, Some(player), Some(n), &["I have gained entry to the city"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Already ? excellent!"]).await?;
                            say(cx, Some(player), Some(n), &["I still can't navigate the skavid caves"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["You need a map of some kind...", "I bet one of the ogres has one"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Okay thanks, I'll go and find out"]).await?;
                        } else {
                            npcsay(cx, Some(player), Some(n), &["How is the quest going ?"]).await?;
                            let puzzle_menu: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &[
                                    "Some of the city guards have set me a puzzle",
                                    "Can you tell me more about the city ?",
                                ],
                            )
                            .await?;
                            if puzzle_menu == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Ummm is that so ?",
                                        "I can't help you there, I never was much good at puzzles...",
                                    ],
                                )
                                .await?;
                            } else if puzzle_menu == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Yes indeed, this city is very ancient",
                                        "It's not clear whether the ogres actually constructed it",
                                        "Or whether they took it over from another race",
                                        "What I can tell you is that the whole city is controlled",
                                        "By a group of ogre shaman",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["Ogre shaman ?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Indeed, these ogres have harnessed the black arts...", "They wield great power"],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["They sound nasty!"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Indeed they are, but you must confront them",
                                        "To break the power of the ogres they must be beaten!",
                                    ],
                                )
                                .await?;
                                let s_menu: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    Some(n),
                                    false,
                                    &["But I'm scared of those shaman!", "Leave it to me, I fear no ogre"],
                                )
                                .await?;
                                //do not send over
                                if s_menu == 0 {
                                    say(cx, Some(player), Some(n), &["But i'm scared of those shaman!"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Scared ? to get this far and to falter now...",
                                            "Perchance you are not ready for the final challenge ?",
                                        ],
                                    )
                                    .await?;
                                } else if s_menu == 1 {
                                    say(cx, Some(player), Some(n), &["Leave it to me, I fear no ogre"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["That's the spirit!", "May your search prove fruitful!"],
                                    )
                                    .await?;
                                }
                            }
                        }
                    }
                    4 => {
                        npcsay(cx, Some(player), Some(n), &["How is the quest going ?"]).await?;
                        say(cx, Some(player), Some(n), &["I have worked out the guard's puzzle"]).await?;
                        npcsay(cx, Some(player), Some(n), &["My my! a wordsmith as well as a hero!"]).await?;
                        let mymy_menu: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "I am still trying to navigate the skavid caves",
                                "I am trying to get into the shaman's cave",
                                "It is going well",
                            ],
                        )
                        .await?;
                        if mymy_menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Take some illumination with you or else it will be dark!"],
                            )
                            .await?;
                        } else if mymy_menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Yes it will be well-guarded",
                                    "Hmmm, let me see...",
                                    "Ah yes, I gather some ogres are allergic to certain herbs...",
                                    "Now what was it ?",
                                    "It had white berries and blue leaves.... I remember that!",
                                    "You should try looking through some of the caves...",
                                ],
                            )
                            .await?;
                        } else if mymy_menu == 2 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Thats good to hear", "We are much closer to fixing the tower now"],
                            )
                            .await?;
                        }
                    }
                    5 => {
                        npcsay(cx, Some(player), Some(n), &["Hello again, how do you fare?"]).await?;
                        let quest_menu5: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &[
                                "It goes well, I can now navigate the skavid caves",
                                "I had a crystal but I lost it",
                                "I am now ready for the shaman",
                            ],
                        )
                        .await?;
                        //do not send over
                        if quest_menu5 == 0 {
                            say(cx, Some(player), Some(n), &["It goes well, I can now navigate the skavid caves"])
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["That is good news", "Let me know if you find anything of interest..."],
                            )
                            .await?;
                        } else if quest_menu5 == 1 {
                            say(cx, Some(player), Some(n), &["I had a crystal, but I lost it"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Oh no, well you had better go back there again then!"],
                            )
                            .await?;
                        } else if quest_menu5 == 2 {
                            say(cx, Some(player), Some(n), &["I am now ready for the shaman"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Remember all I told you, you must distract the guard somehow",
                                    "The herbs with blue leaves and berries is what you are looking for",
                                    "This herb is very poisonous however, handle it carefully",
                                    "Also, be on your guard in that cave",
                                    "Who know what monsters may be present in that awful place",
                                ],
                            )
                            .await?;
                        }
                    }
                    6 => {
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["I have found the cave of ogre shaman", "But I cannot touch them!"],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "That is because of their magical powers",
                                "We must fight them with their own methods",
                                "Do not speak to them!",
                                "I suggest a potion...",
                                "Collect some guam leaves",
                                "and some jangerberries",
                                "And mix in some ground bat bones",
                                "It is essential to return it to me before you use it",
                                "So I can empower it with my magic",
                                "Be very careful how you mix it, its extremely volatile",
                                "Mixing ingredients of this type in the wrong order can cause explosions!",
                                "I hope you've been brushing up in herblaw and magic ?",
                                "I must warn you that only experienced magicians can use this potion",
                                "It is too dangerous in the hands of the unskilled...",
                            ],
                        )
                        .await?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 7)?;
                    }
                    7 => {
                        npcsay(cx, Some(player), Some(n), &["Any more news ?"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::OGRE_POTION.id(), Some(false))? {
                            say(cx, Some(player), Some(n), &["Yes I have made the potion"]).await?;
                            npcsay(cx, Some(player), Some(n), &["That's great news, let me infuse it with magic..."])
                                .await?;
                            player.message(cx, Some("The wizard mutters strange words over the liquid"))?;
                            // The potion may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::OGRE_POTION.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            give(cx, Some(player), ItemId::MAGIC_OGRE_POTION.id(), 1)?;
                            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == 7
                            {
                                player.update_quest_stage(
                                    cx,
                                    fastrsc_content_api::api::constants::quests::WATCHTOWER,
                                    8,
                                )?;
                            }
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Here it is, a dangerous substance",
                                    "I must remind you that this potion can only be used",
                                    "If your magic ability is high enough",
                                ],
                            )
                            .await?;
                        } else {
                            say(cx, Some(player), Some(n), &["Can you tell me again what I need for the potion ?"])
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Yes indeed, you need some guam leaves,",
                                    "Jangerberries and ground bat bones",
                                    "Then the potion can be powered with magic",
                                    "And the ogre shaman can be destroyed",
                                ],
                            )
                            .await?;
                        }
                    }
                    8 => {
                        npcsay(cx, Some(player), Some(n), &["Hello again", "Did the potion work ?"]).await?;
                        say(cx, Some(player), Some(n), &["I am still working to rid us of these shaman..."]).await?;
                        npcsay(cx, Some(player), Some(n), &["May you have sucess in your task"]).await?;
                        let q_menu: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "I had another crystal but I lost it",
                                "I am looking for another crystal",
                                "I have found another crystal!",
                            ],
                        )
                        .await?;
                        if q_menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Oh really ?",
                                    "It's probably been dropped in the shaman cave",
                                    "Go and have a good search that area again",
                                ],
                            )
                            .await?;
                        } else if q_menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I am sure the cave holds the final one",
                                    "Look for the source of the shaman power...",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Okay I will go and have a look"]).await?;
                        } else if q_menu == 2 {
                            npcsay(cx, Some(player), Some(n), &["Good, let's have it here..."]).await?;
                        }
                    }
                    9 => {
                        if !player.get_cache(cx)?.has_key(cx, Some("crystal_rock"))? {
                            npcsay(cx, Some(player), Some(n), &["Hello again", "Did the potion work ?"]).await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Indeed it did!",
                                    "I wiped out those ogre shaman!",
                                    "I am looking for another crystal",
                                ],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I am sure the cave holds the final one",
                                    "Look for the source of the shaman power...",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Okay I will go and have a look"]).await?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Well, how did it go ?", "Have you found any more crystals ?"],
                            )
                            .await?;
                            let r_menu: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &[
                                    "I did have the crystal but I lost it",
                                    "I can't find any more crystals yet...",
                                    "Yes, here it is",
                                ],
                            )
                            .await?;
                            //do not send over
                            if r_menu == 0 {
                                say(cx, Some(player), Some(n), &["I did have the crystal but I lost it"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Dissappointing, dissappointing...",
                                        "Well there's not much I can do...",
                                        "You had better go back and search the area again",
                                    ],
                                )
                                .await?;
                            } else if r_menu == 1 {
                                say(cx, Some(player), Some(n), &["I can't find any more crystals yet..."]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "The rock of the shaman is the key",
                                        "I understand their power is linked to it in some way",
                                        "You may need something heavy to crack this boulder...",
                                    ],
                                )
                                .await?;
                            } else if r_menu == 2 {
                                say(cx, Some(player), Some(n), &["Yes, here it is!"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Wonderful!", "Show it to me so I can confirm it's the real thing..."],
                                )
                                .await?;
                            }
                        }
                    }
                    10 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["The system is not activated yet", "Throw the switch to start it..."],
                        )
                        .await?;
                    }
                    _ => {}
                }
            }
            match c_id {
                WatchTowerWizard::SEARCHINGTHECAVES => {
                    npcsay(cx, Some(player), Some(n), &["It's no good searching the caves", "Well, not yet anyway"])
                        .await?;
                    say(cx, Some(player), Some(n), &["Why not ?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "They are deep and complex",
                            "The only way you will navigate the caves is to have a map or something",
                            "It may be that the ogres have one",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["And how do you know that ?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Well... I don't"]).await?;
                    let m2: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["So what do I do ?", "I wont bother then"],
                    )
                    .await?;
                    //do not send over
                    if m2 == 0 {
                        say(cx, Some(player), Some(n), &["So what do I do ?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "You need to be fearless",
                                "And gain entrance to Gu'Tanoth the city of ogres",
                                "And find out how to navigate the caves",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["That sounds scary"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Ogres are nasty creatures yes",
                                "Only a strong warrior, and a clever one at that",
                                "Can get the better of the ogres...",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["What do I need to do to get into the city"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well the guards need to be dealt with",
                                "You could start by checking out the ogre settlements around here",
                                "Tribal ogres often hate their neighbours...",
                            ],
                        )
                        .await?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 2)?;
                    } else if m2 == 1 {
                        say(cx, Some(player), Some(n), &["I won't bother then"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Won't bother, won't bother ?", "...Perhaps this quest is too hard for you"],
                        )
                        .await?;
                        player.message(cx, Some("The wizard walks away"))?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub async fn ogre_spawn_and_attack(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        addnpc(cx, player.get_world(cx)?, NpcId::OGRE_GENERAL.id(), player.get_x(cx)?, player.get_y(cx)?, 60000 * 3)?;
        delay(cx, 3).await?;
        let ogre: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::OGRE_GENERAL.id(), 4)?;
        if ogre.is_some() {
            nn(&ogre)?.start_combat(cx, Some(player.into()))?;
        }
        Ok(())
    }
}
impl QuestInterface for WatchTowerDialogues {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::WATCHTOWER);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Watchtower (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.watchtower.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            //NOT USED NO NEED.
        })
    }
}
impl TalkNpcTrigger for WatchTowerDialogues {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(n.get_id(cx)?),
            &[
                Obj::from(NpcId::WATCHTOWER_WIZARD.id()),
                Obj::from(NpcId::GREW.id()),
                Obj::from(NpcId::OG.id()),
                Obj::from(NpcId::TOBAN.id()),
                Obj::from(NpcId::OGRE_CITIZEN.id()),
                Obj::from(NpcId::OGRE_TRADER_FOOD.id()),
                Obj::from(NpcId::OGRE_GUARD_CAVE_ENTRANCE.id()),
                Obj::from(NpcId::OGRE_TRADER_ROCKCAKE.id()),
                Obj::from(NpcId::CITY_GUARD.id()),
                Obj::from(NpcId::SKAVID_FINALQUIZ.id()),
                Obj::from(NpcId::SKAVID_IG.id()),
                Obj::from(NpcId::SKAVID_AR.id()),
                Obj::from(NpcId::SKAVID_CUR.id()),
                Obj::from(NpcId::SKAVID_NOD.id()),
                Obj::from(NpcId::SKAVID_INITIAL.id()),
            ],
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::SKAVID_FINALQUIZ.id() {
                if player.get_cache(cx)?.has_key(cx, Some("skavid_completed_language"))?
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == (-1))
                {
                    npcsay(cx, Some(player), Some(n), &["What, you gots the crystal..."]).await?;
                    let last_menu: i32 = multi(cx, player, Some(n), &["But I've lost it!", "Oh okay then"]).await?;
                    if last_menu == 0 {
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::POWERING_CRYSTAL2.id(), None)?
                            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                                == (-1))
                        {
                            npcsay(cx, Some(player), Some(n), &["I have no more for you!"]).await?;
                        } else {
                            npcsay(cx, Some(player), Some(n), &["All right, take this one then..."]).await?;
                            player.message(cx, Some("The skavid gives you a crystal"))?;
                            give(cx, Some(player), ItemId::POWERING_CRYSTAL2.id(), 1)?;
                        }
                    } else if last_menu == 1 {
                        npcsay(cx, Some(player), Some(n), &["I'll be on my way then"]).await?;
                    }
                } else if ((player.get_cache(cx)?.has_key(cx, Some("language_cur"))?
                    && player.get_cache(cx)?.has_key(cx, Some("language_ar"))?)
                    && player.get_cache(cx)?.has_key(cx, Some("language_ig"))?)
                    && player.get_cache(cx)?.has_key(cx, Some("language_nod"))?
                {
                    let say_chat: Arr<String> = arr![
                        "Cur tanath...".to_string(),
                        "Ar cur...".to_string(),
                        "Bidith Ig...".to_string(),
                        "Gor nod...".to_string(),
                    ];
                    let randomize_chat: i32 = data_conversions::random(cx, 0, say_chat.len() - 1)?;
                    npcsay(cx, Some(player), Some(n), &[Some(say_chat.get(randomize_chat)?)]).await?;
                    let menu: i32 = multi(cx, player, Some(n), &["Cur", "Ar", "Bidith", "Tanath", "Gor"]).await?;
                    let mut correct_answer: bool = false;
                    if menu == 0 {
                        if randomize_chat == 2 {
                            correct_answer = true;
                        }
                    } else if menu == 2 {
                        if randomize_chat == 0 {
                            correct_answer = true;
                        }
                    } else if menu == 3 {
                        if randomize_chat == 3 {
                            correct_answer = true;
                        }
                    } else if menu == 4 {
                        if randomize_chat == 1 {
                            correct_answer = true;
                        }
                    }
                    if menu != (-1) {
                        if correct_answer {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Heh-heh! So you speak a little skavid eh?",
                                    "I'm impressed, here take this prize...",
                                ],
                            )
                            .await?;
                            player.message(cx, Some("The skavid gives you a large crystal"))?;
                            give(cx, Some(player), ItemId::POWERING_CRYSTAL2.id(), 1)?;
                            if ((player.get_cache(cx)?.has_key(cx, Some("language_cur"))?
                                && player.get_cache(cx)?.has_key(cx, Some("language_ar"))?)
                                && player.get_cache(cx)?.has_key(cx, Some("language_ig"))?)
                                && player.get_cache(cx)?.has_key(cx, Some("language_nod"))?
                            {
                                player.get_cache(cx)?.remove(cx, Some("language_cur"))?;
                                player.get_cache(cx)?.remove(cx, Some("language_ar"))?;
                                player.get_cache(cx)?.remove(cx, Some("language_ig"))?;
                                player.get_cache(cx)?.remove(cx, Some("language_nod"))?;
                                player.get_cache(cx)?.remove(cx, Some("skavid_started_language"))?;
                                player.get_cache(cx)?.store(cx, Some("skavid_completed_language"), true)?;
                            }
                        } else if menu == 1 {
                            npcsay(cx, Some(player), Some(n), &["Grrr!"]).await?;
                            player.message(cx, Some("It seems your response has upset the skavid"))?;
                        } else {
                            npcsay(cx, Some(player), Some(n), &["???"]).await?;
                            player.message(cx, Some("The response was wrong"))?;
                        }
                    }
                } else {
                    npcsay(cx, Some(player), Some(n), &["Tanath Gor Ar Bidith ?"]).await?;
                    say(cx, Some(player), Some(n), &["???"]).await?;
                    player.message(cx, Some("You cannot communicate with the skavid"))?;
                    player.message(cx, Some("It seems you haven't learned enough of thier language yet..."))?;
                }
            } else if in_array_object_objects(
                cx,
                Obj::from(n.get_id(cx)?),
                &[
                    Obj::from(NpcId::SKAVID_IG.id()),
                    Obj::from(NpcId::SKAVID_AR.id()),
                    Obj::from(NpcId::SKAVID_CUR.id()),
                    Obj::from(NpcId::SKAVID_NOD.id()),
                ],
            )? {
                // replays not showing what happens immediately afte completing language but very likely them saying Ar cur! up to and incl. after quest
                if n.get_id(cx)? == NpcId::SKAVID_IG.id() {
                    if player.get_cache(cx)?.has_key(cx, Some("skavid_completed_language"))?
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                            == (-1))
                    {
                        npcsay(cx, Some(player), Some(n), &["Ar cur!"]).await?;
                        player.message(cx, Some("You have already learned the skavid language"))?;
                        return Ok(());
                    } else if player.get_cache(cx)?.has_key(cx, Some("language_ig"))? {
                        npcsay(cx, Some(player), Some(n), &["Bidith Ig..."]).await?;
                        player.message(cx, Some("You have already talked to this skavid"))?;
                        return Ok(());
                    }
                    npcsay(cx, Some(player), Some(n), &["Cur bidith..."]).await?;
                } else if n.get_id(cx)? == NpcId::SKAVID_AR.id() {
                    if player.get_cache(cx)?.has_key(cx, Some("skavid_completed_language"))?
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                            == (-1))
                    {
                        npcsay(cx, Some(player), Some(n), &["Ar cur!"]).await?;
                        player.message(cx, Some("You have already learned the skavid language"))?;
                        return Ok(());
                    } else if player.get_cache(cx)?.has_key(cx, Some("language_ar"))? {
                        npcsay(cx, Some(player), Some(n), &["Ar cur..."]).await?;
                        player.message(cx, Some("You have already talked to this skavid"))?;
                        return Ok(());
                    }
                    npcsay(cx, Some(player), Some(n), &["Gor cur..."]).await?;
                } else if n.get_id(cx)? == NpcId::SKAVID_CUR.id() {
                    if player.get_cache(cx)?.has_key(cx, Some("skavid_completed_language"))?
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                            == (-1))
                    {
                        npcsay(cx, Some(player), Some(n), &["Ar cur!"]).await?;
                        player.message(cx, Some("You have already learned the skavid language"))?;
                        return Ok(());
                    } else if player.get_cache(cx)?.has_key(cx, Some("language_cur"))? {
                        npcsay(cx, Some(player), Some(n), &["Cur tanath..."]).await?;
                        player.message(cx, Some("You have already talked to this skavid"))?;
                        return Ok(());
                    }
                    npcsay(cx, Some(player), Some(n), &["Bidith tanath..."]).await?;
                } else if n.get_id(cx)? == NpcId::SKAVID_NOD.id() {
                    if player.get_cache(cx)?.has_key(cx, Some("skavid_completed_language"))?
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                            == (-1))
                    {
                        npcsay(cx, Some(player), Some(n), &["Ar cur!"]).await?;
                        player.message(cx, Some("You have already learned the skavid language"))?;
                        return Ok(());
                    } else if player.get_cache(cx)?.has_key(cx, Some("language_nod"))? {
                        npcsay(cx, Some(player), Some(n), &["Gor nod..."]).await?;
                        player.message(cx, Some("You have already talked to this skavid"))?;
                        return Ok(());
                    }
                    npcsay(cx, Some(player), Some(n), &["Tanath gor..."]).await?;
                }
                if player.get_cache(cx)?.has_key(cx, Some("skavid_started_language"))? {
                    player.message(cx, Some("The skavid is trying to communicate..."))?;
                    let mut correct_word: bool = false;
                    let learn_menu: i32 = multi(cx, player, Some(n), &["Cur", "Ar", "Ig", "Nod", "Gor"]).await?;
                    if learn_menu == 0 {
                        if n.get_id(cx)? == NpcId::SKAVID_CUR.id() {
                            npcsay(cx, Some(player), Some(n), &["Cur", "Cur tanath"]).await?;
                            player.get_cache(cx)?.store(cx, Some("language_cur"), true)?;
                            correct_word = true;
                        }
                    } else if learn_menu == 1 {
                        if n.get_id(cx)? == NpcId::SKAVID_AR.id() {
                            npcsay(cx, Some(player), Some(n), &["Ar", "Ar cur"]).await?;
                            player.get_cache(cx)?.store(cx, Some("language_ar"), true)?;
                            correct_word = true;
                        }
                    } else if learn_menu == 2 {
                        if n.get_id(cx)? == NpcId::SKAVID_IG.id() {
                            npcsay(cx, Some(player), Some(n), &["Ig", "Bidith Ig"]).await?;
                            player.get_cache(cx)?.store(cx, Some("language_ig"), true)?;
                            correct_word = true;
                        }
                    } else if learn_menu == 3 {
                        if n.get_id(cx)? == NpcId::SKAVID_NOD.id() {
                            npcsay(cx, Some(player), Some(n), &["Nod", "Gor nod"]).await?;
                            player.get_cache(cx)?.store(cx, Some("language_nod"), true)?;
                            correct_word = true;
                        }
                    }
                    if learn_menu != (-1) {
                        if correct_word {
                            player.message(cx, Some("It seems the skavid understood you"))?;
                        } else {
                            npcsay(cx, Some(player), Some(n), &["???"]).await?;
                            mes(cx, &["It seems that was the wrong reply"])?;
                            delay(cx, 3).await?;
                        }
                    }
                } else {
                    say(cx, Some(player), Some(n), &["???"]).await?;
                    player.message(cx, Some("The skavid is trying to communicate..."))?;
                    player.message(cx, Some("You don't know any skavid words yet!"))?;
                }
            } else if n.get_id(cx)? == NpcId::SKAVID_INITIAL.id() {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == (-1) {
                    npcsay(cx, Some(player), Some(n), &["Ah master...", "You did well to master our language..."])
                        .await?;
                    return Ok(());
                }
                if (((player.get_cache(cx)?.has_key(cx, Some("language_cur"))?
                    && player.get_cache(cx)?.has_key(cx, Some("language_ar"))?)
                    && player.get_cache(cx)?.has_key(cx, Some("language_ig"))?)
                    && player.get_cache(cx)?.has_key(cx, Some("language_nod"))?)
                    || player.get_cache(cx)?.has_key(cx, Some("skavid_completed_language"))?
                {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Master, my kinsmen tell me you have learned skavid",
                            "You should speak to the mad ones in their cave...",
                        ],
                    )
                    .await?;
                    return Ok(());
                } else if player.get_cache(cx)?.has_key(cx, Some("skavid_started_language"))? {
                    npcsay(cx, Some(player), Some(n), &["Master, how are you doing learning our language ?"]).await?;
                    say(cx, Some(player), Some(n), &["I am studying the speech of your kind..."]).await?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["Tanath cur, tanath cur"]).await?;
                    say(cx, Some(player), Some(n), &["???"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Don't hurt me, don't hurt me!"]).await?;
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &["Stop moaning creature", "I know about you skavids", "You serve those monsters the ogres"],
                    )
                    .await?;
                    npcsay(cx, Some(player), Some(n), &["Please dont touch me!"]).await?;
                    say(cx, Some(player), Some(n), &["You have something that belongs to me..."]).await?;
                    npcsay(cx, Some(player), Some(n), &["I don't have anything, please believe me!"]).await?;
                    say(cx, Some(player), Some(n), &["Somehow I find your words hard to believe"]).await?;
                    npcsay(cx, Some(player), Some(n), &["I'm begging your kindness, I don't have it!"]).await?;
                    let menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["I don't believe you hand it over!", "Okay okay i'm not going to hurt you"],
                    )
                    .await?;
                    //do not send over
                    if menu == 0 {
                        say(cx, Some(player), Some(n), &["I don't believe you, hand it over!"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Ahhhhh, help!"]).await?;
                        player.message(cx, Some("The skavid runs away..."))?;
                        delnpc(cx, Some(n), true)?;
                        say(cx, Some(player), Some(n), &["Oh great...I've scared it off!"]).await?;
                    } else if menu == 1 {
                        say(cx, Some(player), Some(n), &["Okay, okay i'm not going to hurt you"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                Some(player.get_text(cx, "WatchTowerSkavidThankYouKindHuman")?),
                                Some("I'll tells you where that things you wants is...".to_string()),
                                Some("The mad skavids have it in their cave in the city".to_string()),
                                Some("You will have to learn skavid".to_string()),
                                Some("Otherwise they will not talks to you".to_string()),
                                Some("Make sure you remembers all that you hear".to_string()),
                                Some("Let me tells you the most common skavid words...".to_string()),
                                Some("Ar".to_string()),
                                Some("Nod".to_string()),
                                Some("Gor".to_string()),
                                Some("Ig".to_string()),
                                Some("Cur".to_string()),
                                Some("That will gets you started...".to_string()),
                            ],
                        )
                        .await?;
                        player.get_cache(cx)?.store(cx, Some("skavid_started_language"), true)?;
                        player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER, 5)?;
                    }
                }
            } else if n.get_id(cx)? == NpcId::WATCHTOWER_WIZARD.id() {
                self.watchtower_wizard_dialogue(cx, player, n, -1).await?;
            } else if n.get_id(cx)? == NpcId::OGRE_CITIZEN.id() {
                npcsay(cx, Some(player), Some(n), &["Uh ? what are you doing here ?"]).await?;
            } else if n.get_id(cx)? == NpcId::OGRE_TRADER_FOOD.id() {
                npcsay(cx, Some(player), Some(n), &["Grrr, little animal.. I shall destroy you!"]).await?;
                n.start_combat(cx, Some(player.into()))?;
            } else if n.get_id(cx)? == NpcId::OGRE_GUARD_CAVE_ENTRANCE.id() {
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? >= 0)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? < 5)
                {
                    npcsay(cx, Some(player), Some(n), &["Stop bothering me minion!"]).await?;
                } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? != (-1) {
                    npcsay(cx, Some(player), Some(n), &["What do you want ?"]).await?;
                    let menu: i32 =
                        multi(cx, player, Some(n), &["I want to go in there", "I want to rid the world of ogres"])
                            .await?;
                    if menu == 0 {
                        npcsay(cx, Some(player), Some(n), &["Oh you do, do you ?", "How about no ?"]).await?;
                        n.start_combat(cx, Some(player.into()))?;
                    } else if menu == 1 {
                        npcsay(cx, Some(player), Some(n), &["You dare mock me creature!!!"]).await?;
                        n.start_combat(cx, Some(player.into()))?;
                    }
                } else {
                    player.message(cx, Some("The guard is occupied at the moment"))?;
                }
            } else if n.get_id(cx)? == NpcId::OGRE_TRADER_ROCKCAKE.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Arr, small thing wants my food does it ?", "I'll teach you to deal with ogres!"],
                )
                .await?;
                n.start_combat(cx, Some(player.into()))?;
            } else if n.get_id(cx)? == NpcId::CITY_GUARD.id() {
                if player.get_cache(cx)?.has_key(cx, Some("city_guard_riddle"))?
                    && player.get_cache(cx)?.get_boolean(cx, Some("city_guard_riddle"))?
                {
                    npcsay(cx, Some(player), Some(n), &["What is it ?"]).await?;
                    let menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["Do you have any other riddles for me ?", "I have lost the map you gave me"],
                    )
                    .await?;
                    if menu == 0 {
                        npcsay(cx, Some(player), Some(n), &["Yes, what looks good on a plate with salad ?"]).await?;
                        let sub_menu: i32 = multi(cx, player, Some(n), &["I don't know...", "A nice pizza ?"]).await?;
                        if sub_menu == 0 {
                            npcsay(cx, Some(player), Some(n), &["You!!!", "Now go and bother me no more..."]).await?;
                        } else if sub_menu == 1 {
                            npcsay(cx, Some(player), Some(n), &["Grr.. think you are a comedian eh ?", "Get lost!"])
                                .await?;
                        }
                    } else if menu == 1 {
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SKAVID_MAP.id(), Some(false))? {
                            npcsay(cx, Some(player), Some(n), &["Are you blind ? what is that you are carrying ?"])
                                .await?;
                            say(cx, Some(player), Some(n), &["Oh, that map...."]).await?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["What's the point ? take this copy and bother me no more!"],
                            )
                            .await?;
                            give(cx, Some(player), ItemId::SKAVID_MAP.id(), 1)?;
                        }
                    }
                } else {
                    npcsay(cx, Some(player), Some(n), &["Grrrr, what business have you here ?"]).await?;
                    say(cx, Some(player), Some(n), &["I am on an errand..."]).await?;
                    npcsay(cx, Some(player), Some(n), &["So what do you want with me ?"]).await?;
                    let menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["I am an ogre killer come to destroy you!", "I seek passage into the skavid caves"],
                    )
                    .await?;
                    if menu == 0 {
                        npcsay(cx, Some(player), Some(n), &["I would like to see you try!"]).await?;
                        n.start_combat(cx, Some(player.into()))?;
                    } else if menu == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Is that so...",
                                "You humour me small thing, answer this riddle and I will help you...",
                                "I want you to bring me an item",
                                "I will give you all the letters of this item, you work out what it is...",
                                "My first is in days, but not in years",
                                "My second is in evil, and also in tears",
                                "My third is in all, but not in none",
                                "My fourth is in hot, but not in sun",
                                "My fifth is in heaven, and also in hate",
                                "My sixth is in fearing, but not in fate",
                                "My seventh is in plush, but not in place",
                                "My eighth is in nine, but not in eight",
                                "My last is in earth, and also in in great",
                                "My whole is an object, that magic will make",
                                "It brings wrack and ruin to all in it's wake...",
                                "Now how long I wonder, will this riddle take ?",
                            ],
                        )
                        .await?;
                        // player got the riddle
                        player.get_cache(cx)?.store(cx, Some("city_guard_riddle"), false)?;
                    }
                }
            } else if n.get_id(cx)? == NpcId::GREW.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    -1 => {
                        if (nn(&config(cx)?)?.want_combat_odyssey(cx)?
                            && (CombatOdyssey::get_current_tier(cx, player)? == 2))
                            && CombatOdyssey::is_tier_completed(cx, player)?
                        {
                            if CombatOdyssey::biggum_missing(cx).await? {
                                return Ok(());
                            }
                            let new_tier: i32 = 3;
                            CombatOdyssey::assign_new_tier(cx, player, new_tier)?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "So the morsel returns",
                                    "The sorceror asked me to give you this if you made it this far",
                                ],
                            )
                            .await?;
                            CombatOdyssey::give_rewards(cx, player, n).await?;
                            npcsay(cx, Some(player), Some(n), &["The morsel is meant to kill these things"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &nn(&nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?.get_tier(cx, new_tier)?)?
                                    .get_tasks_and_counts(cx)?
                                    .to_vec(),
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "If the morsel manages this without being eaten",
                                    "then the morsel should see the dark mage in the city north",
                                ],
                            )
                            .await?;
                            return Ok(());
                        }
                        player.message(cx, Some("The ogre is not interested in you anymore"))?;
                    }
                    0 | 1 => {
                        player.message(cx, Some("The ogre has nothing to say at the moment..."))?;
                    }
                    2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 => {
                        if player.get_cache(cx)?.has_key(cx, Some("ogre_relic_part_2"))? {
                            npcsay(cx, Some(player), Some(n), &["What are you doing here morsel ?"]).await?;
                            let menu: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &[
                                    "Can I do anything else for you ?",
                                    "I've lost the relic part you gave me",
                                    "I've lost the crystal you gave me",
                                ],
                            )
                            .await?;
                            if menu == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["I have nothing left for you but the cooking pot!"],
                                )
                                .await?;
                            } else if menu == 1 {
                                if !player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::OGRE_RELIC_PART_BASE.id(),
                                    None,
                                )? {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Stupid morsel, I have another",
                                            "Take it and go now before I lose my temper",
                                        ],
                                    )
                                    .await?;
                                    give(cx, Some(player), ItemId::OGRE_RELIC_PART_BASE.id(), 1)?;
                                } else {
                                    npcsay(cx, Some(player), Some(n), &["You lie to me morsel!"]).await?;
                                }
                            } else if menu == 2 {
                                if !player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::POWERING_CRYSTAL1.id(),
                                    None,
                                )? {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "I suppose you want another ?",
                                            "I suppose just this once I could give you my copy...",
                                        ],
                                    )
                                    .await?;
                                    give(cx, Some(player), ItemId::POWERING_CRYSTAL1.id(), 1)?;
                                } else {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["How dare you lie to me Morsel!", "I will finish you now!"],
                                    )
                                    .await?;
                                }
                            }
                        } else {
                            if player.get_cache(cx)?.has_key(cx, Some("ogre_grew"))? {
                                self.tooth_dialogue(cx, player, n).await?;
                            } else {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["What do you want tiny morsel ?", "You would look good on my plate"],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["I want to enter the city of ogres"]).await?;
                                npcsay(cx, Some(player), Some(n), &["Perhaps I should eat you instead ?"]).await?;
                                let menu: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &["Don't eat me, I can help you", "You will have to kill me first"],
                                )
                                .await?;
                                if menu == 0 {
                                    npcsay(cx, Some(player), Some(n), &["What can a morsel like you do for me ?"])
                                        .await?;
                                    say(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["I am a mighty adventurer", "Slayer of monsters and user of magic powers"],
                                    )
                                    .await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Well well, perhaps the morsel can help after all...",
                                            "If you think you're tough",
                                            "Find Gorad my enemy in the south east settlement",
                                            "And knock one of his teeth out!",
                                            "Heheheheh!",
                                        ],
                                    )
                                    .await?;
                                    player.get_cache(cx)?.store(cx, Some("ogre_grew"), true)?;
                                } else if menu == 1 {
                                    npcsay(cx, Some(player), Some(n), &["That can be arranged - guards!!"]).await?;
                                    self.ogre_spawn_and_attack(cx, player, n).await?;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::OG.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    -1 => {
                        player.message(cx, Some("The ogre is not interested in you anymore"))?;
                    }
                    0 | 1 => {
                        player.message(cx, Some("He's busy, try him later"))?;
                    }
                    2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 => {
                        if player.get_cache(cx)?.has_key(cx, Some("ogre_relic_part_3"))? {
                            npcsay(cx, Some(player), Some(n), &["It's the little rat again"]).await?;
                            let menu: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["Do you have any other tasks for me ?", "I have lost the relic part you gave me"],
                            )
                            .await?;
                            if menu == 0 {
                                npcsay(cx, Some(player), Some(n), &["No, I have no more tasks for you, now go away"])
                                    .await?;
                            } else if menu == 1 {
                                if !player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::OGRE_RELIC_PART_HEAD.id(),
                                    None,
                                )? {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["Grrr, why do I bother ?", "It's a good job I have another part!"],
                                    )
                                    .await?;
                                    give(cx, Some(player), ItemId::OGRE_RELIC_PART_HEAD.id(), 1)?;
                                } else {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["Are you blind! I can see you have it even from here!"],
                                    )
                                    .await?;
                                }
                            }
                        } else {
                            if player.get_cache(cx)?.has_key(cx, Some("ogre_og"))? {
                                self.stolen_gold_dialogue(cx, player, n).await?;
                            } else {
                                npcsay(cx, Some(player), Some(n), &["Why are you here little rat ?"]).await?;
                                let menu: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &["I seek entrance to the city of ogres", "I have come to kill you"],
                                )
                                .await?;
                                if menu == 0 {
                                    npcsay(cx, Some(player), Some(n), &["You have no business there!", "Just a minute...maybe if you did something for me I might help you get in...", ]).await?;
                                    say(cx, Some(player), Some(n), &["What can I do to help an ogre ?"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "South East of here there is another settlement",
                                            "The name of the chieftan is Toban",
                                            "He stole some gold from me",
                                            "And I want it back!",
                                            "Here is a key to the chest it's in",
                                            "If you bring it here",
                                            "I may reward you...",
                                        ],
                                    )
                                    .await?;
                                    give(cx, Some(player), ItemId::KEY.id(), 1)?;
                                    player.get_cache(cx)?.store(cx, Some("ogre_og"), true)?;
                                } else if menu == 1 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["Kill me eh ?", "you shall be crushed like the vermin you are!", "Guards!!"],
                                    )
                                    .await?;
                                    self.ogre_spawn_and_attack(cx, player, n).await?;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::TOBAN.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    -1 => {
                        player.message(cx, Some("The ogre is not interested in you anymore"))?;
                    }
                    0 | 1 => {
                        player.message(cx, Some("He is busy at the moment..."))?;
                    }
                    2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 => {
                        if player.get_cache(cx)?.has_key(cx, Some("ogre_relic_part_1"))? {
                            npcsay(cx, Some(player), Some(n), &["The small thing returns, what do you want now ?"])
                                .await?;
                            let sub_menu: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["I seek another task", "I can't find the relic part you gave me"],
                            )
                            .await?;
                            if sub_menu == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Have you arrived for dinner ?", "Ha ha ha! begone small thing!"],
                                )
                                .await?;
                            } else if sub_menu == 1 {
                                if !player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::OGRE_RELIC_PART_BODY.id(),
                                    None,
                                )? {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["Small thing, how could you be so careless ?", "Here, take this one"],
                                    )
                                    .await?;
                                    give(cx, Some(player), ItemId::OGRE_RELIC_PART_BODY.id(), 1)?;
                                } else {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Small thing, you lie to me!",
                                            "I always says that small things are big trouble...",
                                        ],
                                    )
                                    .await?;
                                }
                            }
                        } else {
                            if player.get_cache(cx)?.has_key(cx, Some("ogre_toban"))? {
                                self.dragon_bone_dialogue(cx, player, n).await?;
                            } else {
                                npcsay(cx, Some(player), Some(n), &["What do you want small thing ?"]).await?;
                                let menu: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &["I seek entrance to the city of ogres", "Die creature"],
                                )
                                .await?;
                                if menu == 0 {
                                    npcsay(cx, Some(player), Some(n), &["Ha ha ha! you'll never get in there"]).await?;
                                    say(cx, Some(player), Some(n), &["I fear not for that city"]).await?;
                                    npcsay(cx, Some(player), Some(n), &["Bold words for a thing so small"]).await?;
                                    let sub_menu: i32 = multi(
                                        cx,
                                        player,
                                        Some(n),
                                        &["I could do something for you...", "Die creature"],
                                    )
                                    .await?;
                                    if sub_menu == 0 {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "Ha ha ha! this creature thinks it can help me!",
                                                "I would eat you now, but for your puny size",
                                                "Prove to me your might",
                                                "Bring me the bones of a dragon to chew on",
                                                "And I may spare you from a painful death",
                                            ],
                                        )
                                        .await?;
                                        player.get_cache(cx)?.store(cx, Some("ogre_toban"), true)?;
                                    } else if sub_menu == 1 {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &["Ha ha ha! it thinks it's a match for toban does it ?"],
                                        )
                                        .await?;
                                        n.start_combat(cx, Some(player.into()))?;
                                    }
                                } else if menu == 1 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["Ha ha ha! it thinks it's a match for toban does it ?"],
                                    )
                                    .await?;
                                    n.start_combat(cx, Some(player.into()))?;
                                }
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
impl UseNpcTrigger for WatchTowerDialogues {
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (npc.get_id(cx)? == NpcId::WATCHTOWER_WIZARD.id())
                && (item.get_catalog_id(cx)? == ItemId::FINGERNAILS.id())
            {
                self.finger_nails_dialogue(cx, player, npc).await?;
            } else if (npc.get_id(cx)? == NpcId::OG.id()) && (item.get_catalog_id(cx)? == ItemId::STOLEN_GOLD.id()) {
                if player.get_cache(cx)?.has_key(cx, Some("ogre_og"))?
                    || player.get_cache(cx)?.has_key(cx, Some("ogre_relic_part_3"))?
                {
                    self.stolen_gold_dialogue(cx, player, npc).await?;
                } else {
                    // needs checking
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            } else if (npc.get_id(cx)? == NpcId::GREW.id()) && (item.get_catalog_id(cx)? == ItemId::OGRE_TOOTH.id()) {
                if player.get_cache(cx)?.has_key(cx, Some("ogre_relic_part_2"))? {
                    say(cx, Some(player), None, &["I am not sure giving him another tooth will have any purpose"])
                        .await?;
                } else if player.get_cache(cx)?.has_key(cx, Some("ogre_grew"))? {
                    self.tooth_dialogue(cx, player, npc).await?;
                } else {
                    // needs checking
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            } else if (npc.get_id(cx)? == NpcId::TOBAN.id()) && (item.get_catalog_id(cx)? == ItemId::DRAGON_BONES.id())
            {
                if player.get_cache(cx)?.has_key(cx, Some("ogre_toban"))?
                    || player.get_cache(cx)?.has_key(cx, Some("ogre_relic_part_1"))?
                {
                    self.dragon_bone_dialogue(cx, player, npc).await?;
                } else {
                    // needs checking
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            }
            Ok(())
        })
    }
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((!item.get_noted(cx)?)
            && (((((npc.get_id(cx)? == NpcId::WATCHTOWER_WIZARD.id())
                && (item.get_catalog_id(cx)? == ItemId::FINGERNAILS.id()))
                || ((npc.get_id(cx)? == NpcId::OG.id()) && (item.get_catalog_id(cx)? == ItemId::STOLEN_GOLD.id())))
                || ((npc.get_id(cx)? == NpcId::GREW.id()) && (item.get_catalog_id(cx)? == ItemId::OGRE_TOOTH.id())))
                || ((npc.get_id(cx)? == NpcId::TOBAN.id())
                    && (item.get_catalog_id(cx)? == ItemId::DRAGON_BONES.id()))));
    }
}
/*
 * REMEMBER:
 * Ogre Og = Want coins.
 * Ogre Grew = Want Tooth.
 * **/
pub struct WatchTowerWizard {
    me: Weak<WatchTowerWizard>,
}
impl WatchTowerWizard {
    pub const SEARCHINGTHECAVES: i32 = 0;
    pub fn new(cx: &Cx) -> Result<Rc<WatchTowerWizard>> {
        Ok(Rc::new_cyclic(|me| WatchTowerWizard { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WatchTowerWizard> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
