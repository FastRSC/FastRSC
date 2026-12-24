// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/npcs/LegendsQuestEchnedZekin.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc_i32_i32_i32_i32_player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::mes_npc_strs;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LegendsQuestEchnedZekin {
    me: Weak<LegendsQuestEchnedZekin>,
}
impl LegendsQuestEchnedZekin {
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestEchnedZekin>> {
        Ok(Rc::new_cyclic(|me| LegendsQuestEchnedZekin { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestEchnedZekin> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn holy_force_spell(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        //not sure if this line is correct
        //message(player, n, config().GAME_TICK * 2, "You quickly grab the Holy Force Spell and cast it at the Demon.");
        mes(cx, &["You thrust the Holy Force spell in front of the spirit."])?;
        delay(cx, 3).await?;
        mes_npc_strs(cx, n, &["A bright, holy light streams out from the paper spell."])?;
        delay(cx, 2).await?;
        if player.get_cache(cx)?.has_key(cx, Some("already_cast_holy_spell"))? {
            npcsay(cx, Some(player), n, &["Argghhhhh...not again....!"]).await?;
        } else {
            npcsay(cx, Some(player), n, &["Argghhhhh...noooooo!"]).await?;
            player.get_cache(cx)?.store(cx, Some("already_cast_holy_spell"), true)?;
        }
        Ok(())
    }
    pub async fn nezi_attack(&self, cx: &Cx, player: Player, n: Option<Npc>, use_holy_spell: bool) -> Result<()> {
        if player.get_cache(cx)?.has_key(cx, Some("ran_from_2nd_nezi"))? {
            npcsay(cx, Some(player), n, &["You have returned and I am ready for you..."]).await?;
        }
        npcsay(cx, Some(player), n, &["I will now reveal myself and spell out your doom."]).await?;
        let former_npc_x: i32 = nn(&n)?.get_x(cx)?;
        let former_npc_y: i32 = nn(&n)?.get_y(cx)?;
        if n.is_some() {
            nn(&n)?.remove(cx)?;
        }
        let second_nezikchened: Option<Npc> = addnpc_i32_i32_i32_i32_player(
            cx,
            NpcId::NEZIKCHENED.id(),
            former_npc_x,
            former_npc_y,
            TimeUnit::SECONDS.to_millis(cx, 500)? as i32,
            player,
        )?;
        if second_nezikchened.is_some() {
            if use_holy_spell {
                self.holy_force_spell(cx, player, second_nezikchened).await?;
                mes_npc_strs(cx, second_nezikchened, &["The spirit lets out an unearthly, blood curdling scream..."])?;
                delay(cx, 2).await?;
                mes_npc_strs(cx, second_nezikchened, &["The spell seems to weaken the Demon."])?;
                delay_none(cx).await?;
                nn(&second_nezikchened)?.get_skills(cx)?.set_level(
                    cx,
                    skill::defense(cx)?.id(cx)?,
                    nn(&second_nezikchened)?.get_skills(cx)?.get_level(cx, skill::defense(cx)?.id(cx)?)? - 5,
                )?;
            }
            nn(&second_nezikchened)?.start_combat(cx, Some(player.into()))?;
            if use_holy_spell {
                let new_pray: i32 =
                    ((player.get_skills(cx)?.get_level(cx, skill::prayer(cx)?.id(cx)?)? as f64) / 2.0).ceil() as i32;
                if (player.get_skills(cx)?.get_level(cx, skill::prayer(cx)?.id(cx)?)? - new_pray) < 30 {
                    mes(cx, &["A sense of fear comes over you "])?;
                    delay(cx, 2).await?;
                    mes(cx, &["You feel a sense of loss..."])?;
                    delay(cx, 2).await?;
                } else {
                    mes(cx, &["An intense sense of fear comes over you "])?;
                    delay(cx, 2).await?;
                    mes(cx, &["You feel a great sense of loss..."])?;
                    delay(cx, 2).await?;
                }
                player.get_skills(cx)?.set_level(cx, skill::prayer(cx)?.id(cx)?, new_pray)?;
                delay(cx, 11).await?;
                mes(cx, &["The Demon takes out a dark dagger and throws it at you..."])?;
                delay(cx, 2).await?;
                if data_conversions::random(cx, 0, 1)? == 1 {
                    mes(cx, &["The dagger hits you with an agonising blow..."])?;
                    delay(cx, 2).await?;
                    player.damage(cx, 14)?;
                } else {
                    mes(cx, &["But you neatly manage to dodge the attack."])?;
                    delay_none(cx).await?;
                }
            } else {
                mes(cx, &["A terrible fear comes over you. "])?;
                delay(cx, 2).await?;
                mes(cx, &["You feel a terrible sense of loss..."])?;
                delay(cx, 2).await?;
                player.get_skills(cx)?.set_level(cx, skill::prayer(cx)?.id(cx)?, 0)?;
            }
        }
        Ok(())
    }
    pub async fn echned_dialogue(&self, cx: &Cx, player: Player, n: Option<Npc>, c_id: i32) -> Result<()> {
        if nn(&n)?.get_id(cx)? == NpcId::ECHNED_ZEKIN.id() {
            if c_id == (-1) {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? {
                    7 => {
                        /*
                         * HAS HOLY FORCE SPELL.
                         */
                        if player.get_cache(cx)?.has_key(cx, Some("gave_glowing_dagger"))? {
                            self.nezi_attack(
                                cx,
                                player,
                                n,
                                player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::HOLY_FORCE_SPELL.id(),
                                    Some(false),
                                )?,
                            )
                            .await?;
                            return Ok(());
                        }
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::HOLY_FORCE_SPELL.id(),
                            Some(false),
                        )? {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "Something seems different about you...",
                                    "Your sense of purpose seems not bent to my will...",
                                    "Give me the dagger that you used to slay Viyeldi or taste my wrath!",
                                ],
                            )
                            .await?;
                            let force_menu: i32 = multi(
                                cx,
                                player,
                                n,
                                &[
                                    "I don't have the dagger.",
                                    "I haven't slayed Viyeldi yet.",
                                    "I have something else in mind!",
                                    "I have to be going...",
                                ],
                            )
                            .await?;
                            if force_menu == 0 {
                                Box::pin(self.echned_dialogue(cx, player, n, Echned::I_DONT_HAVE_THE_DAGGER)).await?;
                            } else if force_menu == 1 {
                                Box::pin(self.echned_dialogue(cx, player, n, Echned::I_HAVE_NOT_SLAYED_VIYELDI_YET))
                                    .await?;
                            } else if force_menu == 2 {
                                Box::pin(self.echned_dialogue(cx, player, n, Echned::I_HAVE_SOMETHING_ELSE_IN_MIND))
                                    .await?;
                            } else if force_menu == 3 {
                                Box::pin(self.echned_dialogue(cx, player, n, Echned::I_HAVE_TO_BE_GOING)).await?;
                            }
                        } else {
                            /*
                             * HAS DARK GLOWING DAGGER - KILLED VIYELDI
                             */
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::GLOWING_DARK_DAGGER.id(),
                                Some(false),
                            )? && (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::HOLY_FORCE_SPELL.id(),
                                Some(false),
                            )?) {
                                npcsay(
                                    cx,
                                    Some(player),
                                    n,
                                    &[
                                        "Aha, I see you have completed your task. ",
                                        "I'll take that dagger from you now.",
                                    ],
                                )
                                .await?;
                                // The dagger may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::GLOWING_DARK_DAGGER.id())?))?
                                    == ((-1) as i64)
                                {
                                    return Ok(());
                                }
                                if !player.get_cache(cx)?.has_key(cx, Some("gave_glowing_dagger"))? {
                                    player.get_cache(cx)?.store(cx, Some("gave_glowing_dagger"), true)?;
                                }
                                mes_npc_strs(
                                    cx,
                                    n,
                                    &["The formless shape of Echned Zekin takes the dagger from you."],
                                )?;
                                delay(cx, 2).await?;
                                mes_npc_strs(
                                    cx,
                                    n,
                                    &["As a ghostly hand envelopes the dagger, something seems to move"],
                                )?;
                                delay(cx, 2).await?;
                                mes_npc_strs(cx, n, &["from the black weapon into the floating figure..."])?;
                                delay(cx, 2).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    n,
                                    &[
                                        "Aahhhhhhhhh! As I take the spirit of one departed,",
                                        "I will now reveal myself and spell out your doom.",
                                    ],
                                )
                                .await?;
                                mes_npc_strs(cx, n, &["A terrible fear comes over you. "])?;
                                delay(cx, 2).await?;
                                let former_npc_x: i32 = nn(&n)?.get_x(cx)?;
                                let former_npc_y: i32 = nn(&n)?.get_y(cx)?;
                                if n.is_some() {
                                    nn(&n)?.remove(cx)?;
                                }
                                let second_nezikchened: Option<Npc> = addnpc_i32_i32_i32_i32_player(
                                    cx,
                                    NpcId::NEZIKCHENED.id(),
                                    former_npc_x,
                                    former_npc_y,
                                    TimeUnit::SECONDS.to_millis(cx, 500)? as i32,
                                    player,
                                )?;
                                if second_nezikchened.is_some() {
                                    delay_none(cx).await?;
                                    nn(&second_nezikchened)?.start_combat(cx, Some(player.into()))?;
                                    player.message(cx, Some("You feel a terrible sense of loss..."))?;
                                    player.get_skills(cx)?.set_level(cx, skill::prayer(cx)?.id(cx)?, 0)?;
                                }
                            } else {
                                /*
                                 * HAS THE DARK DAGGER
                                 */
                                if (player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::DARK_DAGGER.id(),
                                    Some(false),
                                )? && (!player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::GLOWING_DARK_DAGGER.id(),
                                    Some(false),
                                )?)) && (!player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::HOLY_FORCE_SPELL.id(),
                                    Some(false),
                                )?) {
                                    mes(cx, &["The shapeless entity of Echned Zekin appears in front of you."])?;
                                    delay(cx, 3).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        n,
                                        &["Why do you return when your task is still incomplete?"],
                                    )
                                    .await?;
                                    mes(cx, &["There is an undercurrent of anger in his voice."])?;
                                    delay(cx, 3).await?;
                                    let menu: i32 = multi(
                                        cx,
                                        player,
                                        n,
                                        &[
                                            "Who am I supposed to kill again?",
                                            "Er I've had second thoughts.",
                                            "I have to be going...",
                                        ],
                                    )
                                    .await?;
                                    if menu == 0 {
                                        Box::pin(self.echned_dialogue(
                                            cx,
                                            player,
                                            n,
                                            Echned::WHO_AM_I_SUPPOSED_TO_KILL_AGAIN,
                                        ))
                                        .await?;
                                    } else if menu == 1 {
                                        Box::pin(self.echned_dialogue(
                                            cx,
                                            player,
                                            n,
                                            Echned::ER_IVE_HAD_SECOND_THOUGHTS,
                                        ))
                                        .await?;
                                    } else if menu == 2 {
                                        Box::pin(self.echned_dialogue(cx, player, n, Echned::I_HAVE_TO_BE_GOING))
                                            .await?;
                                    }
                                } else {
                                    /*
                                     * NO DARK DAGGER - Default dialogue.
                                     */
                                    mes_npc_strs(
                                        cx,
                                        n,
                                        &["In a rasping, barely audible voice you hear the entity speak."],
                                    )?;
                                    delay(cx, 2).await?;
                                    npcsay(cx, Some(player), n, &["Who disturbs the rocks of Zekin?"]).await?;
                                    mes_npc_strs(
                                        cx,
                                        n,
                                        &["There seems to be something slightly familiar about this presence."],
                                    )?;
                                    delay(cx, 2).await?;
                                    let menu: i32 = multi(cx, player, n, &["Er...me?", "Who's asking?"]).await?;
                                    if menu == 0 {
                                        npcsay(cx, Some(player), n, &["So, you desire the water that flows here?"])
                                            .await?;
                                        let opt1: i32 = multi(
                                            cx,
                                            player,
                                            n,
                                            &[
                                                "Yes, I need it for my quest.",
                                                "Not really, I just wondered if I could push that big rock.",
                                            ],
                                        )
                                        .await?;
                                        if opt1 == 0 {
                                            npcsay(
                                                cx,
                                                Some(player),
                                                n,
                                                &[
                                                    "The water babbles so loudly and I am already so tortured.",
                                                    "I cannot abide the sound so I have stoppered the streams...",
                                                    "Care you not for my torment and pain?",
                                                ],
                                            )
                                            .await?;
                                            let opt4: i32 = multi(
                                                cx,
                                                player,
                                                n,
                                                &["Why are you tortured?", "What can I do about that?"],
                                            )
                                            .await?;
                                            if opt4 == 0 {
                                                Box::pin(self.echned_dialogue(
                                                    cx,
                                                    player,
                                                    n,
                                                    Echned::WHY_ARE_YOU_TORTURED,
                                                ))
                                                .await?;
                                            } else if opt4 == 1 {
                                                Box::pin(self.echned_dialogue(
                                                    cx,
                                                    player,
                                                    n,
                                                    Echned::WHAT_CAN_I_DO_ABOUT_THAT,
                                                ))
                                                .await?;
                                            }
                                        } else if opt1 == 1 {
                                            npcsay(
                                                cx,
                                                Some(player),
                                                n,
                                                &[
                                                    "The rock must remain, it stoppers the waters that babble.",
                                                    "The noise troubles my soul and I seek some rest...",
                                                    "rest from this terrible torture...",
                                                ],
                                            )
                                            .await?;
                                            let opt2: i32 = multi(
                                                cx,
                                                player,
                                                n,
                                                &["Why are you tortured?", "What can I do about that?"],
                                            )
                                            .await?;
                                            if opt2 == 0 {
                                                Box::pin(self.echned_dialogue(
                                                    cx,
                                                    player,
                                                    n,
                                                    Echned::WHY_ARE_YOU_TORTURED,
                                                ))
                                                .await?;
                                            } else if opt2 == 1 {
                                                Box::pin(self.echned_dialogue(
                                                    cx,
                                                    player,
                                                    n,
                                                    Echned::WHAT_CAN_I_DO_ABOUT_THAT,
                                                ))
                                                .await?;
                                            }
                                        }
                                    } else if menu == 1 {
                                        mes_npc_strs(
                                            cx,
                                            n,
                                            &["The hooded, headless figure faces you...it's quite unnerving.."],
                                        )?;
                                        delay(cx, 2).await?;
                                        npcsay(
                                            cx,
                                            Some(player),
                                            n,
                                            &["I am Echned Zekin...and I seek peace from my eternal torture..."],
                                        )
                                        .await?;
                                        let opt3: i32 = multi(
                                            cx,
                                            player,
                                            n,
                                            &["What can I do about that?", "Do I know you?", "Why are you tortured?"],
                                        )
                                        .await?;
                                        if opt3 == 0 {
                                            Box::pin(self.echned_dialogue(
                                                cx,
                                                player,
                                                n,
                                                Echned::WHAT_CAN_I_DO_ABOUT_THAT,
                                            ))
                                            .await?;
                                        } else if opt3 == 1 {
                                            npcsay(
                                                cx,
                                                Some(player),
                                                n,
                                                &[
                                                    "I am long since dead and buried, lost in the passages of time.",
                                                    "Long since have my kin departed and have I been forgotten...",
                                                    "It is unlikely that you know me...",
                                                    "I am a poor tortured soul looking for rest and eternal peace...",
                                                ],
                                            )
                                            .await?;
                                            let opt5: i32 = multi(
                                                cx,
                                                player,
                                                n,
                                                &["Why are you tortured?", "What can I do about that?"],
                                            )
                                            .await?;
                                            if opt5 == 0 {
                                                Box::pin(self.echned_dialogue(
                                                    cx,
                                                    player,
                                                    n,
                                                    Echned::WHY_ARE_YOU_TORTURED,
                                                ))
                                                .await?;
                                            } else if opt5 == 1 {
                                                Box::pin(self.echned_dialogue(
                                                    cx,
                                                    player,
                                                    n,
                                                    Echned::WHAT_CAN_I_DO_ABOUT_THAT,
                                                ))
                                                .await?;
                                            }
                                        } else if opt3 == 2 {
                                            Box::pin(self.echned_dialogue(cx, player, n, Echned::WHY_ARE_YOU_TORTURED))
                                                .await?;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            match c_id {
                Echned::WHAT_CAN_I_DO_ABOUT_THAT => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "I was brutally murdered by a viscious man called Viyeldi",
                            "I sense his presence near by, but I know that he is no longer living",
                            "My spirit burns with the need for revenge, I shall not rest while",
                            "I sense his spirit still.",
                            "If you seek the pure water, you must ensure he meets his end.",
                            "If not, you will never see the source and your journey back must ye start.",
                            "What is your answer? Will ye put an end to Viyeldi for me?",
                        ],
                    )
                    .await?;
                    let sub_menu2: i32 = multi(
                        cx,
                        player,
                        n,
                        &["I'll do what I must to get the water.", "No, I won't take someone's life for you."],
                    )
                    .await?;
                    if sub_menu2 == 0 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::I_WILL_DO_WHAT_I_MUST_TO_GET_THE_WATER))
                            .await?;
                    } else if sub_menu2 == 1 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::I_WONT_TAKE_SOMEONES_LIFE_FOR_YOU))
                            .await?;
                    }
                }
                Echned::WHY_ARE_YOU_TORTURED => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "I was robbed of my life by a cruel man called Viyeldi",
                            "And I hunger for revenge upon him....",
                            "It is long since I have walked this world looking for him",
                            "to haunt him and raise terror in his life...",
                            "but tragedy of tragedies, his spirit is neither living or dead",
                            "he serves the needs of the source.",
                            "He died trying to collect the water from this stream,",
                            "and now I hang in torment for eternity.",
                        ],
                    )
                    .await?;
                    let sub_menu: i32 =
                        multi(cx, player, n, &["What can I do about that?", "Can't I just get some water?"]).await?;
                    if sub_menu == 0 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::WHAT_CAN_I_DO_ABOUT_THAT)).await?;
                    } else if sub_menu == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "Yes, you may get some water, but first you must help me.",
                                "Revenge is the only thing that keeps my spirit in this place",
                                "help me take vengeance on Viyeldi and I will gladly remove",
                                "the rocks and allow you access to the water",
                                "What say you?",
                            ],
                        )
                        .await?;
                        let sub_menu3: i32 = multi(
                            cx,
                            player,
                            n,
                            &["I'll do what I must to get the water.", "No, I won't take someone's life for you."],
                        )
                        .await?;
                        if sub_menu3 == 0 {
                            Box::pin(self.echned_dialogue(
                                cx,
                                player,
                                n,
                                Echned::I_WILL_DO_WHAT_I_MUST_TO_GET_THE_WATER,
                            ))
                            .await?;
                        } else if sub_menu3 == 1 {
                            Box::pin(self.echned_dialogue(cx, player, n, Echned::I_WONT_TAKE_SOMEONES_LIFE_FOR_YOU))
                                .await?;
                        }
                    }
                }
                Echned::ILL_DO_IT => {
                    player.message(cx, Some("The formless shape shimmers brightly..."))?;
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "You will benefit from this decision, the source will be",
                            "opened to you.",
                            "Bring the dagger back to me when you have completed this task.",
                        ],
                    )
                    .await?;
                    if n.is_some() {
                        nn(&n)?.remove(cx)?;
                    }
                }
                Echned::I_WONT_TAKE_SOMEONES_LIFE_FOR_YOU => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Such noble thoughts, but Viyeldi is not alive.",
                            "He is merely a vessel by which the power of the source ",
                            "protects itself. ",
                            "If that is your decision, so be it, but expect not to ",
                            "gain the water from this stream.",
                        ],
                    )
                    .await?;
                    if n.is_some() {
                        nn(&n)?.remove(cx)?;
                    }
                }
                Echned::I_WILL_DO_WHAT_I_MUST_TO_GET_THE_WATER => {
                    mes_npc_strs(cx, n, &["The shapeless spirit seems to crackle with energy."])?;
                    delay(cx, 2).await?;
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "You would release me from my torment and the source would",
                            "be available to you.",
                            "However, you must realise that this will be no easy task.",
                        ],
                    )
                    .await?;
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DARK_DAGGER.id(), Some(false))? {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "I will furnish you with a weapon which will help you",
                                "to achieve your aims...",
                                "Here, take this...",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("The spiritless body waves an arm and in front of you appears"))?;
                        player.message(cx, Some("a dark black dagger made of pure obsidian."))?;
                        npcsay(cx, Some(player), n, &["To complete this task you must use this weapon on Viyeldi."])
                            .await?;
                        give(cx, Some(player), ItemId::DARK_DAGGER.id(), 1)?;
                        player.message(cx, Some("You take the dagger and place it in your inventory."))?;
                        if !player.get_cache(cx)?.has_key(cx, Some("met_spirit"))? {
                            player.get_cache(cx)?.store(cx, Some("met_spirit"), true)?;
                        }
                    }
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Use the dagger I have provided for you to complete this task.",
                            "and then bring it to me when Viyeldi is dead.",
                        ],
                    )
                    .await?;
                    let sub_menu4: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "Ok, I'll do it.",
                            "I've changed my mind, I can't do it.",
                            "No, I won't take someone's life for you.",
                        ],
                    )
                    .await?;
                    if sub_menu4 == 0 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::ILL_DO_IT)).await?;
                    } else if sub_menu4 == 1 {
                        npcsay(cx, Some(player), n, &["The pure water you seek will forever be out of your reach."])
                            .await?;
                        say(cx, Some(player), n, &["I'll do what I must to get the water."]).await?;
                        player.message(cx, Some("The shapeless spirit seems to crackle with energy."))?;
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "You would release me from my torment and the source would",
                                "be available to you.",
                                "However, you must realise that this will be no easy task.",
                                "Use the dagger I have provided for you to complete this task.",
                                "and then bring it to me when Viyeldi is dead.",
                            ],
                        )
                        .await?;
                        let sub_menu5: i32 =
                            multi(cx, player, n, &["Ok, I'll do it.", "I've changed my mind, I can't do it."]).await?;
                        if sub_menu5 == 0 {
                            Box::pin(self.echned_dialogue(cx, player, n, Echned::ILL_DO_IT)).await?;
                        } else if sub_menu5 == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "The decision is yours but you will have no other way to ",
                                    "get to the source.",
                                    "The pure water you seek will forever be out of your reach.",
                                ],
                            )
                            .await?;
                            let sub_menu6: i32 = multi(
                                cx,
                                player,
                                n,
                                &["I'll do what I must to get the water.", "No, I won't take someone's life for you."],
                            )
                            .await?;
                            if sub_menu6 == 0 {
                                Box::pin(self.echned_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Echned::I_WILL_DO_WHAT_I_MUST_TO_GET_THE_WATER,
                                ))
                                .await?;
                            } else if sub_menu6 == 1 {
                                Box::pin(self.echned_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Echned::I_WONT_TAKE_SOMEONES_LIFE_FOR_YOU,
                                ))
                                .await?;
                            }
                        }
                    } else if sub_menu4 == 2 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::I_WONT_TAKE_SOMEONES_LIFE_FOR_YOU))
                            .await?;
                    }
                }
                Echned::WHO_AM_I_SUPPOSED_TO_KILL_AGAIN => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &["Avenge upon me the death of Viyeldi, the cruel.", "And I will give you access to source..."],
                    )
                    .await?;
                    let new_menu: i32 =
                        multi(cx, player, n, &["Er I've had second thoughts.", "I have to be going..."]).await?;
                    if new_menu == 0 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::ER_IVE_HAD_SECOND_THOUGHTS)).await?;
                    } else if new_menu == 1 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::I_HAVE_TO_BE_GOING)).await?;
                    }
                }
                Echned::ER_IVE_HAD_SECOND_THOUGHTS => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "It is too late for second thoughts...",
                            "Do as you have agreed and return to me in all haste...",
                            "His presence tortures me so...",
                        ],
                    )
                    .await?;
                    let thoughts: i32 =
                        multi(cx, player, n, &["Who am I supposed to kill again?", "I have to be going..."]).await?;
                    if thoughts == 0 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::WHO_AM_I_SUPPOSED_TO_KILL_AGAIN)).await?;
                    } else if thoughts == 1 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::I_HAVE_TO_BE_GOING)).await?;
                    }
                }
                Echned::I_HAVE_TO_BE_GOING => {
                    npcsay(cx, Some(player), n, &["Return swiftly with the weapon as soon as your task is complete."])
                        .await?;
                    player.message(cx, Some("The spirit slowly fades and then disapears."))?;
                    if n.is_some() {
                        nn(&n)?.remove(cx)?;
                    }
                }
                Echned::I_DONT_HAVE_THE_DAGGER => {
                    mes_npc_strs(cx, n, &["The spirit seems to shake with anger..."])?;
                    delay(cx, 2).await?;
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Bring it to me with all haste.",
                            "Or torment and pain will I bring to you...",
                            "the spirit extends a wraithlike finger which touches you.",
                            "You feel a searing pain jolt through your body...",
                        ],
                    )
                    .await?;
                    player.damage(cx, data_conversions::random(cx, 8, 15)?)?;
                    let c_menu: i32 = multi(
                        cx,
                        player,
                        n,
                        &["I haven't slayed Viyeldi yet.", "I have something else in mind!", "I have to be going..."],
                    )
                    .await?;
                    if c_menu == 0 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::I_HAVE_NOT_SLAYED_VIYELDI_YET)).await?;
                    } else if c_menu == 1 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::I_HAVE_SOMETHING_ELSE_IN_MIND)).await?;
                    } else if c_menu == 2 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::I_HAVE_TO_BE_GOING)).await?;
                    }
                }
                Echned::I_HAVE_NOT_SLAYED_VIYELDI_YET => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Go now and slay him, as you agreed.",
                            "If you are forfeit on this.",
                            "And I will take you as a replacement for Viyeldi !",
                        ],
                    )
                    .await?;
                    let b_menu: i32 = multi(
                        cx,
                        player,
                        n,
                        &["I don't have the dagger.", "I have something else in mind!", "I have to be going..."],
                    )
                    .await?;
                    if b_menu == 0 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::I_DONT_HAVE_THE_DAGGER)).await?;
                    } else if b_menu == 1 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::I_HAVE_SOMETHING_ELSE_IN_MIND)).await?;
                    } else if b_menu == 2 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::I_HAVE_TO_BE_GOING)).await?;
                    }
                }
                Echned::I_HAVE_SOMETHING_ELSE_IN_MIND => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "You worthless Vacu, how dare you seek to trick me.",
                            "Go and slay Viyeldi as you promised ",
                            "or I will layer upon you all the pain and ",
                            "torment I have endured all these long years!",
                        ],
                    )
                    .await?;
                    let a_menu: i32 = multi(
                        cx,
                        player,
                        n,
                        &["I don't have the dagger.", "I haven't slayed Viyeldi yet.", "I have to be going..."],
                    )
                    .await?;
                    if a_menu == 0 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::I_DONT_HAVE_THE_DAGGER)).await?;
                    } else if a_menu == 1 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::I_HAVE_NOT_SLAYED_VIYELDI_YET)).await?;
                    } else if a_menu == 2 {
                        Box::pin(self.echned_dialogue(cx, player, n, Echned::I_HAVE_TO_BE_GOING)).await?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}
