// Translated from fastrsc/content/plugins/custom/minigames/CombatOdyssey.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::content::minigame::combatodyssey::task::Task;
use fastrsc_content_api::api::content::minigame::combatodyssey::tier::Tier;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::drop_obj_trigger::DropObjTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_player_trigger::UsePlayerTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::api::util::staff_rank;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct CombatOdyssey {
    me: Weak<CombatOdyssey>,
}
impl CombatOdyssey {
    // INTRODUCTION STAGES
    pub const NOT_STARTED: i32 = 0;
    pub const TALKED_TO_RADIMUS: i32 = 1;
    pub const MET_BIGGUM: i32 = 2;
    pub const IN_PROGRESS: i32 = -1;
    // Task info enums
    pub const CURRENT_TIER: i32 = 0;
    pub const CURRENT_TASK: i32 = 1;
    pub const CURRENT_KILLS: i32 = 2;
    pub const BIGGUM_FAVORITE_FOOD: &'static [i32] = &[
        ItemId::RAW_CHICKEN.id(),
        ItemId::RAW_OOMLIE_MEAT.id(),
        ItemId::RAW_OOMLIE_MEAT_PARCEL.id(),
        ItemId::COOKED_OOMLIE_MEAT_PARCEL.id(),
    ];
    pub fn new(cx: &Cx) -> Result<Rc<CombatOdyssey>> {
        Ok(Rc::new_cyclic(|me| CombatOdyssey { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CombatOdyssey> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn biggum_missing(cx: &Cx) -> Result<bool> {
        if !rune_script::ifheld(cx, ItemId::BIGGUM_FLODROT.id(), 1)? {
            rune_script::mes(cx, &["You need Biggum Flodrot to continue the Odyssey!"])?;
            rune_script::delay(cx, 3).await?;
            rune_script::mes(cx, &["You can probably find him at the Legend's Guild"])?;
            return Ok(true);
        }
        return Ok(false);
    }
    pub async fn recover_biggum(cx: &Cx, player: Player) -> Result<()> {
        rune_script::mes(cx, &["A small goblin scampers across the floor and jumps into your backpack"])?;
        rune_script::give(cx, ItemId::BIGGUM_FLODROT.id(), 1)?;
        rune_script::delay(cx, 3).await?;
        Ok(())
    }
    pub async fn meet_biggum(cx: &Cx, player: Player) -> Result<()> {
        thinkbubble(cx, Some(Item::new(cx, ItemId::BIGGUM_FLODROT.id())?))?;
        rune_script::mes(cx, &["A small goblin scampers across the floor and jumps into your backpack"])?;
        rune_script::give(cx, ItemId::BIGGUM_FLODROT.id(), 1)?;
        rune_script::delay(cx, 3).await?;
        CombatOdyssey::biggum_say(cx, player, arr![Some("Oi! Psst! You there, big human person!".to_string()),])
            .await?;
        rune_script::say(cx, &["Huh? Get out of my backpack you awful creature!"]).await?;
        CombatOdyssey::biggum_say(
            cx,
            player,
            arr![Some("Am absolutely not awful! Am here to make proposition".to_string()),],
        )
        .await?;
        rune_script::say(cx, &["What sort of proposition could a backpack goblin possibly make?"]).await?;
        CombatOdyssey::biggum_say(
            cx,
            player,
            arr![
                Some("You goin' on a big long killing spree, yes?".to_string()),
                Some("Me looking for big long adventure, me join big dumb human".to_string()),
            ],
        )
        .await?;
        rune_script::say(cx, &["And why should I let you join me?"]).await?;
        CombatOdyssey::biggum_say(
            cx,
            player,
            arr![
                Some("Big long killing spree has many tasks".to_string()),
                Some("Many things to keep track of, yes?".to_string()),
                Some("Biggum keep track of dirty, boring paperwork for you".to_string()),
                Some("And big dumb human brings Biggum on big long killing spree".to_string()),
            ],
        )
        .await?;
        rune_script::say(cx, &["I suppose that could work...", "what's in it for you?"]).await?;
        CombatOdyssey::biggum_say(
            cx,
            player,
            arr![
                Some("Me greatest adventurer of ironclaw tribe".to_string()),
                Some("Only greatest adventures good enough for Biggum Flodrot".to_string()),
            ],
        )
        .await?;
        rune_script::say(cx, &["Very well then, where should we start?"]).await?;
        CombatOdyssey::biggum_say(
            cx,
            player,
            arr![
                Some("Now go talk with goblin generals in village of north Fallington".to_string()),
                Some("They tell big dumb human what first things to kill".to_string()),
            ],
        )
        .await?;
        CombatOdyssey::set_intro_stage(cx, player, CombatOdyssey::MET_BIGGUM)?;
        Ok(())
    }
    pub async fn radimus_dialog(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        let intro_stage: i32 = CombatOdyssey::get_intro_stage(cx, player)?;
        match intro_stage {
            CombatOdyssey::NOT_STARTED => {
                rune_script::npcsay(cx, &["Hello there! How are you enjoying the Legends Guild?"]).await?;
                if CombatOdyssey::get_prestige(cx, Some(player))? < 1 {
                    rune_script::say(cx, &["It's great!"]).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "I have a task for you that is truly fit for a legend",
                            "You will fight beasts in the highest mountains and the darkest caves",
                            "From everyday foes to obscure, forgotten monsters",
                            "A combat odyssey if you will",
                            "If you do this, I will reward you an item truly fit for a legend",
                            "Something no one has worn for hundreds of years, not even me",
                            "What say you?",
                        ],
                    )
                    .await?;
                    if rune_script::multi(
                        cx,
                        &[
                            "That sounds like just the task for me!",
                            "That sounds like more than I am currently able to handle",
                        ],
                    )
                    .await?
                        != 0
                    {
                        return Ok(());
                    }
                    rune_script::npcsay(
                        cx,
                        &["Excellent!", "You may go and talk to Siegfried upstairs", "He will get you started"],
                    )
                    .await?;
                    CombatOdyssey::set_intro_stage(cx, player, CombatOdyssey::TALKED_TO_RADIMUS)?;
                } else {
                    rune_script::say(cx, &["Can I do the odyssey again?"]).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "Certainly!",
                            "You may start it again by speaking to your goblin friend in the garden",
                            "You two seem to make quite the team",
                        ],
                    )
                    .await?;
                    // We won't set the intro stage here, that way the player can't pick up Biggum the OG way
                }
            }
            CombatOdyssey::TALKED_TO_RADIMUS => {
                rune_script::npcsay(cx, &["You should go and talk to Siegfried upstairs", "He will get you started"])
                    .await?;
            }
            CombatOdyssey::MET_BIGGUM => {
                rune_script::npcsay(cx, &["Hope everything is going well with your quest!"]).await?;
            }
            CombatOdyssey::IN_PROGRESS => {
                // We've already checked if the player has biggum and if the tier is completed
                let current_tier: i32 = CombatOdyssey::get_current_tier(cx, player)?;
                let mut new_tier: i32 = 0;
                match current_tier {
                    9 => {
                        new_tier = 10;
                        CombatOdyssey::assign_new_tier(cx, player, new_tier)?;
                        rune_script::npcsay(
                            cx,
                            &["You have come far, legend!", "You're on the final leg of this long voyage"],
                        )
                        .await?;
                        if CombatOdyssey::get_prestige(cx, Some(player))? < 1 {
                            rune_script::say(cx, &["Well this gobli--"]).await?;
                            CombatOdyssey::biggum_say(
                                cx,
                                player,
                                arr![Some("Shhh, dumb human not talk about Biggum!".to_string()),],
                            )
                            .await?;
                        }
                        rune_script::npcsay(
                            cx,
                            &["I shall send you on your last few missions myself", "For now, you must go kill"],
                        )
                        .await?;
                        rune_script::npcsay(
                            cx,
                            &nn(&nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?.get_tier(cx, new_tier)?)?
                                .get_tasks_and_counts(cx)?
                                .to_vec(),
                        )
                        .await?;
                        rune_script::npcsay(cx, &["First though, take this", "I'm sure it will help"]).await?;
                        CombatOdyssey::give_rewards(cx, player, npc).await?;
                        rune_script::npcsay(cx, &["Return to me when you are done"]).await?;
                    }
                    10 => {
                        new_tier = 11;
                        CombatOdyssey::assign_new_tier(cx, player, new_tier)?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "Ah, back at last!",
                                "Let's make it a bit more challenging for you, shall we?",
                                "You now have to kill",
                            ],
                        )
                        .await?;
                        rune_script::npcsay(
                            cx,
                            &nn(&nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?.get_tier(cx, new_tier)?)?
                                .get_tasks_and_counts(cx)?
                                .to_vec(),
                        )
                        .await?;
                        rune_script::npcsay(cx, &["And of course return to me once completed"]).await?;
                    }
                    11 => {
                        new_tier = 12;
                        CombatOdyssey::assign_new_tier(cx, player, new_tier)?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "I am beginning to believe we shall see this to the end, my friend!",
                                "Your final mission is to kill",
                            ],
                        )
                        .await?;
                        rune_script::npcsay(
                            cx,
                            &nn(&nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?.get_tier(cx, new_tier)?)?
                                .get_tasks_and_counts(cx)?
                                .to_vec(),
                        )
                        .await?;
                        rune_script::npcsay(cx, &["Come back when it's done, and you will have your reward"]).await?;
                    }
                    12 => {
                        CombatOdyssey::assign_new_tier(cx, player, 13)?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "You've done it!",
                                "You've truly earned your place in the halls of legend",
                                "Though I must confess, I have one last thing for you to do",
                                "There is one savage beast yet left to kill",
                                "You must go kill...",
                                "The three-headed dragon of Jarn!",
                                "...",
                                "Hahaha, I speak merely in jest",
                                "That foul creature was killed by Arrav ages ago",
                                "There is however a beast in the depths of the wilderness",
                                "It is known as the king black dragon",
                                "Kill this monster once, and you will be done",
                            ],
                        )
                        .await?;
                        rune_script::say(cx, &["I certainly hope so..."]).await?;
                    }
                    13 => {
                        rune_script::npcsay(
                            cx,
                            &[
                                "Well done, legend!",
                                "You've completed the combat odyssey!",
                                "As promised, a reward truly fit for a legend",
                                "As a matter of fact, you will get to pick between two",
                                "Dragon Plate Mail Legs or a Dragon Plated Skirt",
                            ],
                        )
                        .await?;
                        let choice: i32 =
                            rune_script::multi(cx, &["Dragon Plate Mail Legs", "Dragon Plated Skirt"]).await?;
                        if choice == (-1) {
                            return Ok(());
                        }
                        let mut item_to_give: i32 = -1;
                        if choice == 0 {
                            item_to_give = ItemId::DRAGON_PLATE_MAIL_LEGS.id();
                        } else {
                            item_to_give = ItemId::DRAGON_PLATED_SKIRT.id();
                        }
                        rune_script::npcsay(cx, &["Here you are", "You truly deserve them"]).await?;
                        // We will remove these now so that the player can't use exploits to get another item.
                        // Removing these allows the player to repeat the odyssey.
                        player.get_cache(cx)?.remove_strs(cx, &["co_tier_progress", "combat_odyssey"])?;
                        rune_script::give(cx, item_to_give, 1)?;
                        rune_script::mes(cx, &["Radimus gives you your reward"])?;
                        rune_script::delay(cx, 3).await?;
                        if CombatOdyssey::get_prestige(cx, Some(player))? < 1 {
                            CombatOdyssey::biggum_say(
                                cx,
                                player,
                                arr![
                                    Some("Biggum join human on big long killing spree".to_string()),
                                    Some("Biggum complete quest Radimus gave".to_string()),
                                    Some("Biggum legend now as Radimus promise".to_string()),
                                ],
                            )
                            .await?;
                            rune_script::mes(cx, &["Radimus looks surprised"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::npcsay(
                                cx,
                                &[
                                    "You actually managed to kill one of everything?",
                                    "The legends guild has never had a goblin before",
                                    "But I suppose it's only fair if you completed such a hard quest",
                                ],
                            )
                            .await?;
                            rune_script::say(cx, &["Uhh...", "Biggum actually didn't do any killing...", "It was-"])
                                .await?;
                            rune_script::npcsay(
                                cx,
                                &[
                                    "Congratulations, Biggum Flodrot!",
                                    "The legends guild welcomes you as its newest member",
                                ],
                            )
                            .await?;
                            rune_script::say(cx, &["Well, whatever I guess..."]).await?;
                            rune_script::remove(cx, ItemId::BIGGUM_FLODROT.id(), 1)?;
                            rune_script::mes(cx, &["Biggum scampers away"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::mes(cx, &["Probably to go retrieve his very own Cape of legends"])?;
                            rune_script::delay(cx, 3).await?;
                        } else {
                            rune_script::npcsay(
                                cx,
                                &[
                                    "And I haven't forgotten about you, Biggum!",
                                    "Now that you are a member of the Legend's Guild...",
                                    "...I will offer you the same reward",
                                    "Here is your very own pair of dragon plate legs!",
                                ],
                            )
                            .await?;
                            rune_script::mes(cx, &["Radimus presents Biggum with his reward"])?;
                            rune_script::delay(cx, 3).await?;
                            CombatOdyssey::biggum_say(
                                cx,
                                player,
                                arr![
                                    Some("Biggum off to trade reward for delicious chicken".to_string()),
                                    Some("Human speak to Biggum to do big long killing spree again".to_string()),
                                    Some("See ya chump".to_string()),
                                ],
                            )
                            .await?;
                            rune_script::remove(cx, ItemId::BIGGUM_FLODROT.id(), 1)?;
                            rune_script::mes(cx, &["Biggum scampers away"])?;
                            rune_script::delay(cx, 3).await?;
                        }
                        let prestige: i32 = CombatOdyssey::increment_prestige(cx, player)?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some(&format!(
                                "@gre@You have completed the Odyssey {}{}",
                                prestige,
                                (if prestige > 1 { " times!".to_string() } else { " time!".to_string() })
                            )),
                        )?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("@gre@Speak to Radimus if you'd like to do the Odyssey again"),
                        )?;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn direct_to_tier_master(&self, cx: &Cx, player: Player) -> Result<()> {
        let current_tier: i32 = CombatOdyssey::get_current_tier(cx, player)?;
        match current_tier {
            0 => {
                CombatOdyssey::biggum_say(
                    cx,
                    player,
                    arr![Some("Speak to goblin generals of north Fallington".to_string()),],
                )
                .await?;
            }
            1 => {
                CombatOdyssey::biggum_say(cx, player, arr![Some("Speak to Thormac the wizzy".to_string()),]).await?;
            }
            2 => {
                CombatOdyssey::biggum_say(cx, player, arr![Some("Speak to ogre Grew of feldip hills".to_string()),])
                    .await?;
            }
            3 | 4 => {
                CombatOdyssey::biggum_say(
                    cx,
                    player,
                    arr![Some("Speak to sinister dark mage man in west Ardington".to_string()),],
                )
                .await?;
            }
            5 | 6 => {
                CombatOdyssey::biggum_say(cx, player, arr![Some("Speak to small dumb gnome Hazelmere".to_string()),])
                    .await?;
            }
            7 => {
                CombatOdyssey::biggum_say(cx, player, arr![Some("Speak to Sigbert adventure man".to_string()),])
                    .await?;
            }
            8 => {
                CombatOdyssey::biggum_say(cx, player, arr![Some("Speak to big hero Achetties".to_string()),]).await?;
            }
            9 | 10 | 11 | 12 => {
                if CombatOdyssey::get_prestige(cx, Some(player))? < 1 {
                    CombatOdyssey::biggum_say(
                        cx,
                        player,
                        arr![Some("Go speak to Radimus, but not talk about Biggum!".to_string()),],
                    )
                    .await?;
                } else {
                    CombatOdyssey::biggum_say(cx, player, arr![Some("Go speak to Radimus".to_string()),]).await?;
                }
            }
            13 => {
                CombatOdyssey::biggum_say(
                    cx,
                    player,
                    arr![Some("Go claim big shiny reward from Radimus".to_string()),],
                )
                .await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn developer_options(&self, cx: &Cx, mod_player: Player, target_player: Player) -> Result<()> {
        let tier_data: Option<Tier> = nn(&target_player.get_world(cx)?.get_combat_odyssey(cx)?)?
            .get_tier(cx, CombatOdyssey::get_current_tier(cx, target_player)?)?;
        if tier_data.is_none() {
            CombatOdyssey::biggum_say_player_i32_strs(
                cx,
                mod_player,
                0,
                arr![Some("Other human is not doing the Odyssey".to_string()),],
            )
            .await?;
            return Ok(());
        }
        let task_data: Option<Task> =
            nn(&tier_data)?.get_task(cx, CombatOdyssey::get_current_task(cx, target_player)?)?;
        if task_data.is_none() {
            CombatOdyssey::biggum_say_player_i32_strs(
                cx,
                mod_player,
                0,
                arr![Some("Other human is not doing the Odyssey".to_string()),],
            )
            .await?;
            return Ok(());
        }
        let dev_option: i32 = rune_script::multi_bool_strs(
            cx,
            false,
            &[
                "Set 1 kill away from task completion",
                "Mark task as complete",
                "Mark current tier as complete",
                "Complete the Odyssey",
            ],
        )
        .await?;
        if (dev_option >= 0) && (dev_option <= 3) {
            // Its staff row, a deliberate deviation (design §2, D-staff-audit).
            staff_rank::used(
                cx,
                mod_player,
                "biggum",
                Some(target_player),
                &[Obj::from("developer".to_string()), Obj::from("option".to_string()), Obj::from(dev_option)],
            )?;
        }
        if dev_option == 0 {
            let task_kills: i32 = nn(&task_data)?.get_kills(cx)?;
            let new_kills: i32 = nn(&task_data)?.get_kills(cx)? - 1;
            CombatOdyssey::update_current_task_info(cx, target_player, new_kills, CombatOdyssey::CURRENT_KILLS)?;
            if mod_player != target_player {
                CombatOdyssey::biggum_say_player_i32_strs(
                    cx,
                    mod_player,
                    0,
                    arr![Some(format!("Other human has been set to {}/{}", new_kills, task_kills)),],
                )
                .await?;
            }
            CombatOdyssey::biggum_say(
                cx,
                target_player,
                arr![Some(format!("Human has been set to {}/{}", new_kills, task_kills)),],
            )
            .await?;
        } else if dev_option == 1 {
            // Update the killcount to the goal
            CombatOdyssey::update_current_task_info(
                cx,
                target_player,
                nn(&task_data)?.get_kills(cx)?,
                CombatOdyssey::CURRENT_KILLS,
            )?;
            // Mark the task as complete within the tier
            CombatOdyssey::complete_task(cx, target_player, nn(&task_data)?.get_task_id(cx)?)?;
            if mod_player != target_player {
                CombatOdyssey::biggum_say_player_i32_strs(
                    cx,
                    mod_player,
                    0,
                    arr![Some("Other human's task now complete".to_string()),],
                )
                .await?;
            }
            CombatOdyssey::biggum_say(
                cx,
                target_player,
                arr![Some("Task complete".to_string()), Some("Speak to Biggum for next task".to_string()),],
            )
            .await?;
        } else if dev_option == 2 {
            // Make sure the current task is complete, otherwise this could mess with some stuff
            CombatOdyssey::update_current_task_info(
                cx,
                target_player,
                nn(&task_data)?.get_kills(cx)?,
                CombatOdyssey::CURRENT_KILLS,
            )?;
            // Do the math to mark the tier as complete
            target_player.get_cache(cx)?.store_str_i64(
                cx,
                Some("co_tier_progress"),
                (f64::powf(2.0, nn(&tier_data)?.get_total_tasks(cx)? as f64) - 1.0) as i64,
            )?;
            if mod_player != target_player {
                CombatOdyssey::biggum_say_player_i32_strs(
                    cx,
                    mod_player,
                    0,
                    arr![Some("Biggum has marked other human's tier as complete".to_string()),],
                )
                .await?;
            }
            CombatOdyssey::biggum_say(
                cx,
                target_player,
                arr![
                    Some("Biggum has marked tier completed".to_string()),
                    Some("Speak to Biggum to know where to go next".to_string()),
                ],
            )
            .await?;
        } else if dev_option == 3 {
            // Skip ahead to tier 13 and mark it as complete
            CombatOdyssey::update_current_task_info(cx, target_player, 13, CombatOdyssey::CURRENT_TIER)?;
            CombatOdyssey::update_current_task_info(cx, target_player, 0, CombatOdyssey::CURRENT_TASK)?;
            CombatOdyssey::update_current_task_info(cx, target_player, 1, CombatOdyssey::CURRENT_KILLS)?;
            target_player.get_cache(cx)?.store_str_i64(cx, Some("co_tier_progress"), 1)?;
            if mod_player != target_player {
                CombatOdyssey::biggum_say_player_i32_strs(
                    cx,
                    mod_player,
                    0,
                    arr![Some("Biggum has marked the final tier as completed for other human".to_string()),],
                )
                .await?;
            }
            CombatOdyssey::biggum_say(
                cx,
                target_player,
                arr![
                    Some("Human has now completed final tier".to_string()),
                    Some("Speak to Biggum to know where to go next".to_string()),
                ],
            )
            .await?;
        }
        Ok(())
    }
    pub async fn give_rewards(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        let tier_data: Option<Tier> = nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?
            .get_tier(cx, CombatOdyssey::get_current_tier(cx, player)?)?;
        if tier_data.is_none() {
            return Ok(());
        }
        for reward in nn(&tier_data)?.get_rewards(cx)?.to_vec() {
            let item_id: i32 = reward.0.clone();
            let amount: i32 = reward.1.clone();
            let item_name: String = nn(&Item::new(cx, item_id)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?;
            let npc_name: Option<String> = nn(&npc.get_def(cx)?)?.get_name(cx)?;
            rune_script::give(cx, reward.0.clone(), reward.1.clone())?;
            rune_script::mes(cx, &[format!("{} hands you {} {}", jstr(&npc_name), amount, item_name).as_str()])?;
            rune_script::delay(cx, 3).await?;
        }
        Ok(())
    }
    pub fn get_task_npcs(cx: &Cx, player: Player) -> Result<Option<Arr<i32>>> {
        let tier_data: Option<Tier> = nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?
            .get_tier(cx, CombatOdyssey::get_current_tier(cx, player)?)?;
        if tier_data.is_none() {
            return Ok(None);
        }
        let task_data: Option<Task> = nn(&tier_data)?.get_task(cx, CombatOdyssey::get_current_task(cx, player)?)?;
        if task_data.is_none() {
            return Ok(None);
        }
        return Ok(Some(nn(&task_data)?.get_npc_ids(cx)?));
    }
    pub fn get_current_tier_master_id(cx: &Cx, player: Player) -> Result<i32> {
        let tier_data: Option<Tier> = nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?
            .get_tier(cx, CombatOdyssey::get_current_tier(cx, player)?)?;
        if tier_data.is_none() {
            return Ok(-1);
        }
        return Ok(nn(&tier_data)?.get_tier_master_id(cx)?);
    }
    /// Determines if the killcount has been achieved for the current task
    /// @param player
    /// @return True if the killcount has been satisfied, false otherwise
    pub fn is_task_completed(cx: &Cx, player: Player) -> Result<bool> {
        let tier_data: Option<Tier> = nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?
            .get_tier(cx, CombatOdyssey::get_current_tier(cx, player)?)?;
        if tier_data.is_none() {
            return Ok(false);
        }
        let task_data: Option<Task> = nn(&tier_data)?.get_task(cx, CombatOdyssey::get_current_task(cx, player)?)?;
        if task_data.is_none() {
            return Ok(false);
        }
        return Ok(CombatOdyssey::get_current_kills(cx, player)? >= nn(&task_data)?.get_kills(cx)?);
    }
    pub fn increment_task_kills(cx: &Cx, player: Player) -> Result<()> {
        CombatOdyssey::update_current_task_info(
            cx,
            player,
            CombatOdyssey::get_current_task_info(cx, player, CombatOdyssey::CURRENT_KILLS)? + 1,
            CombatOdyssey::CURRENT_KILLS,
        )?;
        Ok(())
    }
    /// Assigns a new tier of tasks and a new task within that new tier to the player
    /// @param player
    /// @param tierId The tier
    pub fn assign_new_tier(cx: &Cx, player: Player, tier_id: i32) -> Result<()> {
        CombatOdyssey::update_current_task_info(cx, player, tier_id, CombatOdyssey::CURRENT_TIER)?;
        CombatOdyssey::reset_tier_progress(cx, player)?;
        CombatOdyssey::assign_new_task(cx, player)?;
        Ok(())
    }
    /// Assigns a new, random task within the specified tier
    /// @param player
    pub fn assign_new_task(cx: &Cx, player: Player) -> Result<()> {
        let tier_id: i32 = CombatOdyssey::get_current_tier(cx, player)?;
        let tier_data: Option<Tier> = nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?.get_tier(cx, tier_id)?;
        if tier_data.is_none() {
            return Ok(());
        }
        // Try to get a new task
        let mut new_task_id: i32 = data_conversions::random(cx, 0, nn(&tier_data)?.get_total_tasks(cx)? - 1)?;
        let tried_tasks: List<i32> = List::new();
        // If the player has already done this task, we need to keep looping until we get one we haven't done yet
        while CombatOdyssey::is_task_already_complete(cx, player, new_task_id)? {
            tried_tasks.add(new_task_id);
            // We should never reach this. We should always check if the tier is complete before trying to assign a new task within the tier.
            if tried_tasks.size() == nn(&tier_data)?.get_total_tasks(cx)? {
                return Ok(());
            }
            // Grab a new, random task. One that we haven't tried yet
            loop {
                new_task_id = data_conversions::random(cx, 0, nn(&tier_data)?.get_total_tasks(cx)? - 1)?;
                if !(tried_tasks.contains(&new_task_id)) {
                    break;
                }
            }
        }
        CombatOdyssey::update_current_task_info(cx, player, new_task_id, CombatOdyssey::CURRENT_TASK)?;
        Ok(())
    }
    /// Marks the current task within the tier as completed
    /// @param player
    /// @param taskId The task to mark complete
    pub fn complete_task(cx: &Cx, player: Player, task_id: i32) -> Result<()> {
        let tier_progress: i64 = player.get_cache(cx)?.get_long(cx, "co_tier_progress")?;
        let new_progress: i64 = tier_progress | (fastrsc_java::number::lshl(1_i64, task_id as i64));
        player.get_cache(cx)?.store_str_i64(cx, Some("co_tier_progress"), new_progress)?;
        Ok(())
    }
    /// Determines if all the tasks in the current tier have been completed
    /// @param player
    /// @return True if all the tasks have been completed, false otherwise
    pub fn is_tier_completed(cx: &Cx, player: Player) -> Result<bool> {
        if !player.get_cache(cx)?.has_key(cx, Some("co_tier_progress"))? {
            return Ok(false);
        }
        let tier_data: Option<Tier> = nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?
            .get_tier(cx, CombatOdyssey::get_current_tier(cx, player)?)?;
        if tier_data.is_none() {
            return Ok(false);
        }
        let total_tasks: i32 = nn(&tier_data)?.get_total_tasks(cx)?;
        let current_task_progress: i64 = player.get_cache(cx)?.get_long(cx, "co_tier_progress")?;
        return Ok(current_task_progress == ((f64::powf(2.0, total_tasks as f64) - 1.0) as i64));
    }
    /// Checks to see if a task has already been completed so that it won't be assigned again
    /// @param player
    /// @param taskId The task to check
    /// @return True if the task has been completed already, false otherwise
    pub fn is_task_already_complete(cx: &Cx, player: Player, task_id: i32) -> Result<bool> {
        if !player.get_cache(cx)?.has_key(cx, Some("co_tier_progress"))? {
            return Ok(false);
        }
        let tier_progress: i64 = player.get_cache(cx)?.get_long(cx, "co_tier_progress")?;
        return Ok((tier_progress & (fastrsc_java::number::lshl(1_i64, task_id as i64))) != 0);
    }
    pub fn reset_tier_progress(cx: &Cx, player: Player) -> Result<()> {
        player.get_cache(cx)?.store_str_i64(cx, Some("co_tier_progress"), 0)?;
        Ok(())
    }
    pub fn update_current_task_info(cx: &Cx, player: Player, new_value: i32, save: i32) -> Result<()> {
        match save {
            CombatOdyssey::CURRENT_TIER => {
                player.get_cache(cx)?.store_str_str(
                    cx,
                    Some("combat_odyssey"),
                    Some(&format!("{}:-1:0", new_value)),
                )?;
            }
            CombatOdyssey::CURRENT_TASK => {
                player.get_cache(cx)?.store_str_str(
                    cx,
                    Some("combat_odyssey"),
                    Some(&format!("{}:{}:0", CombatOdyssey::get_current_tier(cx, player)?, new_value)),
                )?;
            }
            CombatOdyssey::CURRENT_KILLS => {
                player.get_cache(cx)?.store_str_str(
                    cx,
                    Some("combat_odyssey"),
                    Some(&format!(
                        "{}:{}:{}",
                        CombatOdyssey::get_current_tier(cx, player)?,
                        CombatOdyssey::get_current_task(cx, player)?,
                        new_value
                    )),
                )?;
            }
            _ => {}
        }
        Ok(())
    }
    pub fn get_current_tier(cx: &Cx, player: Player) -> Result<i32> {
        return Ok(CombatOdyssey::get_current_task_info(cx, player, CombatOdyssey::CURRENT_TIER)?);
    }
    pub fn get_current_task(cx: &Cx, player: Player) -> Result<i32> {
        return Ok(CombatOdyssey::get_current_task_info(cx, player, CombatOdyssey::CURRENT_TASK)?);
    }
    pub fn get_current_kills(cx: &Cx, player: Player) -> Result<i32> {
        return Ok(CombatOdyssey::get_current_task_info(cx, player, CombatOdyssey::CURRENT_KILLS)?);
    }
    /// Retrieve the player's current task info from the cache
    /// @param player
    /// @param retrieve Which data to retrieve.
    ///                 0: The current tier
    ///                 1: The current task
    ///                 2: The current killcount
    /// @return The queried information regarding the player's current task
    pub fn get_current_task_info(cx: &Cx, player: Player, retrieve: i32) -> Result<i32> {
        if !player.get_cache(cx)?.has_key(cx, Some("combat_odyssey"))? {
            return Ok(-1);
        }
        let current_task_info: String = player.get_cache(cx)?.get_string(cx, "combat_odyssey")?;
        let data: Arr<String> = text::split(&current_task_info, ":")?;
        if data.len() < 3 {
            return Ok(-1);
        }
        return Ok(text::parse_int(&data.get(retrieve)?)?);
    }
    /// Returns the stage of the Odyssey. If we aren't in the intro,
    /// the parseInt function will throw an error and the function will return -1
    /// @param player
    /// @return The current stage of the Odyssey intro
    pub fn get_intro_stage(cx: &Cx, player: Player) -> Result<i32> {
        if !player.get_cache(cx)?.has_key(cx, Some("combat_odyssey"))? {
            return Ok(0);
        }
        let caught5: Result<()> = 'try5: {
            let value: String = tri!('try5, tri!('try5, player.get_cache(cx)).get_string(cx, "combat_odyssey"));
            return Ok(tri!('try5, text::parse_int(&value)));
            Ok(())
        };
        if let Err(ex) = caught5 {
            if ex.is(Throwable::NumberFormatException) {
                return Ok(CombatOdyssey::IN_PROGRESS);
            } else {
                return Err(ex);
            }
        }
        #[allow(unreachable_code)]
        {
            unreachable!("Java's control flow does not reach here")
        }
    }
    pub fn set_intro_stage(cx: &Cx, player: Player, stage: i32) -> Result<()> {
        player.get_cache(cx)?.store_str_str(cx, Some("combat_odyssey"), Some(&jstr(stage)))?;
        Ok(())
    }
    /// Special function for handling dialog for Biggum. Default delay of 5 ticks between messages.
    /// Ensures his dialog will remain in the Quest history tab
    /// @param player The player
    /// @param message The message(s) for Biggum to say
    pub async fn biggum_say(cx: &Cx, player: Player, message: Arr<Option<String>>) -> Result<()> {
        CombatOdyssey::biggum_say_player_i32_strs(cx, player, 5, message.clone()).await?;
        Ok(())
    }
    /// Special function for handling dialog for Biggum
    /// Ensures his dialog will remain in the Quest history tab
    /// @param player The player
    /// @param tickDelay The delay between Biggum's messages
    /// @param message The message(s) for Biggum to say
    pub async fn biggum_say_player_i32_strs(
        cx: &Cx,
        player: Player,
        tick_delay: i32,
        message: Arr<Option<String>>,
    ) -> Result<()> {
        for mes in message.to_vec().into_iter().flatten() {
            player.player_server_message(cx, MessageType::QUEST, Some(&format!("@yel@Biggum Flodrot: {}", mes)))?;
            rune_script::delay(cx, tick_delay).await?;
        }
        Ok(())
    }
    pub fn get_prestige(cx: &Cx, player: Option<Player>) -> Result<i32> {
        if !nn(&player)?.get_cache(cx)?.has_key(cx, Some("co_prestige"))? {
            return Ok(0);
        }
        return Ok(nn(&player)?.get_cache(cx)?.get_int(cx, "co_prestige")?);
    }
    /// Adds one to the player's current Odyssey Prestige and returns the new value
    /// @param player
    /// @return The new Odyssey Prestige for the player
    pub fn increment_prestige(cx: &Cx, player: Player) -> Result<i32> {
        let new_prestige: i32 = CombatOdyssey::get_prestige(cx, Some(player))? + 1;
        player.get_cache(cx)?.set(cx, "co_prestige", new_prestige)?;
        return Ok(new_prestige);
    }
}
impl DropObjTrigger for CombatOdyssey {
    fn on_drop_obj<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            rune_script::mes(cx, &["Biggum Flodrot drops to the ground and scampers away"])?;
            rune_script::delay(cx, 3).await?;
            if CombatOdyssey::get_prestige(cx, Some(player))? >= 1 {
                rune_script::mes(cx, &["He has likely gone back to the Legend's Guild courtyard"])?;
            } else {
                rune_script::mes(cx, &["You can probably find him where you first met"])?;
            }
            rune_script::remove(cx, ItemId::BIGGUM_FLODROT.id(), 1)?;
            Ok(())
        })
    }
    fn block_drop_obj(
        &self,
        cx: &Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::BIGGUM_FLODROT.id());
    }
}
impl KillNpcTrigger for CombatOdyssey {
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // Double-check the Npc we've killed is the one we're currently tasked with
            let task_npcs: Option<Arr<i32>> = CombatOdyssey::get_task_npcs(cx, player)?;
            if task_npcs.is_none() || (nn(&task_npcs)?.len() == 0) {
                return Ok(());
            }
            if data_conversions::in_array(cx, task_npcs.clone(), npc.get_id(cx)?)? {
                CombatOdyssey::increment_task_kills(cx, player)?;
                let current_task: i32 = CombatOdyssey::get_current_task(cx, player)?;
                // If we've killed enough NPCs and the task hasn't already been marked completed, we will do so
                if CombatOdyssey::is_task_completed(cx, player)?
                    && (!CombatOdyssey::is_task_already_complete(cx, player, current_task)?)
                {
                    CombatOdyssey::complete_task(cx, player, current_task)?;
                    player.message(cx, Some("@gre@You hear Biggum trying to get your attention from your backpack"))?;
                    thinkbubble(cx, Some(Item::new(cx, ItemId::BIGGUM_FLODROT.id())?))?;
                }
            }
            Ok(())
        })
    }
    fn block_kill_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        let task_npcs: Option<Arr<i32>> = CombatOdyssey::get_task_npcs(cx, player)?;
        if task_npcs.is_none() || (nn(&task_npcs)?.len() == 0) {
            return Ok(false);
        }
        return Ok(data_conversions::in_array(cx, task_npcs.clone(), npc.get_id(cx)?)?);
    }
}
impl OpInvTrigger for CombatOdyssey {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if !fastrsc_java::string::equals_ignore_case(&command, "talk") {
                return Ok(());
            }
            // If we're still in the intro, we will just direct the player to the first tiermaster
            if CombatOdyssey::get_intro_stage(cx, player)? == CombatOdyssey::MET_BIGGUM {
                rune_script::say(cx, &["Where should we start?"]).await?;
                CombatOdyssey::biggum_say(
                    cx,
                    player,
                    arr![
                        Some("Go talk with goblin generals in village of north Fallington".to_string()),
                        Some("They tell big dumb human what first things to kill".to_string()),
                    ],
                )
                .await?;
                return Ok(());
            }
            // Next we want to check if the player has completed their task
            if CombatOdyssey::is_task_completed(cx, player)? {
                // If they have, and they're done with the entire tier, we want to direct them to the next
                // tier master so they can get their next set of tasks.
                if CombatOdyssey::is_tier_completed(cx, player)? {
                    CombatOdyssey::biggum_say(cx, player, arr![Some("Human has finished all tasks".to_string()),])
                        .await?;
                    self.direct_to_tier_master(cx, player).await?;
                } else {
                    // If the player hasn't finished the tier, we'll just give them a new task within the tier.
                    CombatOdyssey::assign_new_task(cx, player)?;
                    let tier_data: Option<Tier> = nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?
                        .get_tier(cx, CombatOdyssey::get_current_tier(cx, player)?)?;
                    if tier_data.is_none() {
                        return Ok(());
                    }
                    let new_task_data: Option<Task> =
                        nn(&tier_data)?.get_task(cx, CombatOdyssey::get_current_task(cx, player)?)?;
                    if new_task_data.is_none() {
                        return Ok(());
                    }
                    CombatOdyssey::biggum_say(
                        cx,
                        player,
                        arr![
                            Some("Human done here".to_string()),
                            Some(format!(
                                "Now kill {} {}",
                                nn(&new_task_data)?.get_kills(cx)?,
                                nn(&new_task_data)?.get_description(cx)?
                            )),
                        ],
                    )
                    .await?;
                }
                return Ok(());
            }
            // If the player hasn't completed their task, we assume they're still on a task
            // (Biggum will be removed from the player at the end of the odyssey, so the player can't have
            // Biggum without a task)
            // We'll check for it anyway though. We don't want to check for this up top, because the player doesn't
            // get the co_tier_progress value until after they get their first task.
            if (!player.get_cache(cx)?.has_key(cx, Some("combat_odyssey"))?)
                || (!player.get_cache(cx)?.has_key(cx, Some("co_tier_progress"))?)
            {
                CombatOdyssey::biggum_say(
                    cx,
                    player,
                    arr![
                        Some("Human is not doing combat odyssey!".to_string()),
                        Some("What is Biggum sticking around for?".to_string()),
                    ],
                )
                .await?;
                rune_script::remove(cx, ItemId::BIGGUM_FLODROT.id(), 1)?;
                rune_script::mes(cx, &["Biggum jumps out of your backpack and scampers away"])?;
                return Ok(());
            }
            let tier_data: Option<Tier> = nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?
                .get_tier(cx, CombatOdyssey::get_current_tier(cx, player)?)?;
            if tier_data.is_none() {
                return Ok(());
            }
            let task_data: Option<Task> = nn(&tier_data)?.get_task(cx, CombatOdyssey::get_current_task(cx, player)?)?;
            if task_data.is_none() {
                return Ok(());
            }
            let mut option: i32 = 0;
            // staff_item_biggum off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
            if (player.is_dev(cx)? && staff_rank::item(cx, player, "biggum")?)
                && (CombatOdyssey::get_intro_stage(cx, player)? == CombatOdyssey::IN_PROGRESS)
            {
                option = rune_script::multi_bool_strs(
                    cx,
                    false,
                    &[
                        "What is my current task?",
                        "What can you tell me about my current task?",
                        "What tasks do I have left to do?",
                        "Show me developer options",
                    ],
                )
                .await?;
            } else {
                option = rune_script::multi(
                    cx,
                    &[
                        "What is my current task?",
                        "What can you tell me about my current task?",
                        "What tasks do I have left to do?",
                    ],
                )
                .await?;
            }
            if option == 0 {
                rune_script::say(cx, &["What is my current task?"]).await?;
                let current_kills: i32 = CombatOdyssey::get_current_kills(cx, player)?;
                CombatOdyssey::biggum_say(
                    cx,
                    player,
                    arr![Some(format!(
                        "Human needs to kill {} {}",
                        nn(&task_data)?.get_kills(cx)?,
                        nn(&task_data)?.get_description(cx)?
                    )),],
                )
                .await?;
                if current_kills > 0 {
                    CombatOdyssey::biggum_say(
                        cx,
                        player,
                        arr![Some(format!("Human has already killed {}", current_kills)),],
                    )
                    .await?;
                }
            } else if option == 1 {
                rune_script::say(cx, &["What can you tell me about my current task?"]).await?;
                if CombatOdyssey::get_prestige(cx, Some(player))? > 0 {
                    if fastrsc_java::string::equals_ignore_case(&nn(&task_data)?.get_description(cx)?, "Pit Scorpions")
                    {
                        CombatOdyssey::biggum_say(
                            cx,
                            player,
                            arr![
                                Some("Biggum has tried these in many goblin foods".to_string()),
                                Some("Very crunchy but not very spicy".to_string()),
                            ],
                        )
                        .await?;
                        return Ok(());
                    } else if fastrsc_java::string::equals_ignore_case(
                        &nn(&task_data)?.get_description(cx)?,
                        "Shadow Warriors",
                    ) {
                        CombatOdyssey::biggum_say(
                            cx,
                            player,
                            arr![
                                Some("Biggum bonked one of these and only got a broken shield".to_string()),
                                Some("Biggum traded it for delicious chicken".to_string()),
                                Some("Best day ever".to_string()),
                            ],
                        )
                        .await?;
                        return Ok(());
                    }
                }
                CombatOdyssey::biggum_say(cx, player, nn(&task_data)?.get_monster_info_dialog(cx)?).await?;
            } else if option == 2 {
                rune_script::say(cx, &["What tasks do I have left to do?"]).await?;
                let tasks_remaining: StringBuilder = StringBuilder::new();
                tasks_remaining.append("@yel@Human still has to kill @whi@ % % ");
                let mut first_task: bool = true;
                for task in nn(&tier_data)?.get_tasks(cx)?.to_vec() {
                    if CombatOdyssey::is_task_already_complete(cx, player, task.get_task_id(cx)?)? {
                        continue;
                    }
                    if !first_task {
                        tasks_remaining.append(", ");
                    }
                    first_task = false;
                    if task.get_task_id(cx)? == CombatOdyssey::get_current_task(cx, player)? {
                        tasks_remaining.append(task.get_kills(cx)? - CombatOdyssey::get_current_kills(cx, player)?);
                    } else {
                        tasks_remaining.append(task.get_kills(cx)?);
                    }
                    tasks_remaining.append(" ");
                    tasks_remaining.append(&task.get_description(cx)?);
                }
                action_sender::send_box(cx, Some(player), &jstr(&tasks_remaining), true)?;
            // staff_item_biggum off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
            } else if ((option == 3) && player.is_dev(cx)?) && staff_rank::item(cx, player, "biggum")? {
                self.developer_options(cx, player, player).await?;
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::BIGGUM_FLODROT.id());
    }
}
impl TalkNpcTrigger for CombatOdyssey {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? != NpcId::BIGGUM_FLODROT.id() {
                return Ok(());
            }
            // If the player hasn't completed the Odyssey before, or they're holding Biggum,
            // they shouldn't be able to see or talk to him.
            if (CombatOdyssey::get_prestige(cx, Some(player))? < 1)
                || rune_script::ifheld(cx, ItemId::BIGGUM_FLODROT.id(), 1)?
            {
                if player.is_admin(cx)? {
                    // Admins can still see Biggum
                    rune_script::say(cx, &["Hello!"]).await?;
                    if rune_script::ifheld(cx, ItemId::BIGGUM_FLODROT.id(), 1)? {
                        rune_script::npcsay(cx, &["What does human want?", "We should go kill many things"]).await?;
                        rune_script::say(cx, &["Wait...", "How are you standing here"]).await?;
                        rune_script::npcsay(cx, &["What does human mean?"]).await?;
                        rune_script::say(
                            cx,
                            &["How are you standing here in this courtyard...", "...while you're also in my backpack?"],
                        )
                        .await?;
                        rune_script::mes(cx, &["The bass drops as you open your backpack to show Biggum to Biggum"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::npcsay(cx, &["Wha-", "Nooooo", "noooo", "This isn't right", "Go away!"]).await?;
                        rune_script::mes(cx, &["Biggum looks like his mind is going to explode"])?;
                        rune_script::delay(cx, 3).await?;
                        return Ok(());
                    }
                    let stage: i32 = CombatOdyssey::get_intro_stage(cx, player)?;
                    if (stage == CombatOdyssey::NOT_STARTED) || (stage == CombatOdyssey::TALKED_TO_RADIMUS) {
                        // Player has never met Biggum
                        rune_script::npcsay(cx, &["Why human talking to Biggum?", "Biggum doesn't know human"]).await?;
                        rune_script::say(cx, &["Why is a goblin wearing a legend's cape?"]).await?;
                    } else {
                        rune_script::npcsay(cx, &["What does human want?", "We should go kill many things"]).await?;
                        rune_script::say(cx, &["Why are you wearing a legend's cape?"]).await?;
                    }
                    rune_script::npcsay(cx, &["Biggum isn't wearing a legend's-"]).await?;
                    rune_script::mes(cx, &["Biggum looks around to his back and notices his cape"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::npcsay(cx, &["Biggum does not know", "Biggum is not member of guild"]).await?;
                    rune_script::mes(cx, &["Biggum stares past you, looking very confused"])?;
                }
                return Ok(());
            }
            if (CombatOdyssey::get_intro_stage(cx, player)? == CombatOdyssey::IN_PROGRESS)
                || (CombatOdyssey::get_intro_stage(cx, player)? == CombatOdyssey::MET_BIGGUM)
            {
                rune_script::say(cx, &["Are you ready to continue?"]).await?;
                rune_script::npcsay(cx, &["Yes yes"]).await?;
                rune_script::mes(cx, &["Biggum hops into your backpack"])?;
                rune_script::give(cx, ItemId::BIGGUM_FLODROT.id(), 1)?;
                return Ok(());
            }
            let option: i32 = rune_script::multi(
                cx,
                &[
                    "What happened to your cape?",
                    "You kinda cheated to get into the legends guild, didn't you?",
                    "Let's do Radimus' odyssey again",
                ],
            )
            .await?;
            if option == 0 {
                rune_script::npcsay(
                    cx,
                    &[
                        "Wha? Oh...",
                        "Biggum tore hole on accident",
                        "While fighting... dragon!",
                        "Yes that's right, Biggum fight big scary dragon",
                        "Also made Biggum's cape dirty",
                    ],
                )
                .await?;
            } else if option == 1 {
                rune_script::say(cx, &["You didn't do any of the kills"]).await?;
                rune_script::npcsay(
                    cx,
                    &[
                        "Biggum help big dumb human do all kills",
                        "Even if Biggum not swing the sword himself",
                        "Biggum legendary at making sure things dead",
                    ],
                )
                .await?;
                rune_script::say(cx, &["I suppose", "But Radimus thinks you did it on your own"]).await?;
                rune_script::npcsay(
                    cx,
                    &[
                        "Biggum big famous goblin legend now",
                        "Could easily do it himself",
                        "Now leave Biggum alone, not want to talk more nonsense",
                    ],
                )
                .await?;
            } else if option == 2 {
                rune_script::npcsay(
                    cx,
                    &[
                        "Yes yes",
                        "Biggum always ready for big long adventure",
                        "First go speak with generals of village of north Fallington",
                    ],
                )
                .await?;
                rune_script::mes(cx, &["Biggum hops into your backpack"])?;
                rune_script::give(cx, ItemId::BIGGUM_FLODROT.id(), 1)?;
                CombatOdyssey::set_intro_stage(cx, player, CombatOdyssey::MET_BIGGUM)?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::BIGGUM_FLODROT.id());
    }
}
impl UseInvTrigger for CombatOdyssey {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut other_item: Item;
            if item1.get_catalog_id(cx)? == ItemId::BIGGUM_FLODROT.id() {
                other_item = item2;
            } else if item2.get_catalog_id(cx)? == ItemId::BIGGUM_FLODROT.id() {
                other_item = item1;
            } else {
                return Ok(());
            }
            CombatOdyssey::biggum_say(cx, player, arr![Some("Biggum's favourite!".to_string()),]).await?;
            rune_script::mes(cx, &["Biggum gobbles up the meat quickly"])?;
            rune_script::remove(cx, other_item.get_catalog_id(cx)?, 1)?;
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        let mut other_item: Item;
        if item1.get_catalog_id(cx)? == ItemId::BIGGUM_FLODROT.id() {
            other_item = item2;
        } else if item2.get_catalog_id(cx)? == ItemId::BIGGUM_FLODROT.id() {
            other_item = item1;
        } else {
            return Ok(false);
        }
        return Ok(data_conversions::in_array(
            cx,
            Some(Arr::of(CombatOdyssey::BIGGUM_FAVORITE_FOOD)),
            other_item.get_catalog_id(cx)?,
        )?);
    }
}
impl UseNpcTrigger for CombatOdyssey {
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            rune_script::npcsay(cx, &["Biggum's favourite!"]).await?;
            rune_script::mes(cx, &["Biggum gobbles up the meat quickly"])?;
            rune_script::remove(cx, item.get_catalog_id(cx)?, 1)?;
            Ok(())
        })
    }
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::BIGGUM_FLODROT.id())
            && data_conversions::in_array(
                cx,
                Some(Arr::of(CombatOdyssey::BIGGUM_FAVORITE_FOOD)),
                item.get_catalog_id(cx)?,
            )?);
    }
}
impl UsePlayerTrigger for CombatOdyssey {
    fn on_use_player<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        other_player: Player,
        item: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // staff_item_biggum off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
            if player.is_mod(cx)? && staff_rank::item(cx, player, "biggum")? {
                self.developer_options(cx, player, other_player).await?;
            }
            Ok(())
        })
    }
    fn block_use_player(&self, cx: &Cx, player: Player, other_player: Player, item: Item) -> Result<bool> {
        // staff_item_biggum off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
        return Ok(((item.get_catalog_id(cx)? == ItemId::BIGGUM_FLODROT.id()) && player.is_mod(cx)?)
            && staff_rank::item(cx, player, "biggum")?);
    }
}