impl TalkNpcTrigger for LegendsQuestEchnedZekin {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::ECHNED_ZEKIN.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::ECHNED_ZEKIN.id() {
                self.echned_dialogue(cx, player, Some(n), -1).await?;
            }
            Ok(())
        })
    }
}
pub struct Echned {
    me: Weak<Echned>,
}
impl Echned {
    pub const WHAT_CAN_I_DO_ABOUT_THAT: i32 = 0;
    pub const WHY_ARE_YOU_TORTURED: i32 = 1;
    pub const I_WONT_TAKE_SOMEONES_LIFE_FOR_YOU: i32 = 2;
    pub const I_WILL_DO_WHAT_I_MUST_TO_GET_THE_WATER: i32 = 3;
    pub const ER_IVE_HAD_SECOND_THOUGHTS: i32 = 4;
    pub const I_HAVE_TO_BE_GOING: i32 = 5;
    pub const WHO_AM_I_SUPPOSED_TO_KILL_AGAIN: i32 = 6;
    pub const I_HAVE_SOMETHING_ELSE_IN_MIND: i32 = 7;
    pub const I_HAVE_NOT_SLAYED_VIYELDI_YET: i32 = 8;
    pub const I_DONT_HAVE_THE_DAGGER: i32 = 9;
    pub const ILL_DO_IT: i32 = 10;
    pub fn new(cx: &Cx) -> Result<Rc<Echned>> {
        Ok(Rc::new_cyclic(|me| Echned { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Echned> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
