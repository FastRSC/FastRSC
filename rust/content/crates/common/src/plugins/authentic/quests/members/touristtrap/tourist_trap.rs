// Translated from fastrsc/content/plugins/authentic/quests/members/touristtrap/TouristTrap.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::shared::constants::quest::Quest;
use crate::plugins::shared::constants::quest::QuestStatics;
use crate::plugins::shared::model::quest_reward::QuestReward;
use crate::plugins::shared::model::xp_reward::XPReward;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::constants::skill::Skill;
use fastrsc_content_api::api::event::rsc::duplication_strategy::DuplicationStrategy;
use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::npc::npc_interaction::NpcInteraction;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::chat_message::ChatMessage;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::addnpc_world_i32_i32_i32;
use fastrsc_content_api::api::plugins::functions::changenpc;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::do_gate_player_game_object;
use fastrsc_content_api::api::plugins::functions::do_tent_door;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::lowestnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npc_yell;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::player_range_npc_trigger::PlayerRangeNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_npc_trigger::SpellNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::string_util;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `TouristTrap` that are no constants, one set per world.
pub struct TouristTrapStatics {
    pub logger: Field<Logger>,
}
impl Statics for TouristTrapStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"TouristTrap".to_string())?;
        Ok(TouristTrapStatics { logger: Field::new(st_logger) })
    }
}
pub struct TouristTrap {
    me: Weak<TouristTrap>,
    pub wield_pos: Field<List<i32>>,
    pub allowed: Field<List<i32>>,
    // points player may be left of in the desert
    pub desert_tp_points: Field<Arr<Point>>,
}
impl TouristTrap {
    /// Player isWielding
    pub const RESTRICTED: &'static [i32] = &[0, 1, 3, 4, 5, 6, 7, 9];
    pub const ALLOW: &'static [i32] = &[
        ItemId::DESERT_ROBE.id(),
        ItemId::DESERT_SHIRT.id(),
        ItemId::METAL_KEY.id(),
        ItemId::SLAVES_ROBE_BOTTOM.id(),
        ItemId::SLAVES_ROBE_TOP.id(),
    ];
    /// Quest Objects
    pub const STONE_GATE: i32 = 916;
    pub const IRON_GATE: i32 = 932;
    pub const JAIL_DOOR: i32 = 177;
    pub const WINDOW: i32 = 178;
    pub const ROCK_1: i32 = 953;
    pub const WOODEN_DOORS: i32 = 958;
    pub const DESK: i32 = ItemId::SLAVES_ROBE_TOP.id();
    pub const BOOKCASE: i32 = 1004;
    pub const CAPTAINS_CHEST: i32 = 1005;
    /// Quest WallObjects
    pub const TENT_DOOR_1: i32 = 198;
    pub const TENT_DOOR_2: i32 = 196;
    pub const CAVE_JAIL_DOOR: i32 = 180;
    pub const STURDY_IRON_GATE: i32 = 200;
    /// {@code ItemId.FULL_WATER_SKIN} to {@code WATER_SKIN_MOUTHFUL_LEFT}: a water skin with water in it.
    pub const WATER_SKINS: &'static [i32] = &[
        ItemId::FULL_WATER_SKIN.id(),
        ItemId::WATER_SKIN_MOSTLY_FULL.id(),
        ItemId::WATER_SKIN_MOSTLY_EMPTY.id(),
        ItemId::WATER_SKIN_MOUTHFUL_LEFT.id(),
    ];
    /// The player's count of the guards' punishments after insulting the mercenary captain (U190).
    pub const CAPTAIN_PUNISHMENTS: &'static str = "captain_punishments";
    pub fn new(cx: &Cx) -> Result<Rc<TouristTrap>> {
        #[allow(unused_mut)]
        let mut this_wield_pos: List<i32> = List::new();
        #[allow(unused_mut)]
        let mut this_allowed: List<i32> = List::new();
        #[allow(unused_mut)]
        let mut this_desert_tp_points: Arr<Point> = arr![
            Point::new(cx, 121, 743)?,
            Point::new(cx, 135, 775)?,
            Point::new(cx, 121, 803)?,
            Point::new(cx, 102, 775)?,
            Point::new(cx, 93, 765)?,
        ];
        Ok(Rc::new_cyclic(|me| TouristTrap {
            me: me.clone(),
            wield_pos: Field::new(this_wield_pos),
            allowed: Field::new(this_allowed),
            desert_tp_points: Field::new(this_desert_tp_points),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<TouristTrap> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn irena_dialogue(&self, cx: &Cx, player: Player, npc: Npc, c_id: i32) -> Result<()> {
        if npc.get_id(cx)? == NpcId::IRENA.id() {
            if c_id == (-1) {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        mes(cx, &["Irena seems to be very upset and cries as you start to approach her."])?;
                        delay(cx, 3).await?;
                        npcsay(cx, Some(player), Some(npc), &["Boo hoo, oh dear, my only daughter...."]).await?;
                        let menu: i32 =
                            multi(cx, player, Some(npc), &["What's the matter?", "Cheer up, it might never happen."])
                                .await?;
                        if menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Oh dear...my daughter, Ana, has gone missing in the desert.",
                                    "I fear that she is lost, or perhaps...*sob* even worse.",
                                ],
                            )
                            .await?;
                            let matter_menu: i32 = multi(
                                cx,
                                player,
                                Some(npc),
                                &[
                                    "When did she go into the desert?",
                                    "What did she go into the desert for?",
                                    "Is there a reward if I get her back?",
                                ],
                            )
                            .await?;
                            if matter_menu == 0 {
                                Box::pin(self.irena_dialogue(cx, player, npc, Irene::WHENDIDSHEGO)).await?;
                            } else if matter_menu == 1 {
                                Box::pin(self.irena_dialogue(cx, player, npc, Irene::WHATDIDSHEGO)).await?;
                            } else if matter_menu == 2 {
                                Box::pin(self.irena_dialogue(cx, player, npc, Irene::REWARD)).await?;
                            }
                        } else if menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "It may already have happened you thoughtless oaf!",
                                    "My daughter, Ana, could be dead or dying in the desert!!!",
                                ],
                            )
                            .await?;
                            let new_menu: i32 = multi(
                                cx,
                                player,
                                Some(npc),
                                &[
                                    "When did she go into the desert?",
                                    "What did she go into the desert for?",
                                    "Is there a reward if I get her back?",
                                ],
                            )
                            .await?;
                            if new_menu == 0 {
                                Box::pin(self.irena_dialogue(cx, player, npc, Irene::WHENDIDSHEGO)).await?;
                            } else if new_menu == 1 {
                                Box::pin(self.irena_dialogue(cx, player, npc, Irene::WHATDIDSHEGO)).await?;
                            } else if new_menu == 2 {
                                Box::pin(self.irena_dialogue(cx, player, npc, Irene::REWARD)).await?;
                            }
                        }
                    }
                    1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Please bring my daughter back to me.",
                                "She is most likely lost in the Desert somewhere.",
                                "I miss her so much....",
                                "Wahhhhh!",
                                "*Sob*",
                            ],
                        )
                        .await?;
                    }
                    9 => {
                        if !player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::ANA_IN_A_BARREL.id(),
                            Some(false),
                        )? {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Please bring my daughter back to me.",
                                    "She is most likely lost in the Desert somewhere.",
                                    "I miss her so much....",
                                    "Wahhhhh!",
                                    "*Sob*",
                                ],
                            )
                            .await?;
                        } else {
                            npcsay(cx, Some(player), Some(npc), &["Hey, great you've found Ana!"]).await?;
                            mes(cx, &["You show Irena the barrel with Ana in it."])?;
                            delay(cx, 3).await?;
                            // Ana in the barrel may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::ANA_IN_A_BARREL.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 10)?;
                            let ana: Option<Npc> = addnpc(
                                cx,
                                player.get_world(cx)?,
                                NpcId::ANA.id(),
                                player.get_x(cx)?,
                                player.get_y(cx)?,
                                60000,
                            )?;
                            nn(&ana)?.teleport(cx, player.get_x(cx)?, player.get_y(cx)? + 1)?;
                            if ana.is_some() {
                                delay_none(cx).await?;
                                player.message(cx, Some("@gre@Ana: Hey great, there's my Mum!"))?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    ana,
                                    &[
                                        "Great! Thanks for getting me out of that mine!",
                                        "And that barrel wasn't too bad anyway!",
                                        "Pop by again sometime, I'm sure we'll have a barrel of laughs!",
                                        "Oh! I nearly forgot, here's a key I found in the tunnels.",
                                        "It might be of some use to you, not sure what it opens.",
                                    ],
                                )
                                .await?;
                                give(cx, Some(player), ItemId::WROUGHT_IRON_KEY.id(), 1)?;
                                mes(cx, &["Ana spots Irena and waves..."])?;
                                delay(cx, 3).await?;
                                npcsay(cx, Some(player), ana, &["Hi Mum!", "Sorry, I have to go now!"]).await?;
                                nn(&ana)?.remove(cx)?;
                            }
                            npcsay(cx, Some(player), Some(npc), &["Hi Ana!"]).await?;
                            self.reward_menu(cx, player, Some(npc), true).await?;
                            player.get_cache(cx)?.remove(cx, Some("tried_ana_barrel"))?;
                        }
                    }
                    10 => {
                        if player.get_cache(cx)?.has_key(cx, Some("advanced1"))? {
                            self.last_reward_menu(cx, player, Some(npc), true).await?;
                        } else {
                            self.reward_menu(cx, player, Some(npc), true).await?;
                        }
                    }
                    -1 => {
                        player.message(cx, Some("Irena seems happy now that her daugher has returned home."))?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Thanks so much for returning my daughter to me.",
                                "I expect that she will go on another trip soon though.",
                                "She is the adventurous type...a bit like yourself really!",
                                "Ok, see you around then!",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("Irena goes back to work."))?;
                    }
                    _ => {}
                }
            }
            match c_id {
                Irene::WHENDIDSHEGO => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "*Sob*",
                            "She went in there just a few days ago, ",
                            "She said she would be back yesterday.",
                            "And she's not...",
                        ],
                    )
                    .await?;
                    let menu: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "What did she go into the desert for?",
                            "Is there a reward if I get her back?",
                            "I'll look for your daughter.",
                        ],
                    )
                    .await?;
                    if menu == 0 {
                        Box::pin(self.irena_dialogue(cx, player, npc, Irene::WHATDIDSHEGO)).await?;
                    } else if menu == 1 {
                        Box::pin(self.irena_dialogue(cx, player, npc, Irene::REWARD)).await?;
                    } else if menu == 2 {
                        Box::pin(self.irena_dialogue(cx, player, npc, Irene::LOOKFORDAUGHTER)).await?;
                    }
                }
                Irene::WHATDIDSHEGO => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "She was just travelling, a tourist you might say.",
                            "*Sob* She said she would be safe and now she could be..",
                        ],
                    )
                    .await?;
                    player.message(cx, Some("Irena's bottom lip trembles a little."))?;
                    npcsay(cx, Some(player), Some(npc), &["*Whhhhhaaaaa*"]).await?;
                    player.message(cx, Some("Irena cries her heart out in front of you."))?;
                    let menu_what: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "When did she go into the desert?",
                            "Is there a reward if I get her back?",
                            "I'll look for your daughter.",
                        ],
                    )
                    .await?;
                    if menu_what == 0 {
                        Box::pin(self.irena_dialogue(cx, player, npc, Irene::WHENDIDSHEGO)).await?;
                    } else if menu_what == 1 {
                        Box::pin(self.irena_dialogue(cx, player, npc, Irene::REWARD)).await?;
                    } else if menu_what == 2 {
                        Box::pin(self.irena_dialogue(cx, player, npc, Irene::LOOKFORDAUGHTER)).await?;
                    }
                }
                Irene::REWARD => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            Some(player.get_text(cx, "TouristTrapIreneWellYesYoullHaveMyGratitude")?),
                            Some("And I'm sure that Ana will also be very pleased!".to_string()),
                            Some("And I may see if I can get a small reward together...".to_string()),
                            Some("But I cannot promise anything.".to_string()),
                            Some("So does that mean that you'll look for her then?".to_string()),
                        ],
                    )
                    .await?;
                    let reward_menu: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &["Oh, Ok, I'll get your daughter back for you.", "No, sorry, I'm just too busy!"],
                    )
                    .await?;
                    if reward_menu == 0 {
                        Box::pin(self.irena_dialogue(cx, player, npc, Irene::GETBACKDAUGHTER)).await?;
                    } else if reward_menu == 1 {
                        npcsay(cx, Some(player), Some(npc), &["Oh really, can't I persuade you in anyway?"]).await?;
                    }
                }
                Irene::LOOKFORDAUGHTER => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "That would be very good of you.",
                            "You would have the gratitude of a very loving mother.",
                            "Are you sure you want to take on that responsibility?",
                        ],
                    )
                    .await?;
                    let look_menu: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &["Oh, Ok, I'll get your daughter back for you.", "No, sorry, I'm just too busy!"],
                    )
                    .await?;
                    if look_menu == 0 {
                        Box::pin(self.irena_dialogue(cx, player, npc, Irene::GETBACKDAUGHTER)).await?;
                    } else if look_menu == 1 {
                        npcsay(cx, Some(player), Some(npc), &["Oh really, can't I persuade you in anyway?"]).await?;
                    }
                }
                Irene::GETBACKDAUGHTER => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "That would be great!",
                            "That's really very nice of you!",
                            "She was wearing a red silk scarf when she left.",
                        ],
                    )
                    .await?;
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?;
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub async fn last_reward_menu(
        &self,
        cx: &Cx,
        player: Player,
        npc: Option<Npc>,
        show_irena_dialogue: bool,
    ) -> Result<()> {
        if show_irena_dialogue {
            npcsay(
                cx,
                Some(player),
                npc,
                &[
                    "Thank you very much for returning my daughter to me.",
                    "I'm really very grateful...",
                    "I would like to reward you for your bravery and daring.",
                    "I can offer you increased knowledge in one of the following areas.",
                ],
            )
            .await?;
        }
        let orig_xp_reward: Rc<XPReward> =
            nn(&nn(&cx.statics::<QuestStatics>()?.tourist_trap.get().reward(cx)?)?.get_xp_rewards(cx)?)?.get(0)?;
        let mut xp_reward: Rc<XPReward>;
        let last_reward_menu: i32 =
            multi_player_npc_bool_strs(cx, player, npc, false, &["Fletching.", "Agility.", "Smithing.", "Thieving"])
                .await?;
        //do not send over
        if last_reward_menu == 0 {
            Box::pin(self.skill_reward(cx, player, npc, skill::fletching(cx)?, false)).await?;
        } else if last_reward_menu == 1 {
            Box::pin(self.skill_reward(cx, player, npc, skill::agility(cx)?, false)).await?;
        } else if last_reward_menu == 2 {
            Box::pin(self.skill_reward(cx, player, npc, skill::smithing(cx)?, false)).await?;
        } else if last_reward_menu == 3 {
            Box::pin(self.skill_reward(cx, player, npc, skill::thieving(cx)?, false)).await?;
        }
        Ok(())
    }
    pub async fn reward_menu(
        &self,
        cx: &Cx,
        player: Player,
        npc: Option<Npc>,
        show_irena_dialogue: bool,
    ) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            npc,
            &[
                "Thank you very much for returning my daughter to me.",
                "I'm really very grateful...",
                "I would like to reward you for your bravery and daring.",
                "I can offer you increased knowledge in two of the following areas.",
            ],
        )
        .await?;
        let reward_menu: i32 =
            multi_player_npc_bool_strs(cx, player, npc, false, &["Fletching.", "Agility.", "Smithing.", "Thieving"])
                .await?;
        //do not send over
        if reward_menu == 0 {
            self.skill_reward(cx, player, npc, skill::fletching(cx)?, true).await?;
        } else if reward_menu == 1 {
            self.skill_reward(cx, player, npc, skill::agility(cx)?, true).await?;
        } else if reward_menu == 2 {
            self.skill_reward(cx, player, npc, skill::smithing(cx)?, true).await?;
        } else if reward_menu == 3 {
            self.skill_reward(cx, player, npc, skill::thieving(cx)?, true).await?;
        }
        Ok(())
    }
    pub async fn skill_reward(
        &self,
        cx: &Cx,
        player: Player,
        npc: Option<Npc>,
        skill: Skill,
        is_first: bool,
    ) -> Result<()> {
        let orig_xp_reward: Rc<XPReward> =
            nn(&nn(&cx.statics::<QuestStatics>()?.tourist_trap.get().reward(cx)?)?.get_xp_rewards(cx)?)?.get(0)?;
        let xp_reward: Rc<XPReward> = orig_xp_reward.copy_to(cx, skill)?;
        inc_stat(
            cx,
            player,
            nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
            xp_reward.get_base_xp(cx)?,
            xp_reward.get_var_xp(cx)?,
        )?;
        mes(
            cx,
            &[format!(
                "You advance your stat in {}.",
                jstr(&string_util::convert_to_title_case(cx, Some(&skill.name(cx)?))?)
            )
            .as_str()],
        )?;
        delay(cx, 3).await?;
        if !is_first {
            player.send_quest_complete(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP).await?;
            if player.get_cache(cx)?.has_key(cx, Some("advanced1"))? {
                player.get_cache(cx)?.remove(cx, Some("advanced1"))?;
            }
        } else {
            mes(cx, &["Ok, now choose your second skil."])?;
            delay(cx, 3).await?;
            if !player.get_cache(cx)?.has_key(cx, Some("advanced1"))? {
                player.get_cache(cx)?.store(cx, Some("advanced1"), true)?;
            }
            Box::pin(self.last_reward_menu(cx, player, npc, false)).await?;
        }
        Ok(())
    }
    /// Captain Siad's guards search the player and put it in the cell; with {@code attacks}, the captain attacks a tick after the search.
    pub async fn siad_punishes(&self, cx: &Cx, player: Player, npc: Option<Npc>, attacks: bool) -> Result<()> {
        // a deliberate deviation (design §2, U188)
        // The search, only with a key held, and Jagex's pacing: the next line two ticks after the search's,
        // the beating two after it, the cell's line four after that, and the cell with it.
        if TouristTrap::holds_a_key(cx, player)? {
            mes(cx, &["The Guards search you!"])?;
            delay(cx, if attacks { 1 } else { 2 }).await?;
            if attacks {
                nn(&npc)?.start_combat(cx, Some(player.into()))?;
                delay(cx, 1).await?;
            }
            TouristTrap::guards_take_keys(cx, player)?;
        } else if attacks {
            nn(&npc)?.start_combat(cx, Some(player.into()))?;
        }
        mes(cx, &["Some guards rush to help the captain."])?;
        delay(cx, 2).await?;
        mes(cx, &["You are roughed up a bit by the guards as you're manhandlded into a cell."])?;
        delay(cx, 4).await?;
        player.damage(cx, 7)?;
        mes(cx, &["@yel@Guards: Into the cell you go! I hope this teaches you a lesson."])?;
        player.teleport(cx, 89, 801)?;
        Ok(())
    }
    /// "Guards! Guards!" as Jagex's attacked guards said it (U188): the line, the attack a tick on, two ticks more to the
    /// search; upstream's {@code npcsay} waits three ticks before the attack.
    pub async fn guards_attacked(cx: &Cx, player: Player, speaker: Option<Npc>, attacker: Option<Npc>) -> Result<()> {
        if !player.in_combat(cx)? {
            NpcInteraction::set_interactions(cx, speaker, Some(player), NpcInteraction::NPC_TALK_TO)?;
        }
        nn(&speaker)?.get_update_flags(cx)?.set_chat_message(
            cx,
            Some(ChatMessage::new(cx, speaker.map(Into::into), "Guards! Guards!", Some(player.into()))?),
        )?;
        delay(cx, 1).await?;
        nn(&attacker)?.start_combat(cx, Some(player.into()))?;
        delay(cx, 2).await?;
        Ok(())
    }
    /// The water taken in the desert as Jagex's took it (U190): in the teleport's tick, every water skin with water in it,
    /// one empty water skin given back, and a guard at the player's tile says "You won't be needing that water any
    /// more!", "The guards throw your water away..." two ticks after its line's wait, then two more; the guard, returned,
    /// leaves with the cart's line. Upstream takes a bowl of water only, before the teleport (`TouristTrap.java:543-548`),
    /// and says its line from the guard left at the camp; the bowl is taken here too, though no recording holds one.
    /// Null when there is no water.
    pub async fn take_the_water(cx: &Cx, player: Player) -> Result<Option<Npc>> {
        let mut skins: bool = false;
        for skin in Arr::of(TouristTrap::WATER_SKINS).to_vec() {
            while player.get_carried_items(cx)?.has_catalog_id(cx, skin, Some(false))? {
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, skin)?))?;
                skins = true;
            }
        }
        let bowl: bool = player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BOWL_OF_WATER.id(), Some(false))?;
        if (!skins) && (!bowl) {
            return Ok(None);
        }
        if bowl {
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BOWL_OF_WATER.id())?))?;
        }
        if skins {
            give(cx, Some(player), ItemId::EMPTY_WATER_SKIN.id(), 1)?;
        }
        let guard: Option<Npc> = addnpc_world_i32_i32_i32(
            cx,
            player.get_world(cx)?,
            NpcId::DRAFT_MERCENARY_GUARD.id(),
            player.get_x(cx)?,
            player.get_y(cx)?,
        )?;
        npcsay(cx, Some(player), guard, &["You won't be needing that water any more!"]).await?;
        delay(cx, 2).await?;
        mes(cx, &["The guards throw your water away..."])?;
        delay(cx, 2).await?;
        return Ok(guard);
    }
    pub fn holds_a_key(cx: &Cx, player: Player) -> Result<bool> {
        return Ok(player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CELL_DOOR_KEY.id(), Some(false))?
            || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::METAL_KEY.id(), Some(false))?);
    }
    /// The guards' search as Jagex's ran it (U188): only of a player holding a key, "The Guards search you!", two ticks,
    /// then the keys; of a player holding none, nothing, and the scene goes on at once. Upstream's searches say their
    /// line whatever is held and wait three ticks.
    pub async fn guards_search(cx: &Cx, player: Player) -> Result<()> {
        if !TouristTrap::holds_a_key(cx, player)? {
            return Ok(());
        }
        mes(cx, &["The Guards search you!"])?;
        delay(cx, 2).await?;
        TouristTrap::guards_take_keys(cx, player)?;
        Ok(())
    }
    pub fn guards_take_keys(cx: &Cx, player: Player) -> Result<()> {
        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CELL_DOOR_KEY.id(), Some(false))?
            && (data_conversions::random(cx, 0, 5)? == 0)
        {
            player.message(cx, Some("The guards find the cell door key and remove it!"))?;
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::CELL_DOOR_KEY.id())?))?;
        }
        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::METAL_KEY.id(), Some(false))?
            && (data_conversions::random(cx, 0, 3)? == 0)
        {
            player.message(cx, Some("The guards find the main gate key and remove it!"))?;
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::METAL_KEY.id())?))?;
        }
        Ok(())
    }
    pub async fn mercenary_dialogue(&self, cx: &Cx, player: Player, npc: Option<Npc>, c_id: i32) -> Result<()> {
        if nn(&npc)?.get_id(cx)? == NpcId::MERCENARY.id() {
            if c_id == (-1) {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::METAL_KEY.id(), Some(false))? {
                            npcsay(cx, Some(player), npc, &["Move along now..we've had enough of your sort!"]).await?;
                            return Ok(());
                        }
                        npcsay(cx, Some(player), npc, &["Yeah, what do you want?"]).await?;
                        let menu: i32 =
                            multi(cx, player, npc, &["What is this place?", "What are you guarding?"]).await?;
                        if menu == 0 {
                            Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::PLACE_START)).await?;
                        } else if menu == 1 {
                            Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::GUARDING_FIRST)).await?;
                        }
                    }
                    1 | 2 | 3 | 4 | 5 => {
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::METAL_KEY.id(), Some(false))?
                            || nn(&player.get_location(cx)?)?.in_tourist_trap_cave(cx)?
                        {
                            npcsay(cx, Some(player), npc, &["Move along now..we've had enough of your sort!"]).await?;
                            return Ok(());
                        }
                        if ((player.get_quest_stage_quest_interface(cx, self.rc())? == 1)
                            && player.get_cache(cx)?.has_key(cx, Some("first_kill_captn"))?)
                            && player.get_cache(cx)?.get_boolean(cx, Some("first_kill_captn"))?
                        {
                            //dialogue only on stage 1
                            //talking after captain is killed -> special dialogue bet and sets false flag
                            let mut completed: bool = false;
                            if !player.get_cache(cx)?.has_key(cx, Some("mercenary_bet"))? {
                                npcsay(
                                    cx,
                                    Some(player),
                                    npc,
                                    &[
                                        "Well, you've killed our Captain.",
                                        "I guess you've proved yourself in combat.",
                                        "However, you've left a horrible mess now.",
                                        "And it's gonna cost you for us to clean it up.",
                                        "Let's say 20 gold and we won't have to get rough with you?",
                                    ],
                                )
                                .await?;
                                let opts: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    npc,
                                    false,
                                    &[
                                        "Yeah, ok, I'll give you 20 gold.",
                                        "I'll give you 15, that's all you're gettin'",
                                        "You can whistle for you money, I'll take you all on.",
                                    ],
                                )
                                .await?;
                                //do not send over
                                if opts == 0 {
                                    say(cx, Some(player), npc, &["Yeah, ok, I'll give you 20 gold."]).await?;
                                    if ifheld(cx, player, ItemId::COINS.id(), 20)? {
                                        let _ = player
                                            .get_carried_items(cx)?
                                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 20)?))?;
                                        npcsay(cx, Some(player), npc, &["Good! Seeya, we have some cleaning to do."])
                                            .await?;
                                        completed = true;
                                    } else {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            npc,
                                            &["You don't have the gold and now we're gonna teach you a lesson."],
                                        )
                                        .await?;
                                        mes(cx, &["The Guards search you!"])?;
                                        delay(cx, 3).await?;
                                        Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::LEAVE_DESERT))
                                            .await?;
                                        completed = true;
                                    }
                                } else if opts == 1 {
                                    say(cx, Some(player), npc, &["I'll give you 15, that's all you're gettin'"])
                                        .await?;
                                    if ifheld(cx, player, ItemId::COINS.id(), 15)? {
                                        let _ = player
                                            .get_carried_items(cx)?
                                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 15)?))?;
                                        npcsay(
                                            cx,
                                            Some(player),
                                            npc,
                                            &["Ok, we'll take fifteen, you push a hard bargain!"],
                                        )
                                        .await?;
                                        completed = true;
                                    } else {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            npc,
                                            &["You don't have the gold and now we're gonna teach you a lesson."],
                                        )
                                        .await?;
                                        mes(cx, &["The Guards search you!"])?;
                                        delay(cx, 3).await?;
                                        Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::LEAVE_DESERT))
                                            .await?;
                                        completed = true;
                                    }
                                } else if opts == 2 {
                                    say(
                                        cx,
                                        Some(player),
                                        npc,
                                        &["You can whistle for your money, I'll take you all on."],
                                    )
                                    .await?;
                                    npcsay(cx, Some(player), npc, &["Ok, that's it, we're gonna teach you a lesson."])
                                        .await?;
                                    mes(cx, &["The Guards search you!"])?;
                                    delay(cx, 3).await?;
                                    Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::LEAVE_DESERT)).await?;
                                    completed = true;
                                }
                            } else {
                                say(cx, Some(player), npc, &["Hey, I've come to collect my bet!"]).await?;
                                npcsay(cx, Some(player), npc, &["Well, I guess congratulations are in order."]).await?;
                                say(cx, Some(player), npc, &["Thanks!"]).await?;
                                npcsay(cx, Some(player), npc, &["And we'll only charge the paltry sum of..erm..."])
                                    .await?;
                                mes(cx, &["The guards starts to do some mental calculations..."])?;
                                delay(cx, 3).await?;
                                mes(cx, &["You can see his brow furrow and he starts to sweat profusely"])?;
                                delay(cx, 3).await?;
                                match player.get_cache(cx)?.get_int(cx, "mercenary_bet")? {
                                    5 => {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            npc,
                                            &["Five gold for cleaning up the mess.", "You have won 1 Gold piece!"],
                                        )
                                        .await?;
                                        give(cx, Some(player), ItemId::COINS.id(), 1)?;
                                    }
                                    10 => {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            npc,
                                            &["10 gold for cleaning up the mess.", "You have won 2 Gold pieces!"],
                                        )
                                        .await?;
                                        give(cx, Some(player), ItemId::COINS.id(), 2)?;
                                    }
                                    15 => {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            npc,
                                            &["15 gold for cleaning up the mess.", "You have won 4 Gold pieces!"],
                                        )
                                        .await?;
                                        give(cx, Some(player), ItemId::COINS.id(), 4)?;
                                    }
                                    20 => {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            npc,
                                            &["20 gold for cleaning up the mess.", "You have won 10 Gold pieces!"],
                                        )
                                        .await?;
                                        give(cx, Some(player), ItemId::COINS.id(), 10)?;
                                    }
                                    _ => {}
                                }
                                npcsay(cx, Some(player), npc, &["Well done..!", "Ha, ha, ha ha!"]).await?;
                                player.message(cx, Some("The guards walk off chuckling to themselves."))?;
                                completed = true;
                            }
                            if completed {
                                player.get_cache(cx)?.store(cx, Some("first_kill_captn"), false)?;
                            }
                            return Ok(());
                        }
                        npcsay(cx, Some(player), npc, &["Yeah, what do you want?"]).await?;
                        let option: i32 = multi(
                            cx,
                            player,
                            npc,
                            &[
                                "What is this place?",
                                "What are you guarding?",
                                "I'm looking for a woman called Ana, have you seen her?",
                            ],
                        )
                        .await?;
                        if option == 0 {
                            Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::PLACE_START)).await?;
                        } else if option == 1 {
                            Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::GUARDING_FIRST)).await?;
                        } else if option == 2 {
                            Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::ANA_FIRST)).await?;
                        }
                    }
                    6 | 7 | 8 | 9 | 10 => {
                        npcsay(cx, Some(player), npc, &["Move along now..we've had enough of your sort!"]).await?;
                    }
                    -1 => {
                        npcsay(cx, Some(player), npc, &["What're you looking at?"]).await?;
                    }
                    _ => {}
                }
            }
            match c_id {
                Mercenary::THROW_PLAYER => {
                    npcsay(
                        cx,
                        Some(player),
                        npc,
                        &[
                            "Don't try to fool me, you don't have five gold coins!",
                            "Before you try to bribe someone, make sure you have the money effendi!",
                        ],
                    )
                    .await?;
                    Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::LEAVE_DESERT)).await?;
                }
                Mercenary::THROW_PRISON => {
                    // a deliberate deviation (design §2, U188)
                    // The search, only with a key held, and Jagex's pacing: the next line two ticks after the search's,
                    // the beating three after it, the cell's line five after that.
                    TouristTrap::guards_search(cx, player).await?;
                    mes(cx, &["More guards rush to catch you."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You are roughed up a bit by the guards as you're manhandlded to a cell."])?;
                    delay(cx, 5).await?;
                    if npc.is_some() {
                        npcsay(cx, Some(player), npc, &["Into the cell you go! I hope this teaches you a lesson."])
                            .await?;
                    }
                    player.teleport(cx, 89, 801)?;
                }
                Mercenary::LEAVE_DESERT => {
                    npcsay(cx, Some(player), npc, &["Guards, guards!"]).await?;
                    if !nn(&npc)?.in_combat(cx)? {
                        nn(&npc)?.set_chasing(cx, Some(player))?;
                    }
                    mes(cx, &["Nearby guards quickly grab you and rough you up a bit."])?;
                    // a deliberate deviation (design §2, U190)
                    // Jagex's pacing, two ticks, and the cart's line, with the player in the desert.
                    delay(cx, 2).await?;
                    npcsay(cx, Some(player), npc, &["Let's see how good you are with desert survival techniques!"])
                        .await?;
                    mes(cx, &["You're bundled into the back of a cart and blindfolded..."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["Sometime later you wake up in the desert."])?;
                    delay(cx, 2).await?;
                    let desert_loc: Point = self.desert_tp_points.get().get(
                        nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, self.desert_tp_points.get().len())?,
                    )?;
                    player.teleport(cx, desert_loc.get_x(cx)?, desert_loc.get_y(cx)?)?;
                    let water_guard: Option<Npc> = TouristTrap::take_the_water(cx, player).await?;
                    mes(cx, &["The guards move off in the cart leaving you stranded in the desert."])?;
                    if water_guard.is_some() {
                        nn(&water_guard)?.remove(cx)?;
                    }
                }
                Mercenary::PLACE_START => {
                    npcsay(cx, Some(player), npc, &["It's none of your business now get lost."]).await?;
                    let menu: i32 =
                        multi(cx, player, npc, &["Perhaps five gold coins will make it my business?", "Ok, thanks."])
                            .await?;
                    if menu == 0 {
                        npcsay(cx, Some(player), npc, &["It certainly will!"]).await?;
                        if ifheld(cx, player, ItemId::COINS.id(), 5)? {
                            player.message(cx, Some("The guard takes the five gold coins."))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 5)?))?;
                            npcsay(cx, Some(player), npc, &["Now then, what did you want to know?"]).await?;
                            let second_menu: i32 =
                                multi(cx, player, npc, &["What is this place?", "What are you guarding?"]).await?;
                            if second_menu == 0 {
                                Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::PLACE_SECOND)).await?;
                            } else if second_menu == 1 {
                                Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::GUARDING_SECOND)).await?;
                            }
                        } else {
                            Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::THROW_PLAYER)).await?;
                        }
                    } else if menu == 1 {
                        npcsay(cx, Some(player), npc, &["Yeah, whatever!"]).await?;
                    }
                }
                Mercenary::PLACE_SECOND => {
                    npcsay(
                        cx,
                        Some(player),
                        npc,
                        &[
                            "It's just a mining camp. Prisoners are sent here from Al Kharid.",
                            "They serve out their sentence by mining.",
                            "Most prisoners will end their days here, surrounded by desert.",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), npc, &["So you could almost say that they got their... 'just desserts'"])
                        .await?;
                    npcsay(cx, Some(player), npc, &["You could say that..."]).await?;
                    mes(cx, &["There is an awkward pause"])?;
                    delay(cx, 3).await?;
                    npcsay(cx, Some(player), npc, &["But it wouldn't be very funny."]).await?;
                    mes(cx, &["There is another awkward pause."])?;
                    delay(cx, 3).await?;
                    say(
                        cx,
                        Some(player),
                        npc,
                        &["When they talk about the silence of the desert,", "this must be what they mean."],
                    )
                    .await?;
                    player.message(cx, Some("The guard starts losing interest in the conversation."))?;
                    let options: i32 =
                        multi(cx, player, npc, &["Can I take a look around the place?", "Ok thanks."]).await?;
                    if options == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            npc,
                            &[
                                "Not really. The Captain won't let you in the compound.",
                                "He's the only one who has the key to the gate.",
                                "And if you talk to him, he'll probably just order us to kill you.",
                                "Unless...",
                            ],
                        )
                        .await?;
                        let new_menu: i32 = multi(
                            cx,
                            player,
                            npc,
                            &["Does the Captain order you to kill a lot of people?", "Unless what?"],
                        )
                        .await?;
                        if new_menu == 0 {
                            Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::ORDER_KILL_PEOPLE)).await?;
                        } else if new_menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                npc,
                                &[
                                    "Unless he has a use for you.",
                                    "He's been trying to track down a someone called 'Al Zaba Bhasim'.",
                                    "You could offer to catch him and that might put you in his good books?",
                                ],
                            )
                            .await?;
                            let tenth_menu: i32 =
                                multi(cx, player, npc, &["Where would I find this Al Zaba Bhasim?", "Ok thanks."])
                                    .await?;
                            if tenth_menu == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    npc,
                                    &[
                                        "Well, he could be anywhere, he's a nomadic desert dweller.",
                                        "However, he is frequently to be found to the west in the ",
                                        "hospitality of the tenti's.",
                                    ],
                                )
                                .await?;
                                let eleventh_menu: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    npc,
                                    false,
                                    &["The Tenti's, who are they?", "Ok thanks."],
                                )
                                .await?;
                                //do not send over
                                if eleventh_menu == 0 {
                                    say(cx, Some(player), npc, &["The Tenti's, who are they?"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        npc,
                                        &[
                                            "Well, we're not really sure what they're proper name is.",
                                            "But they live in tents so we call them the 'Tenti's'.",
                                        ],
                                    )
                                    .await?;
                                    let twelft_menu: i32 = multi_player_npc_bool_strs(
                                        cx,
                                        player,
                                        npc,
                                        false,
                                        &["Ok thanks.", "Is Al Zaba Bhasim very tough?"],
                                    )
                                    .await?;
                                    //do not send over
                                    if twelft_menu == 0 {
                                        say(cx, Some(player), npc, &["Ok, thanks."]).await?;
                                        npcsay(cx, Some(player), npc, &["Yeah, whatever!"]).await?;
                                    } else if twelft_menu == 1 {
                                        say(cx, Some(player), npc, &["Is Al Zaba Bhasim very tough?"]).await?;
                                        npcsay(
                                            cx,
                                            Some(player),
                                            npc,
                                            &[
                                                "Well, I'm not sure, but by all accounts, he is a slippery fellow.",
                                                "The Captain has been trying to capture him for years.",
                                                "A bit of a waste of time if you ask me.",
                                                "Anyway, I have to get going, I do have work to do.",
                                            ],
                                        )
                                        .await?;
                                        player.message(cx, Some("The guard walks off."))?;
                                    }
                                } else if eleventh_menu == 1 {
                                    say(cx, Some(player), npc, &["Ok, thanks."]).await?;
                                    npcsay(cx, Some(player), npc, &["Yeah, whatever!"]).await?;
                                }
                            } else if tenth_menu == 1 {
                                npcsay(cx, Some(player), npc, &["Yeah, whatever!"]).await?;
                            }
                        }
                    } else if options == 1 {
                        npcsay(cx, Some(player), npc, &["Yeah, whatever!"]).await?;
                    }
                }
                Mercenary::ORDER_KILL_PEOPLE => {
                    player.message(cx, Some("The guard snorts."))?;
                    npcsay(
                        cx,
                        Some(player),
                        npc,
                        &[
                            "*Snort*",
                            "Just about anyone who talks to him.",
                            "Unless he has a use for you, he'll probably just order us to kill you.",
                            "And it's such a horrible job cleaning up the mess afterwards.",
                        ],
                    )
                    .await?;
                    let sixth_menu: i32 =
                        multi(cx, player, npc, &["Not to mention the senseless waste of human life.", "Ok thanks."])
                            .await?;
                    if sixth_menu == 0 {
                        npcsay(cx, Some(player), npc, &["Heh?"]).await?;
                        mes(cx, &["The guard looks at you with a confused stare..."])?;
                        delay(cx, 3).await?;
                        let seventh_menu: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            npc,
                            false,
                            &["It doesn't sound as if you respect your Captain much.", "Ok thanks."],
                        )
                        .await?;
                        //do not send over
                        if seventh_menu == 0 {
                            say(cx, Some(player), npc, &["It doesn't sound is if you respect your Captain much."])
                                .await?;
                            npcsay(cx, Some(player), npc, &["Well, to be honest."]).await?;
                            mes(cx, &["The guard looks around conspiratorially."])?;
                            delay(cx, 3).await?;
                            npcsay(
                                cx,
                                Some(player),
                                npc,
                                &[
                                    "We think he's not exactly as brave as he makes out.",
                                    "But we have to follow his orders.",
                                    "If someone called him a coward, ",
                                    "or managed to trick him into a one-on-one duel.",
                                    "Many of us bet that he'll be slaughtered in double quick time.",
                                    "And all the men agreed that they wouldn't intervene.",
                                ],
                            )
                            .await?;
                            let eight_menu: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                npc,
                                false,
                                &["Can I have a bet on that?", "Ok Thanks."],
                            )
                            .await?;
                            //do not send over
                            if eight_menu == 0 {
                                say(cx, Some(player), npc, &["Can I have a bet on that?"]).await?;
                                if player.get_cache(cx)?.has_key(cx, Some("mercenary_bet"))? {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        npc,
                                        &[
                                            "Sorry, we've already taken your bet, wouldn't want any cheating now.",
                                            "Anyway, I have to get back to work. See ya around...",
                                        ],
                                    )
                                    .await?;
                                    return Ok(());
                                }
                                npcsay(
                                    cx,
                                    Some(player),
                                    npc,
                                    &[
                                        "Well, if you think you stand a chance, sure.",
                                        "But remember, if he gives us an order, we have to obey.",
                                    ],
                                )
                                .await?;
                                let ninth_menu: i32 = multi(
                                    cx,
                                    player,
                                    npc,
                                    &[
                                        "I'll bet 5 gold that I win.",
                                        "I'll bet 10 gold that I win.",
                                        "I'll bet 15 gold that I win.",
                                        "I'll bet 20 gold that I win.",
                                        "Ok, thanks.",
                                    ],
                                )
                                .await?;
                                if (ninth_menu >= 0) && (ninth_menu <= 3) {
                                    let mut bet_amount: i32 = 5;
                                    let mut recv_amount: i32 = 6;
                                    if ninth_menu == 0 {
                                        bet_amount = 5;
                                        recv_amount = 6;
                                    } else if ninth_menu == 1 {
                                        bet_amount = 10;
                                        recv_amount = 12;
                                    } else if ninth_menu == 2 {
                                        bet_amount = 15;
                                        recv_amount = 19;
                                    } else if ninth_menu == 3 {
                                        bet_amount = 20;
                                        recv_amount = 30;
                                    }
                                    if ifheld(cx, player, ItemId::COINS.id(), bet_amount)? {
                                        npcsay(cx, Some(player), npc, &["Great, I'll take that bet."]).await?;
                                        player
                                            .message(cx, Some(&format!("You hand over {} gold coins.", bet_amount)))?;
                                        // The coins may be gone by the end of the guard's line, a deliberate deviation (design §2, U179).
                                        if player
                                            .get_carried_items(cx)?
                                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), bet_amount)?))?
                                            == ((-1) as i64)
                                        {
                                            return Ok(());
                                        }
                                        npcsay(
                                            cx,
                                            Some(player),
                                            npc,
                                            &[Some(format!("Ok, if you win, you'll get {}gold back.", recv_amount))],
                                        )
                                        .await?;
                                        player.get_cache(cx)?.set(cx, "mercenary_bet", bet_amount)?;
                                    }
                                    npcsay(
                                        cx,
                                        Some(player),
                                        npc,
                                        &["Anyway, I have to get going, I do have work to do."],
                                    )
                                    .await?;
                                    player.message(cx, Some("The guard walks off."))?;
                                } else if ninth_menu == 4 {
                                    npcsay(cx, Some(player), npc, &["Yeah, whatever!"]).await?;
                                }
                            } else if eight_menu == 1 {
                                say(cx, Some(player), npc, &["Ok, thanks."]).await?;
                                npcsay(cx, Some(player), npc, &["Yeah, whatever!"]).await?;
                            }
                        } else if seventh_menu == 1 {
                            say(cx, Some(player), npc, &["Ok, thanks."]).await?;
                            npcsay(cx, Some(player), npc, &["Yeah, whatever!"]).await?;
                        }
                    } else if sixth_menu == 1 {
                        npcsay(cx, Some(player), npc, &["Yeah, whatever!"]).await?;
                    }
                }
                Mercenary::GUARDING_FIRST => {
                    npcsay(cx, Some(player), npc, &["Get lost before I chop off your head!"]).await?;
                    let chop_menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        npc,
                        false,
                        &["Ok thanks.", "Perhaps these five gold coins will sweeten your mood?"],
                    )
                    .await?;
                    //do not send over
                    if chop_menu == 0 {
                        say(cx, Some(player), npc, &["Ok, thanks."]).await?;
                        npcsay(cx, Some(player), npc, &["Yeah, whatever!"]).await?;
                    } else if chop_menu == 1 {
                        say(cx, Some(player), npc, &["Perhaps these five gold coins will sweeten your mood?"]).await?;
                        if ifheld(cx, player, ItemId::COINS.id(), 5)? {
                            npcsay(cx, Some(player), npc, &["Well, it certainly will help..."]).await?;
                            player.message(cx, Some("The guard takes the five gold coins."))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 5)?))?;
                            npcsay(cx, Some(player), npc, &["Now then, what did you want to know?"]).await?;
                            let know_menu: i32 = multi(
                                cx,
                                player,
                                npc,
                                &[
                                    "What is this place?",
                                    "What are you guarding?",
                                    "I'm looking for a woman called Ana, have you seen her?",
                                ],
                            )
                            .await?;
                            if know_menu == 0 {
                                Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::PLACE_SECOND)).await?;
                            } else if know_menu == 1 {
                                Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::GUARDING_SECOND)).await?;
                            } else if know_menu == 2 {
                                Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::ANA_SECOND)).await?;
                            }
                        } else {
                            Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::THROW_PLAYER)).await?;
                        }
                    }
                }
                Mercenary::GUARDING_SECOND => {
                    npcsay(
                        cx,
                        Some(player),
                        npc,
                        &["Well, if you have to know, we're making sure that no prisoners get out."],
                    )
                    .await?;
                    mes(cx, &["The guard gives you a disaproving look."])?;
                    delay(cx, 3).await?;
                    npcsay(cx, Some(player), npc, &["And to make sure that unauthorised people don't get in."]).await?;
                    mes(cx, &["The guard looks around nervously."])?;
                    delay(cx, 3).await?;
                    npcsay(cx, Some(player), npc, &["You'd better go now before the Captain orders us to kill you."])
                        .await?;
                    let gmenu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        npc,
                        false,
                        &["Does the Captain order you to kill a lot of people?", "Ok Thanks."],
                    )
                    .await?;
                    //do not send over
                    if gmenu == 0 {
                        say(cx, Some(player), npc, &["Does the Captain order you to kill a lot of people?"]).await?;
                        Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::ORDER_KILL_PEOPLE)).await?;
                    } else if gmenu == 2 {
                        say(cx, Some(player), npc, &["Ok, thanks."]).await?;
                        npcsay(cx, Some(player), npc, &["Yeah, whatever!"]).await?;
                    }
                }
                Mercenary::ANA_FIRST => {
                    npcsay(cx, Some(player), npc, &["No, now get lost!"]).await?;
                    let alt_menu: i32 =
                        multi(cx, player, npc, &["Perhaps five gold coins will help you remember?", "Ok, thanks."])
                            .await?;
                    if alt_menu == 0 {
                        npcsay(cx, Some(player), npc, &["Hmm, it might help!"]).await?;
                        if ifheld(cx, player, ItemId::COINS.id(), 5)? {
                            player.message(cx, Some("The guards takes the five gold coins."))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 5)?))?;
                            npcsay(cx, Some(player), npc, &["Now then, what did you want to know?"]).await?;
                            let ana_menu: i32 = multi(
                                cx,
                                player,
                                npc,
                                &[
                                    "I'm looking for a woman called Ana, have you seen her?",
                                    "What is this place?",
                                    "What are you guarding?",
                                ],
                            )
                            .await?;
                            if ana_menu == 0 {
                                Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::ANA_SECOND)).await?;
                            } else if ana_menu == 1 {
                                Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::PLACE_SECOND)).await?;
                            } else if ana_menu == 2 {
                                Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::GUARDING_SECOND)).await?;
                            }
                        } else {
                            Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::THROW_PLAYER)).await?;
                        }
                    } else if alt_menu == 1 {
                        npcsay(cx, Some(player), npc, &["Yeah, whatever!"]).await?;
                    }
                }
                Mercenary::ANA_SECOND => {
                    npcsay(
                        cx,
                        Some(player),
                        npc,
                        &[
                            "Hmm, well, we get a lot of people in here.",
                            "But not many women though...",
                            "Saw one come in last week....",
                            "But I don't know if it's the woman you're looking for?",
                        ],
                    )
                    .await?;
                    let last_menu: i32 =
                        multi(cx, player, npc, &["What is this place?", "What are you guarding?"]).await?;
                    if last_menu == 0 {
                        Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::PLACE_SECOND)).await?;
                    } else if last_menu == 1 {
                        Box::pin(self.mercenary_dialogue(cx, player, npc, Mercenary::GUARDING_SECOND)).await?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub async fn mercenary_captain_dialogue(&self, cx: &Cx, player: Player, npc: Npc, c_id: i32) -> Result<()> {
        if npc.get_id(cx)? == NpcId::MERCENARY_CAPTAIN.id() {
            if c_id == (-1) {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | -1 => {
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::METAL_KEY.id(), Some(false))? {
                            npcsay(cx, Some(player), Some(npc), &["Move along now...we've had enough of your sort!"])
                                .await?;
                            return Ok(());
                        }
                        player.message(cx, Some("You approach the Mercenary Captain."))?;
                        let menu: i32 = multi(cx, player, Some(npc), &["Hello.", "You there!", "Hey ugly!"]).await?;
                        if menu == 0 {
                            npcsay(cx, Some(player), Some(npc), &["Be off Effendi, you are not wanted around here."])
                                .await?;
                            let be: i32 = multi(
                                cx,
                                player,
                                Some(npc),
                                &[
                                    "That's rude, I ought to teach you some manners.",
                                    "I 'll offer you something in return for your time.",
                                ],
                            )
                            .await?;
                            if be == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &[
                                        "Oh yes! How might you do that?",
                                        "You seem little more than a gutter dweller.",
                                        "How could you teach me manners?",
                                    ],
                                )
                                .await?;
                                let manners: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    Some(npc),
                                    false,
                                    &[
                                        "With my right fist and a good deal of force.",
                                        "Err, sorry, I thought I was talking to someone else.",
                                    ],
                                )
                                .await?;
                                //do not send over
                                if manners == 0 {
                                    say(
                                        cx,
                                        Some(player),
                                        Some(npc),
                                        &["With my good right arm and a good deal of force."],
                                    )
                                    .await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(npc),
                                        &[
                                            "Oh yes, ready your weapon then!",
                                            "I'm sure you won't mind if my men join in?",
                                            "Har, har, har!",
                                            "Guards, kill this gutter dwelling slime.",
                                        ],
                                    )
                                    .await?;
                                    self.captain_want_to_throw_player(cx, player, Some(npc)).await?;
                                } else if manners == 1 {
                                    say(
                                        cx,
                                        Some(player),
                                        Some(npc),
                                        &["Err, sorry, I thought I was talking to someone else."],
                                    )
                                    .await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(npc),
                                        &[
                                            "Well, Effendi, you do need to be carefull of what you say to people.",
                                            "Or they may take it the wrong way.",
                                            "Thankfully, I'm very understanding.",
                                            "I'll just let me guards deal with you.",
                                            "Guards, teach this desert weed some manners.",
                                        ],
                                    )
                                    .await?;
                                    self.captain_want_to_throw_player(cx, player, Some(npc)).await?;
                                }
                            } else if be == 1 {
                                npcsay(cx, Some(player), Some(npc), &["Hmmm, oh yes, what might that be?"]).await?;
                                let menus: i32 = multi(
                                    cx,
                                    player,
                                    Some(npc),
                                    &["I have some gold.", "There must be something that I can do for you?"],
                                )
                                .await?;
                                if menus == 0 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(npc),
                                        &[
                                            "Ha, ha, ha! You come to a mining camp and offer us gold!",
                                            "Thanks effendi, but we have all the gold that we'll ever need.",
                                            "Now be off with you,",
                                            "before we reduce you to a bloody mess on the sand.",
                                        ],
                                    )
                                    .await?;
                                    let option: i32 = multi(
                                        cx,
                                        player,
                                        Some(npc),
                                        &["There must be something that I can do for you?", "You don't scare me!"],
                                    )
                                    .await?;
                                    if option == 0 {
                                        Box::pin(self.mercenary_captain_dialogue(
                                            cx,
                                            player,
                                            npc,
                                            MercenaryCaptain::MUSTBESOMETHINGICANDO,
                                        ))
                                        .await?;
                                    } else if option == 1 {
                                        Box::pin(self.mercenary_captain_dialogue(
                                            cx,
                                            player,
                                            npc,
                                            MercenaryCaptain::DONTSCAREME,
                                        ))
                                        .await?;
                                    }
                                } else if menus == 1 {
                                    Box::pin(self.mercenary_captain_dialogue(
                                        cx,
                                        player,
                                        npc,
                                        MercenaryCaptain::MUSTBESOMETHINGICANDO,
                                    ))
                                    .await?;
                                }
                            }
                        } else if menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "How dare you talk to me like that!",
                                    "Explain your business quickly...",
                                    "or my guards will slay you where you stand.",
                                ],
                            )
                            .await?;
                            player.message(cx, Some("Some guards close in around you."))?;
                            let third_menu: i32 =
                                multi(cx, player, Some(npc), &["I'm lost, can you help me?", "What are you guarding?"])
                                    .await?;
                            if third_menu == 0 {
                                mes(cx, &["The captain smiles broadly and with a sickening voice says."])?;
                                delay(cx, 3).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &[
                                        "We are not a charity effendi,",
                                        "Be off with you before I have your head removed from your body.",
                                    ],
                                )
                                .await?;
                                let lost_menu: i32 =
                                    multi(cx, player, Some(npc), &["What are you guarding?", "You don't scare me!"])
                                        .await?;
                                if lost_menu == 0 {
                                    Box::pin(self.mercenary_captain_dialogue(
                                        cx,
                                        player,
                                        npc,
                                        MercenaryCaptain::GUARDING,
                                    ))
                                    .await?;
                                } else if lost_menu == 1 {
                                    Box::pin(self.mercenary_captain_dialogue(
                                        cx,
                                        player,
                                        npc,
                                        MercenaryCaptain::DONTSCAREME,
                                    ))
                                    .await?;
                                }
                            } else if third_menu == 1 {
                                Box::pin(self.mercenary_captain_dialogue(cx, player, npc, MercenaryCaptain::GUARDING))
                                    .await?;
                            }
                        } else if menu == 2 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    Some("I will not tolerate such insults..".to_string()),
                                    Some(player.get_text(cx, "TouristTrapMercenaryCaptainGuardsKillThem")?),
                                ],
                            )
                            .await?;
                            mes(cx, &["The captain marches away in disgust leaving his guards to tackle you."])?;
                            delay(cx, 3).await?;
                            self.captain_want_to_throw_player(cx, player, Some(npc)).await?;
                        }
                    }
                    _ => {}
                }
                // 102, 775
            }
            match c_id {
                MercenaryCaptain::GUARDING => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Effendi...",
                            "For just one second, imagine that it's none of your business!",
                            "Also imagine having your limbs pulled from your body one at a time.",
                            "Now, what was the question again?",
                        ],
                    )
                    .await?;
                    let fourth_menu: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &["Do you have sand in your ears, I said, 'What are you guarding?'", "You don't scare me!"],
                    )
                    .await?;
                    if fourth_menu == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Why....you ignorant, rude and eternally damned infidel,"],
                        )
                        .await?;
                        player.message(cx, Some("The captain seems very agitated with what you just said."))?;
                        npcsay(cx, Some(player), Some(npc), &["Guards, kill this infidel!"]).await?;
                        self.captain_want_to_throw_player(cx, player, Some(npc)).await?;
                    } else if fourth_menu == 1 {
                        Box::pin(self.mercenary_captain_dialogue(cx, player, npc, MercenaryCaptain::DONTSCAREME))
                            .await?;
                    }
                }
                MercenaryCaptain::DONTSCAREME => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["Well, perhaps I can try a little harder.", "Guards, kill this infidel."],
                    )
                    .await?;
                    self.captain_want_to_throw_player(cx, player, Some(npc)).await?;
                }
                MercenaryCaptain::MUSTBESOMETHINGICANDO => {
                    player.message(cx, Some("The Captain ponders a moment and then looks at you critically."))?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "You could bring me the head of Al Zaba Bhasim.",
                            "He is the leader of the notorius desert bandits, they plague us daily.",
                            "You should find them west of here.",
                            "You should have no problem in finishing them all off.",
                            "Do this for me and maybe I will consider helping you.",
                        ],
                    )
                    .await?;
                    if !player.get_cache(cx)?.has_key(cx, Some("find_al_bhasim"))? {
                        player.get_cache(cx)?.store(cx, Some("find_al_bhasim"), true)?;
                    }
                    let do_this: i32 =
                        multi(cx, player, Some(npc), &["Consider it done.", "I don't think I can do that."]).await?;
                    if do_this == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Good...run along then.",
                                "You stand around flapping your tongue chatting like an insane camel.",
                            ],
                        )
                        .await?;
                    } else if do_this == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Hmm, well yes, I did consider that you might not be right for the job.",
                                "Be off with you then before I turn my men loose on you.",
                            ],
                        )
                        .await?;
                        let no: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(npc),
                            false,
                            &["I guess you can't fight your own battles then?", "Ok, I'll move on."],
                        )
                        .await?;
                        //do not send over
                        if no == 0 {
                            say(cx, Some(player), Some(npc), &["I guess you can't fight your own battles then?"])
                                .await?;
                            player
                                .message(cx, Some("The men around you fall silent and the Captain silently fumes."))?;
                            delay(cx, 3).await?;
                            player.message(cx, Some("All eyes turn to the Captain..."))?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &["Very well, if you're challenging me, let's get on with it!"],
                            )
                            .await?;
                            player.message(cx, Some("The guards gather around to watch the fight."))?;
                            npc.set_chasing(cx, Some(player))?;
                        } else if no == 1 {
                            say(cx, Some(player), Some(npc), &["Ok, I'll be moving along then."]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &["Effendi, I think you'll find that is the ", "wisest decision you have made today."],
                            )
                            .await?;
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub async fn slave_dialogue(&self, cx: &Cx, player: Player, npc: Npc, c_id: i32) -> Result<()> {
        if npc.get_id(cx)? == NpcId::MINING_SLAVE.id() {
            if c_id == (-1) {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["You look like a new 'recruit'.", "How long have you been here?"],
                        )
                        .await?;
                        let menu: i32 =
                            multi(cx, player, Some(npc), &["I've just arrived.", "Oh, I've been here ages."]).await?;
                        if menu == 0 {
                            npcsay(cx, Some(player), Some(npc), &["Yeah, it looks like it as well."]).await?;
                            Box::pin(self.slave_dialogue(cx, player, npc, Slave::NEWRECRUIT)).await?;
                        } else if menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "That's funny, I haven't seen you around here before.",
                                    "You're clothes look too clean for you to have been here ages.",
                                ],
                            )
                            .await?;
                            let second_menu: i32 = multi(
                                cx,
                                player,
                                Some(npc),
                                &["Ok, you caught me out.", "The guards allow me to clean my clothes."],
                            )
                            .await?;
                            if second_menu == 0 {
                                npcsay(cx, Some(player), Some(npc), &["Ah ha! I knew it! A new recruit then?"]).await?;
                                Box::pin(self.slave_dialogue(cx, player, npc, Slave::NEWRECRUIT)).await?;
                            } else if second_menu == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &[
                                        "Oh, a special relationship with the guards heh?",
                                        "How very nice of them.",
                                        "Maybe you could persuade them to let me out of here?",
                                    ],
                                )
                                .await?;
                                mes(cx, &["The slave swaggers of with a sarcastic smirk on his face."])?;
                                delay(cx, 3).await?;
                            }
                        }
                    }
                    2 => {
                        npcsay(cx, Some(player), Some(npc), &["Hello again, are you ready to unlock my chains?"])
                            .await?;
                        let opt: i32 = multi(
                            cx,
                            player,
                            Some(npc),
                            &["Yeah, Ok, let's give it a go.", "I need to do some other things first."],
                        )
                        .await?;
                        if opt == 0 {
                            Box::pin(self.slave_dialogue(cx, player, npc, Slave::GIVEITAGO)).await?;
                        } else if opt == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &["Ok, fair enough, let me know when you want to give it another go."],
                            )
                            .await?;
                        }
                    }
                    3 => {
                        npcsay(cx, Some(player), Some(npc), &["Do you have the Desert Clothes yet?"]).await?;
                        self.necessary_stuff_slave(cx, player, npc).await?;
                    }
                    4 | 5 | 6 | 7 | 8 | 9 | 10 | -1 => {
                        if nn(&player.get_location(cx)?)?.in_tourist_trap_cave(cx)? {
                            npcsay(cx, Some(player), Some(npc), &["Can't you see I'm busy?"]).await?;
                            if ((!player
                                .get_carried_items(cx)?
                                .get_equipment(cx)?
                                .has_equipped(cx, ItemId::SLAVES_ROBE_BOTTOM.id())?)
                                || (!player
                                    .get_carried_items(cx)?
                                    .get_equipment(cx)?
                                    .has_equipped(cx, ItemId::SLAVES_ROBE_TOP.id())?))
                                && (player.get_quest_stage_quest_interface(cx, self.rc())? != (-1))
                            {
                                player.message(cx, Some("A guard notices you and starts running after you."))?;
                                let mut npc_n: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MERCENARY.id(), 10)?;
                                if npc_n.is_none() {
                                    npc_n = addnpc(
                                        cx,
                                        player.get_world(cx)?,
                                        NpcId::MERCENARY.id(),
                                        player.get_x(cx)?,
                                        player.get_y(cx)?,
                                        60000,
                                    )?;
                                    delay(cx, 2).await?;
                                }
                                npcsay(cx, Some(player), npc_n, &["Hey! You're no slave!"]).await?;
                                nn(&npc_n)?.start_combat(cx, Some(player.into()))?;
                                // a deliberate deviation (design §2, U188)
                                // The search, only with a key held, and Jagex's pacing: the next line two ticks after the
                                // search's, the beating two after it, the cell's line four after that.
                                TouristTrap::guards_search(cx, player).await?;
                                mes(cx, &["Some guards rush to help their comrade."])?;
                                delay(cx, 2).await?;
                                mes(
                                    cx,
                                    &["You are roughed up a bit by the guards as you're manhandlded into a cell."],
                                )?;
                                delay(cx, 4).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    npc_n,
                                    &["Into the cell you go! I hope this teaches you a lesson."],
                                )
                                .await?;
                                // a deliberate deviation (design §2, U192)
                                // The cave's cell at Jagex's tile.
                                if player.get_quest_stage_quest_interface(cx, self.rc())? >= 9 {
                                    player.teleport(cx, 75, 3625)?;
                                } else {
                                    player.teleport(cx, 89, 801)?;
                                }
                            }
                        } else if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::SLAVES_ROBE_BOTTOM.id(),
                            Some(false),
                        )? && player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::SLAVES_ROBE_TOP.id(),
                            Some(false),
                        )? {
                            npcsay(cx, Some(player), Some(npc), &["Not much to do here but mine all day long."])
                                .await?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Oh bother, I was caught by the guards again...",
                                    "Listen, if you can get me some Desert Clothes,",
                                    " I'll trade you for my slaves clothes again..",
                                    "Do you want to trade?",
                                ],
                            )
                            .await?;
                            let trade: i32 =
                                multi(cx, player, Some(npc), &["Yes, I'll trade.", "No thanks..."]).await?;
                            if trade == 0 {
                                self.necessary_stuff_slave(cx, player, npc).await?;
                            } else if trade == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &["Ok, fair enough, let me know if you change your mind though."],
                                )
                                .await?;
                            }
                        }
                    }
                    _ => {}
                }
            }
            match c_id {
                Slave::NEWRECRUIT => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "It's a shame that I won't be around long enough to get to know you.",
                            "I'm making a break for it today.",
                            "I have a plan to get out of here!",
                            "It's amazing in it's sophistication.",
                        ],
                    )
                    .await?;
                    let third_menu: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "What are those big wooden doors in the corner of the compound?",
                            "Oh yes, that sounds interesting.",
                        ],
                    )
                    .await?;
                    if third_menu == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "They lead to an underground mine,",
                                "but you really don't want to go down there.",
                                "I've only seen slaves and guards go down there,",
                                "I never see the slaves come back up.",
                                "At least up here you have a nice view and a bit of sun.",
                            ],
                        )
                        .await?;
                        mes(cx, &["The slave smiles at you happily and then goes back to his work."])?;
                        delay(cx, 3).await?;
                    } else if third_menu == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Yes, it is actually.", "I have all the details figured out except for one."],
                        )
                        .await?;
                        let four: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(npc),
                            false,
                            &["What's that then?", "Oh, that's a shame."],
                        )
                        .await?;
                        //do not send over
                        if four == 0 {
                            say(cx, Some(player), Some(npc), &["What's that then?"]).await?;
                            mes(cx, &["The slave shakes his arms and the chains rattle loudly."])?;
                            delay(cx, 3).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "These bracelets, I can't seem to get them off.",
                                    "If I could get them off, I'd be able to climb my way",
                                    "out of here.",
                                ],
                            )
                            .await?;
                            let five: i32 = multi(
                                cx,
                                player,
                                Some(npc),
                                &["I can try to undo them for you.", "That's ridiculous, you're talking rubbish."],
                            )
                            .await?;
                            if five == 0 {
                                Box::pin(self.slave_dialogue(cx, player, npc, Slave::UNDOTHEM)).await?;
                            } else if five == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &[
                                        "No, it's true, I can make a break for it",
                                        "If I can just get these bracelets off.",
                                    ],
                                )
                                .await?;
                                let six: i32 =
                                    multi(cx, player, Some(npc), &["Good luck!", "I can try to undo them for you."])
                                        .await?;
                                if six == 0 {
                                    npcsay(cx, Some(player), Some(npc), &["Thanks...same to you."]).await?;
                                } else if six == 1 {
                                    Box::pin(self.slave_dialogue(cx, player, npc, Slave::UNDOTHEM)).await?;
                                }
                            }
                        } else if four == 1 {
                            say(
                                cx,
                                Some(player),
                                Some(npc),
                                &["Oh, that's a shame...", "Still, 'worse things happen at sea right?'"],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "You've obviously never worked as a slave",
                                    "...in a mining camp...",
                                    "...in the middle of the desert",
                                ],
                            )
                            .await?;
                            say(
                                cx,
                                Some(player),
                                Some(npc),
                                &["Well I suppose I'd better be getting on my way now..."],
                            )
                            .await?;
                            player.message(cx, Some("The slave nods in agreement and goes back to work."))?;
                        }
                    }
                }
                Slave::UNDOTHEM => {
                    npcsay(cx, Some(player), Some(npc), &["Really, that would be great..."]).await?;
                    mes(cx, &["The slave looks at you strangely."])?;
                    delay(cx, 3).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Hang on a minute...I suppose you want something for doing this?",
                            "The last time I did a trade in this place,",
                            "I nearly lost the shirt from my back!",
                        ],
                    )
                    .await?;
                    let trade: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(npc),
                        false,
                        &["It's funny you should say that...", "That sounds awful."],
                    )
                    .await?;
                    //do not send over
                    if trade == 0 {
                        say(cx, Some(player), Some(npc), &["It's funny you should say that actually."]).await?;
                        mes(cx, &["The slave looks at you blankly."])?;
                        delay(cx, 3).await?;
                        npcsay(cx, Some(player), Some(npc), &["Yeah, go on!"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(npc),
                            &["If I can get the chains off, you have to give me something, ok?"],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(npc), &["Sure, what do you want?"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "I want your clothes!",
                                "I can dress like a slave and gain access to the mine area to scout it out.",
                            ],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Blimey! You're either incredibly brave or incredibly stupid.",
                                "But what would I wear if you take my clothes?",
                                "Get me some nice desert clothes and I'll think about it?",
                                "Do you still want to try and undo the locks for me?",
                            ],
                        )
                        .await?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 2)?;
                        player.get_cache(cx)?.remove(cx, Some("first_kill_captn"))?;
                        player.get_cache(cx)?.remove(cx, Some("mercenary_bet"))?;
                        let go: i32 = multi(
                            cx,
                            player,
                            Some(npc),
                            &["Yeah, Ok, let's give it a go.", "I need to do some other things first."],
                        )
                        .await?;
                        if go == 0 {
                            Box::pin(self.slave_dialogue(cx, player, npc, Slave::GIVEITAGO)).await?;
                        } else if go == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &["Ok, fair enough, let me know when you want to give it another go."],
                            )
                            .await?;
                        }
                    } else if trade == 1 {
                        say(cx, Some(player), Some(npc), &["That sounds awful."]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Yeah, bunch of no hopers, tried to rob me blind.",
                                "But I guess that's what you get when you deal with convicts.",
                            ],
                        )
                        .await?;
                    }
                }
                Slave::GIVEITAGO => {
                    npcsay(cx, Some(player), Some(npc), &["Great!"]).await?;
                    mes(cx, &["You use some nearby bits of wood and wire to try and pick the lock."])?;
                    delay(cx, 3).await?;
                    let attempt1: i32 = data_conversions::random(cx, 0, 1)?;
                    //failed attempt 1
                    if attempt1 == 0 {
                        mes(cx, &["You fail!"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You didn't manage to pick the lock this time, would you like another go?"])?;
                        delay(cx, 3).await?;
                        let another_go: i32 = multi_player_strs(
                            cx,
                            player,
                            &["Yeah, I'll give it another go.", "I'll try something different instead."],
                        )
                        .await?;
                        if another_go == 0 {
                            mes(cx, &["You use some nearby bits of wood and wire to try and pick the lock."])?;
                            delay(cx, 3).await?;
                            let attempt2: i32 = data_conversions::random(cx, 0, 1)?;
                            //failed attempt 2
                            if attempt2 == 0 {
                                mes(cx, &["You fail!"])?;
                                delay(cx, 3).await?;
                                let mercenary: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MERCENARY.id(), 15)?;
                                if mercenary.is_some() {
                                    mes(cx, &["A nearby guard spots you!"])?;
                                    delay(cx, 3).await?;
                                    npcsay(cx, Some(player), Some(npc), &["Oh oh!"]).await?;
                                    npcsay(cx, Some(player), mercenary, &["Oi, what are you two doing?"]).await?;
                                    nn(&mercenary)?.set_chasing(cx, Some(player))?;
                                    // a deliberate deviation (design §2, U188)
                                    // The search, only with a key held, and Jagex's pacing: the next line two ticks
                                    // after the search's, the beating three after it, the cell's line five after that.
                                    TouristTrap::guards_search(cx, player).await?;
                                    mes(cx, &["More guards rush to catch you."])?;
                                    delay(cx, 3).await?;
                                    mes(
                                        cx,
                                        &["You are roughed up a bit by the guards as you're manhandlded to a cell."],
                                    )?;
                                    delay(cx, 5).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        mercenary,
                                        &["Into the cell you go! I hope this teaches you a lesson."],
                                    )
                                    .await?;
                                    player.teleport(cx, 89, 801)?;
                                }
                            } else {
                                self.succeed_free_slave(cx, player, npc).await?;
                            }
                        } else if another_go == 1 {
                            mes(cx, &["You decide to try something else."])?;
                            delay(cx, 3).await?;
                            npcsay(cx, Some(player), Some(npc), &["Are you givin in already?"]).await?;
                            say(cx, Some(player), Some(npc), &["I just want to try something else."]).await?;
                            npcsay(cx, Some(player), Some(npc), &["Ok, if you want to try again, let me know."])
                                .await?;
                        }
                    } else {
                        self.succeed_free_slave(cx, player, npc).await?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub async fn succeed_free_slave(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        mes(cx, &["You hear a satisfying 'click' as you tumble the lock mechanism."])?;
        delay(cx, 3).await?;
        npcsay(cx, Some(player), Some(npc), &["Great! You did it!"]).await?;
        self.necessary_stuff_slave(cx, player, npc).await?;
        Ok(())
    }
    pub async fn necessary_stuff_slave(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_SHIRT.id(), Some(false))?
            && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_ROBE.id(), Some(false))?)
            && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_BOOTS.id(), Some(false))?
        {
            npcsay(cx, Some(player), Some(npc), &["Great! You have the Desert Clothes!"]).await?;
            mes(cx, &["The slave starts getting undressed right in front of you."])?;
            delay(cx, 3).await?;
            npcsay(cx, Some(player), Some(npc), &["Ok, here's the clothes, I won't need them anymore."]).await?;
            mes(cx, &["The slave gives you his dirty, flea infested robe."])?;
            delay(cx, 3).await?;
            mes(cx, &["The slave gives you his muddy, sweat soaked shirt."])?;
            delay(cx, 3).await?;
            // The desert clothes may be gone by the end of the wait, a deliberate deviation (design §2, U179).
            if ((!ifheld(cx, player, ItemId::DESERT_ROBE.id(), 1)?)
                || (!ifheld(cx, player, ItemId::DESERT_SHIRT.id(), 1)?))
                || (!ifheld(cx, player, ItemId::DESERT_BOOTS.id(), 1)?)
            {
                return Ok(());
            }
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DESERT_ROBE.id())?))?;
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::SLAVES_ROBE_BOTTOM.id())?))?;
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DESERT_SHIRT.id())?))?;
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::SLAVES_ROBE_TOP.id())?))?;
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DESERT_BOOTS.id())?))?;
            let new_slave: Option<Npc> = changenpc(cx, Some(npc), NpcId::ESCAPING_MINING_SLAVE.id(), true)?;
            delay(cx, 2).await?;
            self.delayed_return_slave(cx, player, new_slave)?;
            npcsay(cx, Some(player), new_slave, &["Right, I'm off! Good luck!"]).await?;
            say(cx, Some(player), new_slave, &["Yeah, good luck to you too!"]).await?;
            if (player.get_quest_stage_quest_interface(cx, self.rc())? == 2)
                || (player.get_quest_stage_quest_interface(cx, self.rc())? == 3)
            {
                player.update_quest_stage_quest_interface_i32(cx, self.rc(), 4)?;
            }
            return Ok(());
        }
        if ((!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_SHIRT.id(), Some(false))?)
            && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_ROBE.id(), Some(false))?))
            && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_BOOTS.id(), Some(false))?)
        {
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &["I need a desert shirt, robe and boots if you want these clothes off me."],
            )
            .await?;
        } else if ((!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_SHIRT.id(), Some(false))?)
            && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_ROBE.id(), Some(false))?))
            && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_BOOTS.id(), Some(false))?
        {
            npcsay(cx, Some(player), Some(npc), &["I need desert robe and shirt if you want these clothes off me."])
                .await?;
        } else if ((!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_SHIRT.id(), Some(false))?)
            && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_ROBE.id(), Some(false))?)
            && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_BOOTS.id(), Some(false))?)
        {
            npcsay(cx, Some(player), Some(npc), &["I need a desert shirt and boots if you want these clothes off me."])
                .await?;
        } else if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_SHIRT.id(), Some(false))?
            && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_ROBE.id(), Some(false))?))
            && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_BOOTS.id(), Some(false))?)
        {
            npcsay(cx, Some(player), Some(npc), &["I need desert robe and boots if you want these clothes off me."])
                .await?;
        } else if ((!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_SHIRT.id(), Some(false))?)
            && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_ROBE.id(), Some(false))?)
            && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_BOOTS.id(), Some(false))?
        {
            npcsay(cx, Some(player), Some(npc), &["I need a desert shirt if you want these clothes off me."]).await?;
        } else if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_SHIRT.id(), Some(false))?
            && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_ROBE.id(), Some(false))?))
            && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_BOOTS.id(), Some(false))?
        {
            npcsay(cx, Some(player), Some(npc), &["I need desert robe if you want these clothes off me."]).await?;
        } else if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_SHIRT.id(), Some(false))?
            && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_ROBE.id(), Some(false))?)
            && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DESERT_BOOTS.id(), Some(false))?)
        {
            npcsay(cx, Some(player), Some(npc), &["I need desert boots if you want these clothes off me."]).await?;
        }
        if player.get_quest_stage_quest_interface(cx, self.rc())? == 2 {
            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 3)?;
        }
        Ok(())
    }
    pub async fn escaping_slave_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &["Hey, I'm trying to escape!", "You're attracting too much attention to me!", "See ya!"],
        )
        .await?;
        Ok(())
    }
    pub async fn mercenary_inside_dialogue(&self, cx: &Cx, player: Player, npc: Npc, c_id: i32) -> Result<()> {
        if npc.get_id(cx)? == NpcId::MERCENARY_ESCAPEGATES.id() {
            if c_id == (-1) {
                if nn(&player.get_location(cx)?)?.in_tourist_trap_cave(cx)? {
                    if (!player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::SLAVES_ROBE_BOTTOM.id())?)
                        || (!player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::SLAVES_ROBE_TOP.id())?)
                    {
                        player.message(cx, Some("This guard looks as if he's been down here a while."))?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Hey, you're no slave!", "What are you doing down here?"],
                        )
                        .await?;
                        npc.set_chasing(cx, Some(player))?;
                        if player.get_quest_stage_quest_interface(cx, self.rc())? != (-1) {
                            mes(cx, &["More guards rush to catch you."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["You are roughed up a bit by the guards as you're manhandlded to a cell."])?;
                            delay(cx, 3).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &["Into the cell you go! I hope this teaches you a lesson."],
                            )
                            .await?;
                            player.teleport(cx, 89, 801)?;
                        }
                        return Ok(());
                    }
                    if (player.get_quest_stage_quest_interface(cx, self.rc())? >= 9)
                        || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                    {
                        player.message(cx, Some("This guard looks as if he's been down here a while."))?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "That pineapple was just delicious, many thanks.",
                                "I don't suppose you could get me another?",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("The guard looks at you pleadingly."))?;
                        return Ok(());
                    }
                    player.message(cx, Some("This guard looks as if he's been down here a while."))?;
                    npcsay(cx, Some(player), Some(npc), &["Yeah, what do you want?"]).await?;
                    let mama: i32 =
                        multi(cx, player, Some(npc), &["Er nothing really.", "I'd like to mine in a different area."])
                            .await?;
                    if mama == 0 {
                        npcsay(cx, Some(player), Some(npc), &["Ok...so move along and get on with your work."]).await?;
                    } else if mama == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Oh, so you want to work in another area of the mine heh?"],
                        )
                        .await?;
                        mes(cx, &["The guard seems quite pleased with his rhetorical question."])?;
                        delay(cx, 3).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Well, I can understand that, a change is as good as a rest they say."],
                        )
                        .await?;
                        let menu: i32 = multi(
                            cx,
                            player,
                            Some(npc),
                            &["Huh, fat chance of a rest for me.", "Yes sir, you're quite right sir."],
                        )
                        .await?;
                        if menu == 0 {
                            npcsay(cx, Some(player), Some(npc), &["You miserable whelp!", "Get back to work!"]).await?;
                            player.damage(cx, 2)?;
                            player.message(cx, Some("The guard cuffs you around head."))?;
                        } else if menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Of course I'm right...",
                                    "And what goes around comes around as they say.",
                                    "And it's been absolutely ages since I've had anything different to eat.",
                                    "What I wouldn't give for some ripe and juicy pineapple for a change.",
                                    "And those Tenti's have the best pineapple in this entire area.",
                                ],
                            )
                            .await?;
                            player.message(cx, Some("The guard winks at you."))?;
                            npcsay(cx, Some(player), Some(npc), &["I'm sure you get my meaning..."]).await?;
                            let pus: i32 = multi(
                                cx,
                                player,
                                Some(npc),
                                &[
                                    "How am I going to get some pineapples around here?",
                                    "Yes sir, we understand each other perfectly.",
                                    "What are the 'Tenti's'?",
                                ],
                            )
                            .await?;
                            if pus == 0 {
                                Box::pin(self.mercenary_inside_dialogue(cx, player, npc, MercenaryInside::PINEAPPLES))
                                    .await?;
                            } else if pus == 1 {
                                Box::pin(self.mercenary_inside_dialogue(cx, player, npc, MercenaryInside::UNDERSTAND))
                                    .await?;
                            } else if pus == 2 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &[
                                        "Well, you really don't come from around here do you?",
                                        "The tenti's are what we call the nomadic people west of here.",
                                        "They live in tents, so we call them the tenti's",
                                        "They have great pineapples!",
                                        "I'm sure you get my meaning...",
                                    ],
                                )
                                .await?;
                                let pus2: i32 = multi(
                                    cx,
                                    player,
                                    Some(npc),
                                    &[
                                        "How am I going to get some pineapples around here?",
                                        "Yes sir, we understand each other perfectly.",
                                    ],
                                )
                                .await?;
                                if pus2 == 0 {
                                    Box::pin(self.mercenary_inside_dialogue(
                                        cx,
                                        player,
                                        npc,
                                        MercenaryInside::PINEAPPLES,
                                    ))
                                    .await?;
                                } else if pus2 == 1 {
                                    Box::pin(self.mercenary_inside_dialogue(
                                        cx,
                                        player,
                                        npc,
                                        MercenaryInside::UNDERSTAND,
                                    ))
                                    .await?;
                                }
                            }
                        }
                    }
                    return Ok(());
                }
                player.message(cx, Some("This guard looks as if he's been in the sun for a while."))?;
                npcsay(cx, Some(player), Some(npc), &["Move along now..."]).await?;
            }
            match c_id {
                MercenaryInside::PINEAPPLES => {
                    if player.get_quest_stage_quest_interface(cx, self.rc())? == 4 {
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 5)?;
                    }
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Well, that's not my problem is it?",
                            "Also, I know that you slaves trade your items down here.",
                            "I'm sure that if you're resourceful enough, you'll come up with the goods.",
                            "Now, get along and do some work, before we're both in for it.",
                        ],
                    )
                    .await?;
                }
                MercenaryInside::UNDERSTAND => {
                    if player.get_quest_stage_quest_interface(cx, self.rc())? == 4 {
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 5)?;
                    }
                    npcsay(cx, Some(player), Some(npc), &["Ok, good then."]).await?;
                    player.message(cx, Some("The guard moves back to his post and winks at you knowingly."))?;
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub async fn bedabin_nomad_dialogue(&self, cx: &Cx, player: Player, npc: Npc, c_id: i32) -> Result<()> {
        if npc.get_id(cx)? == NpcId::BEDABIN_NOMAD.id() {
            if c_id == (-1) {
                npcsay(cx, Some(player), Some(npc), &["Hello Effendi!", "How can I help you?"]).await?;
                let menu: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(npc),
                    false,
                    &[
                        "What is this place?",
                        "Where is the Shantay Pass?",
                        "Buy a jug of water - 5 Gold Pieces.",
                        "Buy a full waterskin - 20 Gold Pieces.",
                        "Buy a bucket of water - 20 Gold Pieces.",
                    ],
                )
                .await?;
                //do not send over
                if menu == 0 {
                    say(cx, Some(player), Some(npc), &["What is this place?"]).await?;
                    Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::PLACE)).await?;
                } else if menu == 1 {
                    say(cx, Some(player), Some(npc), &["Where is the Shantay Pass."]).await?;
                    Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::SHANTAYPASS)).await?;
                } else if menu == 2 {
                    say(cx, Some(player), Some(npc), &["Buy a jug of water - 5 Gold Pieces."]).await?;
                    Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::JUGOFWATER)).await?;
                } else if menu == 3 {
                    say(cx, Some(player), Some(npc), &["Buy a full waterskin - 25 Gold Pieces."]).await?;
                    Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::FULLWATERSKIN)).await?;
                } else if menu == 4 {
                    say(cx, Some(player), Some(npc), &["Buy a bucket of water - 20 Gold Pieces."]).await?;
                    Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::BUCKETOFWATER)).await?;
                }
            }
            match c_id {
                BedabinNomad::BUCKETOFWATER => {
                    if ifheld(cx, player, ItemId::COINS.id(), 20)? {
                        mes(cx, &["You hand over 20 gold pieces."])?;
                        delay(cx, 3).await?;
                        // The coins may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 20)?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        npcsay(cx, Some(player), Some(npc), &["Very well Effendi!"]).await?;
                        mes(cx, &["You recieve a bucket of water."])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::BUCKET_OF_WATER.id(), 1)?;
                    } else {
                        mes(cx, &["Sorry Effendi, you don't seem to have the money."])?;
                        delay(cx, 3).await?;
                    }
                    npcsay(cx, Some(player), Some(npc), &["How can I help you?"]).await?;
                    let new_menu: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "What is this place?",
                            "Where is the Shantay Pass.",
                            "Buy a jug of water - 5 Gold Pieces.",
                            "Buy a full waterskin - 25 Gold Pieces.",
                            "Buy a bucket of water - 20 Gold Pieces.",
                        ],
                    )
                    .await?;
                    if new_menu == 0 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::PLACE)).await?;
                    } else if new_menu == 1 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::SHANTAYPASS)).await?;
                    } else if new_menu == 2 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::JUGOFWATER)).await?;
                    } else if new_menu == 3 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::FULLWATERSKIN)).await?;
                    } else if new_menu == 4 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::BUCKETOFWATER)).await?;
                    }
                }
                BedabinNomad::FULLWATERSKIN => {
                    if ifheld(cx, player, ItemId::COINS.id(), 25)? {
                        mes(cx, &["You hand over 25 gold pieces."])?;
                        delay(cx, 3).await?;
                        // The coins may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 25)?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        npcsay(cx, Some(player), Some(npc), &["Very well Effendi!"]).await?;
                        mes(cx, &["You recieve a full waterskin."])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::FULL_WATER_SKIN.id(), 1)?;
                    } else {
                        mes(cx, &["Sorry Effendi, you don't seem to have the money."])?;
                        delay(cx, 3).await?;
                    }
                    npcsay(cx, Some(player), Some(npc), &["How can I help you?"]).await?;
                    let option: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "What is this place?",
                            "Where is the Shantay Pass.",
                            "Buy a jug of water - 5 Gold Pieces.",
                            "Buy a full waterskin - 25 Gold Pieces.",
                            "Buy a bucket of water - 20 Gold Pieces.",
                        ],
                    )
                    .await?;
                    if option == 0 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::PLACE)).await?;
                    } else if option == 1 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::SHANTAYPASS)).await?;
                    } else if option == 2 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::JUGOFWATER)).await?;
                    } else if option == 3 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::FULLWATERSKIN)).await?;
                    } else if option == 4 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::BUCKETOFWATER)).await?;
                    }
                }
                BedabinNomad::JUGOFWATER => {
                    if ifheld(cx, player, ItemId::COINS.id(), 5)? {
                        mes(cx, &["You hand over 5 gold pieces."])?;
                        delay(cx, 3).await?;
                        // The coins may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 5)?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        npcsay(cx, Some(player), Some(npc), &["Very well Effendi!"]).await?;
                        mes(cx, &["You recieve a jug full or water."])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::JUG_OF_WATER.id(), 1)?;
                    } else {
                        mes(cx, &["Sorry Effendi, you don't seem to have the money."])?;
                        delay(cx, 3).await?;
                    }
                    npcsay(cx, Some(player), Some(npc), &["How can I help you?"]).await?;
                    let optiony: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "What is this place?",
                            "Where is the Shantay Pass.",
                            "Buy a jug of water - 5 Gold Pieces.",
                            "Buy a full waterskin - 25 Gold Pieces.",
                            "Buy a bucket of water - 20 Gold Pieces.",
                        ],
                    )
                    .await?;
                    if optiony == 0 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::PLACE)).await?;
                    } else if optiony == 1 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::SHANTAYPASS)).await?;
                    } else if optiony == 2 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::JUGOFWATER)).await?;
                    } else if optiony == 3 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::FULLWATERSKIN)).await?;
                    } else if optiony == 4 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::BUCKETOFWATER)).await?;
                    }
                }
                BedabinNomad::PLACE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["This is the camp of the Bedabin.", "Talk to our leader, Al Shabim, he'll be happy to chat."],
                    )
                    .await?;
                    player.message(cx, Some("We can sell you very reasonably priced water..."))?;
                    npcsay(cx, Some(player), Some(npc), &["How can I help you?"]).await?;
                    let opt: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "Where is the Shantay Pass.",
                            "Buy a jug of water - 5 Gold Pieces.",
                            "Buy a full waterskin - 25 Gold Pieces.",
                            "Buy a bucket of water - 20 Gold Pieces.",
                        ],
                    )
                    .await?;
                    if opt == 0 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::SHANTAYPASS)).await?;
                    } else if opt == 1 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::JUGOFWATER)).await?;
                    } else if opt == 2 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::FULLWATERSKIN)).await?;
                    } else if opt == 3 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::BUCKETOFWATER)).await?;
                    }
                }
                BedabinNomad::SHANTAYPASS => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "It is North East of here effendi, across the trackless desert.",
                            "It will be a thirsty trip, can I interest you in a drink?",
                            "How can I help you?",
                        ],
                    )
                    .await?;
                    let options: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "Buy a jug of water - 5 Gold Pieces.",
                            "What is this place?",
                            "Buy a full waterskin - 25 Gold Pieces.",
                            "Buy a bucket of water - 20 Gold Pieces.",
                        ],
                    )
                    .await?;
                    if options == 0 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::JUGOFWATER)).await?;
                    } else if options == 1 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::PLACE)).await?;
                    } else if options == 2 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::FULLWATERSKIN)).await?;
                    } else if options == 3 {
                        Box::pin(self.bedabin_nomad_dialogue(cx, player, npc, BedabinNomad::BUCKETOFWATER)).await?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub async fn al_shabim_dialogue(cx: &Cx, player: Player, npc: Npc, c_id: i32) -> Result<()> {
        if npc.get_id(cx)? == NpcId::AL_SHABIM.id() {
            if c_id == (-1) {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? {
                    0 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Hello Effendi!", "I am Al Shabim, greetings on behalf of the Bedabin nomads."],
                        )
                        .await?;
                        let menu: i32 = multi(cx, player, Some(npc), &["What is this place?", "Goodbye!"]).await?;
                        if menu == 0 {
                            Box::pin(TouristTrap::al_shabim_dialogue(cx, player, npc, AlShabim::WHATISTHISPLACE))
                                .await?;
                        } else if menu == 1 {
                            npcsay(cx, Some(player), Some(npc), &["Very well, good day Effendi!"]).await?;
                        }
                    }
                    1 | 2 | 3 | 4 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Hello Effendi!", "I am Al Shabim, greetings on behalf of the Bedabin nomads."],
                        )
                        .await?;
                        let mut menu_o: i32 = 0;
                        if player.get_cache(cx)?.has_key(cx, Some("find_al_bhasim"))?
                            && (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::METAL_KEY.id(),
                                Some(false),
                            )?)
                        {
                            menu_o = multi(
                                cx,
                                player,
                                Some(npc),
                                &["I am looking for Al Zaba Bhasim.", "What is this place?"],
                            )
                            .await?;
                            if menu_o == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &[
                                        "Huh! You have been talking to the guards at the mining camp.",
                                        "Or worse, that cowardly mercenary captain.",
                                        "Al Zaba Bhasim does not exist, he is a figment of their imagination!",
                                        "Go back and tell this captain that if he wants to find this man",
                                        "he should search for him personally.",
                                        "See how much of his own time he would like to waste.",
                                    ],
                                )
                                .await?;
                            } else if menu_o == 1 {
                                Box::pin(TouristTrap::al_shabim_dialogue(cx, player, npc, AlShabim::WHATISTHISPLACE))
                                    .await?;
                            }
                        } else {
                            menu_o = multi(cx, player, Some(npc), &["What is this place?", "Goodbye!"]).await?;
                            if menu_o == 0 {
                                Box::pin(TouristTrap::al_shabim_dialogue(cx, player, npc, AlShabim::WHATISTHISPLACE))
                                    .await?;
                            } else if menu_o == 1 {
                                npcsay(cx, Some(player), Some(npc), &["Very well, good day Effendi!"]).await?;
                            }
                        }
                    }
                    5 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Hello Effendi!", "I am Al Shabim, greetings on behalf of the Bedabin nomads."],
                        )
                        .await?;
                        let option: i32 =
                            multi(cx, player, Some(npc), &["I am looking for a pineapple.", "What is this place?"])
                                .await?;
                        if option == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Oh yes, well that is interesting.",
                                    "Our sweet pineapples are renowned throughout the whole of Kharid !",
                                    "And I'll give you one if you do me a favour?",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(npc), &["Yes ?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Captain Siad at the mining camp is holding some secret information.",
                                    "It is very important to us and we would like you to get it for us.",
                                    "It gives details of an interesting, yet ancient weapon.",
                                    "We would gladly share this information with you.",
                                    "All you have to do is gain access to his private room upstairs.",
                                    "We have a key for the chest that contains this information.",
                                    "Are you interested in our deal?",
                                ],
                            )
                            .await?;
                            let opt: i32 =
                                multi(cx, player, Some(npc), &["Yes, I'm interested.", "Not at the moment."]).await?;
                            if opt == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &[
                                        "That's great Effendi!",
                                        "Here is a copy of the key that should give you access to the chest.",
                                        "Bring us back the plans inside the chest, they should be sealed.",
                                        "All haste to you Effendi!",
                                    ],
                                )
                                .await?;
                                give(cx, Some(player), ItemId::BEDOBIN_COPY_KEY.id(), 1)?;
                                player.update_quest_stage(
                                    cx,
                                    fastrsc_content_api::api::constants::quests::TOURIST_TRAP,
                                    6,
                                )?;
                            } else if opt == 1 {
                                npcsay(cx, Some(player), Some(npc), &["Very well Effendi!"]).await?;
                            }
                        } else if option == 1 {
                            Box::pin(TouristTrap::al_shabim_dialogue(cx, player, npc, AlShabim::WHATISTHISPLACE))
                                .await?;
                        }
                    }
                    6 | 7 => {
                        npcsay(cx, Some(player), Some(npc), &["Hello Effendi!"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::PROTOTYPE_THROWING_DART.id(),
                            Some(false),
                        )? {
                            Box::pin(TouristTrap::al_shabim_dialogue(cx, player, npc, AlShabim::MADE_WEAPON)).await?;
                        } else if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::TECHNICAL_PLANS.id(),
                            Some(false),
                        )? && (!player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::PROTOTYPE_THROWING_DART.id(),
                            Some(false),
                        )?) {
                            Box::pin(TouristTrap::al_shabim_dialogue(cx, player, npc, AlShabim::HAVE_PLANS)).await?;
                        } else if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::BEDOBIN_COPY_KEY.id(),
                            Some(false),
                        )? && (!player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::TECHNICAL_PLANS.id(),
                            Some(false),
                        )?) {
                            npcsay(cx, Some(player), Some(npc), &["How are things going Effendi?"]).await?;
                            let dede: i32 = multi(
                                cx,
                                player,
                                Some(npc),
                                &["Very well thanks!", "Not so good actually!", "What is this place?", "Goodbye!"],
                            )
                            .await?;
                            if dede == 0 {
                                if !player.get_cache(cx)?.has_key(cx, Some("tech_plans"))? {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(npc),
                                        &["Well, hurry along and get those plans for me."],
                                    )
                                    .await?;
                                } else {
                                    npcsay(cx, Some(player), Some(npc), &["I really need those plans!"]).await?;
                                }
                            } else if dede == 1 {
                                if !player.get_cache(cx)?.has_key(cx, Some("tech_plans"))? {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(npc),
                                        &["Well, first you need to get those plans from Captain Siad."],
                                    )
                                    .await?;
                                } else {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(npc),
                                        &["Bring me the plans from Captain Siad's office...they're in a chest."],
                                    )
                                    .await?;
                                }
                            } else if dede == 2 {
                                Box::pin(TouristTrap::al_shabim_dialogue(cx, player, npc, AlShabim::WHATISTHISPLACE))
                                    .await?;
                            } else if dede == 3 {
                                npcsay(cx, Some(player), Some(npc), &["Very well, good day Effendi!"]).await?;
                            }
                        } else if player.get_cache(cx)?.has_key(cx, Some("tech_plans"))? {
                            let keke: i32 = multi(
                                cx,
                                player,
                                Some(npc),
                                &["I've lost the key and the plans!", "What is this place?", "Goodbye!"],
                            )
                            .await?;
                            if keke == 0 {
                                npcsay(cx, Some(player), Some(npc), &["How very careless of you!"]).await?;
                                player.message(cx, Some("Al Shabim thinks for a moment."))?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &[
                                        "The Captain may have some new plans drawn up.",
                                        "Go back and see if you can collect them.",
                                        "Here is the key you'll need for the chest!",
                                    ],
                                )
                                .await?;
                                player.message(cx, Some("Al Shabim gives you another key."))?;
                                give(cx, Some(player), ItemId::BEDOBIN_COPY_KEY.id(), 1)?;
                            } else if keke == 1 {
                                Box::pin(TouristTrap::al_shabim_dialogue(cx, player, npc, AlShabim::WHATISTHISPLACE))
                                    .await?;
                            } else if keke == 2 {
                                npcsay(cx, Some(player), Some(npc), &["Very well, good day Effendi!"]).await?;
                            }
                        } else {
                            let kaka: i32 = multi(
                                cx,
                                player,
                                Some(npc),
                                &["I've lost the key!", "What is this place?", "Goodbye!"],
                            )
                            .await?;
                            if kaka == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &["How very careless of you!", "Here is another key, don't lose it this time !"],
                                )
                                .await?;
                                player.message(cx, Some("Al Shabim gives you another key."))?;
                                give(cx, Some(player), ItemId::BEDOBIN_COPY_KEY.id(), 1)?;
                            } else if kaka == 1 {
                                Box::pin(TouristTrap::al_shabim_dialogue(cx, player, npc, AlShabim::WHATISTHISPLACE))
                                    .await?;
                            } else if kaka == 2 {
                                npcsay(cx, Some(player), Some(npc), &["Very well, good day Effendi!"]).await?;
                            }
                        }
                    }
                    8 | 9 | 10 | -1 => {
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::PROTOTYPE_THROWING_DART.id(),
                            Some(false),
                        )? {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Hello Effendi!",
                                    "Wonderful, I see you have made the new weapon!",
                                    "Where did you get this from Effendi!",
                                    "I'll have to confiscate this for your own safety!",
                                ],
                            )
                            .await?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::PROTOTYPE_THROWING_DART.id())?))?;
                            return Ok(());
                        }
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::TECHNICAL_PLANS.id(),
                            Some(false),
                        )? {
                            npcsay(cx, Some(player), Some(npc), &["Hello Effendi!"]).await?;
                            Box::pin(TouristTrap::al_shabim_dialogue(cx, player, npc, AlShabim::HAVE_PLANS)).await?;
                            return Ok(());
                        }
                        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? == 8 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &["Hello Effendi!", "Many thanks with your help previously Effendi!"],
                            )
                            .await?;
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::TENTI_PINEAPPLE.id(),
                                Some(false),
                            )? {
                                let mopt: i32 =
                                    multi(cx, player, Some(npc), &["What is this place?", "Goodbye!"]).await?;
                                if mopt == 0 {
                                    Box::pin(TouristTrap::al_shabim_dialogue(
                                        cx,
                                        player,
                                        npc,
                                        AlShabim::WHATISTHISPLACE,
                                    ))
                                    .await?;
                                } else if mopt == 1 {
                                    npcsay(cx, Some(player), Some(npc), &["Very well, good day Effendi!"]).await?;
                                }
                            } else {
                                let mopt: i32 = multi(
                                    cx,
                                    player,
                                    Some(npc),
                                    &["I am looking for a pineapple.", "What is this place?"],
                                )
                                .await?;
                                if mopt == 0 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(npc),
                                        &["Here is another pineapple, try not to lose this one."],
                                    )
                                    .await?;
                                    player.message(cx, Some("Al Shabim gives you another pineapple."))?;
                                    give(cx, Some(player), ItemId::TENTI_PINEAPPLE.id(), 1)?;
                                } else if mopt == 1 {
                                    Box::pin(TouristTrap::al_shabim_dialogue(
                                        cx,
                                        player,
                                        npc,
                                        AlShabim::WHATISTHISPLACE,
                                    ))
                                    .await?;
                                }
                            }
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Hello Effendi!",
                                    "Many thanks with your help previously Effendi!",
                                    "I am Al Shabim, greetings on behalf of the Bedabin nomads.",
                                ],
                            )
                            .await?;
                            let mopt: i32 = multi(cx, player, Some(npc), &["What is this place?", "Goodbye!"]).await?;
                            if mopt == 0 {
                                Box::pin(TouristTrap::al_shabim_dialogue(cx, player, npc, AlShabim::WHATISTHISPLACE))
                                    .await?;
                            } else if mopt == 1 {
                                npcsay(cx, Some(player), Some(npc), &["Very well, good day Effendi!"]).await?;
                            }
                        }
                    }
                    _ => {}
                }
            }
            match c_id {
                AlShabim::WHATISTHISPLACE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "This is the home of the Bedabin, ",
                            "We're a peaceful tribe of desert dwellers.",
                            "Some idiots call us 'Tenti's', a childish name borne of ignorance.",
                            "We're renowned for surviving in the harshest desert climate.",
                            "We also grow the 'Bedabin ambrosia.'...",
                            "A pineapple of such delicious sumptiousness that it defies description.",
                            "Take a look around our camp if you like!",
                        ],
                    )
                    .await?;
                    let menu: i32 =
                        multi(cx, player, Some(npc), &["Ok Thanks!", "What is there to do around here?"]).await?;
                    if menu == 0 {
                        npcsay(cx, Some(player), Some(npc), &["Good day Effendi!"]).await?;
                    } else if menu == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Well, we are all very busy most of the time tending to the pineapples.",
                                "They are grown in a secret location.",
                                "To stop thieves from raiding our most precious prize.",
                            ],
                        )
                        .await?;
                    }
                }
                AlShabim::HAVE_PLANS => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Aha! I see you have the plans.",
                            "This is great!",
                            "However, these plans do indeed look very technical",
                            "My people have further need of your skills.",
                            "If you can help us to manufacture this item,",
                            "we will share it's secret with you.",
                            "Does this deal interest you effendi?",
                        ],
                    )
                    .await?;
                    let tati: i32 = multi(cx, player, Some(npc), &["Yes, I'm very interested.", "No, sorry."]).await?;
                    if tati == 0 {
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BRONZE_BAR.id(), Some(false))?
                            && ifheld(cx, player, ItemId::FEATHER.id(), 10)?
                        {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Aha! I see you have the items we need!",
                                    "Are you still willing to help make the weapon?",
                                ],
                            )
                            .await?;
                            let make: i32 =
                                multi(cx, player, Some(npc), &["Yes, I'm kind of curious.", "No,sorry."]).await?;
                            if make == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &[
                                        "Ok Effendi, you need to follow the plans.",
                                        "You will need some special tools for this...",
                                        "There is a forge in the other tent.",
                                        "You have my permision to use it, but show the plans to the guard.",
                                        "You have the plans and the all the items needed, ",
                                        "You should be able to complete the item on your own.",
                                        "Please bring me the item when it is finished.",
                                    ],
                                )
                                .await?;
                                if player
                                    .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)?
                                    == 6
                                {
                                    player.update_quest_stage(
                                        cx,
                                        fastrsc_content_api::api::constants::quests::TOURIST_TRAP,
                                        7,
                                    )?;
                                }
                            } else if make == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &["As you wish effendi!", "Come back if you change your mind!"],
                                )
                                .await?;
                            }
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Great, we need the following items.",
                                    "A bar of pure bronze and 10 feathers.",
                                    "Bring them to me and we'll continue to make the item.",
                                ],
                            )
                            .await?;
                        }
                    } else if tati == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["As you wish effendi!", "Come back if you change your mind!"],
                        )
                        .await?;
                    }
                }
                AlShabim::MADE_WEAPON => {
                    npcsay(cx, Some(player), Some(npc), &["Wonderful, I see you have made the new weapon!"]).await?;
                    mes(cx, &["You show Al Shabim the prototype dart."])?;
                    delay(cx, 3).await?;
                    // The prototype dart may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                    if player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::PROTOTYPE_THROWING_DART.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    npcsay(cx, Some(player), Some(npc), &["This is truly fantastic Effendi!"]).await?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::TECHNICAL_PLANS.id(), Some(false))? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["We will take the technical plans for the weapon as well."],
                        )
                        .await?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::TECHNICAL_PLANS.id())?))?;
                        mes(cx, &["You hand over the technical plans for the weapon."])?;
                        delay(cx, 3).await?;
                    }
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "We are forever grateful for this gift.",
                            "My advisors have discovered some secrets which we will share with you.",
                        ],
                    )
                    .await?;
                    mes(cx, &["Al Shabim's advisors show you some advanced techniques for making the new weapon."])?;
                    delay(cx, 3).await?;
                    npcsay(cx, Some(player), Some(npc), &["Oh, and here is your pineapple!"]).await?;
                    give(cx, Some(player), ItemId::TENTI_PINEAPPLE.id(), 1)?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Please accept this selection of six bronze throwing darts",
                            "as a token of our appreciation.",
                        ],
                    )
                    .await?;
                    give(cx, Some(player), ItemId::BRONZE_THROWING_DART.id(), 6)?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BEDOBIN_COPY_KEY.id(), Some(false))? {
                        npcsay(cx, Some(player), Some(npc), &["I'll take that key off your hands as well effendi!"])
                            .await?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::BEDOBIN_COPY_KEY.id())?))?;
                        npcsay(cx, Some(player), Some(npc), &["Many thanks!"]).await?;
                    }
                    player.message(cx, Some(""))?;
                    player.message(cx, Some("********************************************************************"))?;
                    player.message(cx, Some("*** You can now make a new weapon type: Throwing dart. ***"))?;
                    player.message(cx, Some("********************************************************************"))?;
                    player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP, 8)?; //>= 8 or -1 for throwing darts.
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub async fn captain_siad_dialogue(
        &self,
        cx: &Cx,
        player: Player,
        npc: Option<Npc>,
        c_id: i32,
        obj: Option<GameObject>,
    ) -> Result<()> {
        // USED FOR CHEST AND TALK-TO
        if nn(&npc)?.get_id(cx)? == NpcId::CAPTAIN_SIAD.id() {
            if c_id == (-1) {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | -1 => {
                        if obj.is_some() {
                            mes(cx, &["The captains spots you before you manage to open the chest..."])?;
                            delay(cx, 3).await?;
                        } else {
                            mes(cx, &["The captain looks up from his work as you address him."])?;
                            delay(cx, 3).await?;
                        }
                        if (player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::TECHNICAL_PLANS.id(),
                            Some(false),
                        )? || (player.get_quest_stage_quest_interface(cx, self.rc())? >= 8))
                            || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                        {
                            npcsay(cx, Some(player), npc, &["I don't have time to talk to you.", "Move along please!"])
                                .await?;
                            return Ok(());
                        }
                        npcsay(cx, Some(player), npc, &["What are you doing in here?"]).await?;
                        let menu: i32 = multi(
                            cx,
                            player,
                            npc,
                            &[
                                "I wanted to have a chat?",
                                "What's it got to do with you?",
                                "Prepare to die!",
                                "All the slaves have broken free!",
                                "Fire!Fire!",
                            ],
                        )
                        .await?;
                        if menu == 0 {
                            npcsay(cx, Some(player), npc, &["You don't belong in here, get out!"]).await?;
                            let m: i32 = multi(
                                cx,
                                player,
                                npc,
                                &[
                                    "But I just need two minutes of your time?",
                                    "Prepare to die!",
                                    "All the slaves have broken free!",
                                    "Fire!Fire!",
                                    "You seem to have a lot of books!",
                                ],
                            )
                            .await?;
                            if m == 0 {
                                Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::TWOMINUTES, None)).await?;
                            } else if m == 1 {
                                Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::PREPARETODIE, None)).await?;
                            } else if m == 2 {
                                Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::SLAVESBROKENFREE, None))
                                    .await?;
                            } else if m == 3 {
                                Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::FIREFIRE, None)).await?;
                            } else if m == 4 {
                                Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::BOOKS, None)).await?;
                            }
                        } else if menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                npc,
                                &["This happens to be my office.", "Now explain yourself before I run you through!"],
                            )
                            .await?;
                            let keke: i32 = multi(
                                cx,
                                player,
                                npc,
                                &["The guard downstairs said you were lonely.", "I need to service your chest."],
                            )
                            .await?;
                            if keke == 0 {
                                Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::LONELY, None)).await?;
                            } else if keke == 1 {
                                Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::SERVICE, None)).await?;
                            }
                        } else if menu == 2 {
                            Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::PREPARETODIE, None)).await?;
                        } else if menu == 3 {
                            Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::SLAVESBROKENFREE, None)).await?;
                        } else if menu == 4 {
                            Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::FIREFIRE, None)).await?;
                        }
                    }
                    _ => {}
                }
            }
            match c_id {
                Siad::PREPARETODIE => {
                    npcsay(cx, Some(player), npc, &["I'll teach you a lesson!", "Guards! Guards!"]).await?;
                    Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::PUNISHED, None)).await?;
                }
                Siad::PUNISHED => {
                    self.siad_punishes(cx, player, npc, false).await?;
                }
                Siad::TWOMINUTES => {
                    npcsay(
                        cx,
                        Some(player),
                        npc,
                        &["Well, ok, but very quickly.", "I am a very busy person you know!"],
                    )
                    .await?;
                    let menu: i32 = multi(
                        cx,
                        player,
                        npc,
                        &["Well, er...erm, I err....", "Oh my, a dragon just flew straight past your window!"],
                    )
                    .await?;
                    if menu == 0 {
                        Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::ERM, None)).await?;
                    } else if menu == 1 {
                        Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::DRAGON, None)).await?;
                    }
                }
                Siad::SLAVESBROKENFREE => {
                    if !self.succeed_rate(cx, player)? {
                        npcsay(
                            cx,
                            Some(player),
                            npc,
                            &[
                                "Don't talk rubbish, the warning siren isn't sounding.",
                                "Now state your business before I have you thrown out.",
                            ],
                        )
                        .await?;
                        let gay: i32 = multi(
                            cx,
                            player,
                            npc,
                            &["The guard downstairs said you were lonely.", "I need to service your chest."],
                        )
                        .await?;
                        if gay == 0 {
                            Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::LONELY, None)).await?;
                        } else if gay == 1 {
                            Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::SERVICE, None)).await?;
                        }
                    } else {
                        mes(cx, &["The captain seems distracted with what you just said."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["The captain looks out of the window to see if there are any prisoners escaping."])?;
                        delay(cx, 3).await?;
                        if !player.get_cache(cx)?.has_key(cx, Some("tourist_chest"))? {
                            player.get_cache(cx)?.store(cx, Some("tourist_chest"), true)?;
                            // if don't have the key, remove the cache.
                        }
                    }
                }
                Siad::ERM => {
                    npcsay(cx, Some(player), npc, &["Come on, spit it out!", "Right that's it!", "Guards!"]).await?;
                    Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::PUNISHED, None)).await?;
                }
                Siad::SERVICE => {
                    npcsay(cx, Some(player), npc, &["You need to what?"]).await?;
                    say(cx, Some(player), npc, &["I need to service your chest?"]).await?;
                    npcsay(cx, Some(player), npc, &["There's nothing wrong with the chest, it's fine, now get out!"])
                        .await?;
                    let fire: i32 = multi(
                        cx,
                        player,
                        npc,
                        &["I'm here to take your plans, hand them over now or I'll kill you!", "Fire!Fire!"],
                    )
                    .await?;
                    if fire == 0 {
                        Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::PLANS, None)).await?;
                    } else if fire == 1 {
                        Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::FIREFIRE, None)).await?;
                    }
                }
                Siad::DRAGON => {
                    if !self.succeed_rate(cx, player)? {
                        npcsay(
                            cx,
                            Some(player),
                            npc,
                            &[
                                "Really! Where?",
                                "I don't see any dragons young man?",
                                "Now, please get out of my office, I have work to do.",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("The Captain goes back to his work."))?;
                    } else {
                        Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::SUCCEED, None)).await?;
                    }
                }
                Siad::LONELY => {
                    mes(cx, &["The captain gives you a puzzled look."])?;
                    delay(cx, 3).await?;
                    npcsay(
                        cx,
                        Some(player),
                        npc,
                        &[
                            "Well, I most certainly am not lonely!",
                            "I'm an incredibly busy man you know!",
                            "Now, get to the point, what do you want?",
                        ],
                    )
                    .await?;
                    let opt: i32 =
                        multi(cx, player, npc, &["Well, er...erm, I err....", "I need to service your chest."]).await?;
                    if opt == 0 {
                        Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::ERM, None)).await?;
                    } else if opt == 1 {
                        Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::SERVICE, None)).await?;
                    }
                }
                Siad::PLANS => {
                    npcsay(
                        cx,
                        Some(player),
                        npc,
                        &["Don't be silly!", "I'm going to teach you a lesson!", "Guards! Guards!"],
                    )
                    .await?;
                    // a deliberate deviation (design §2, U191)
                    // On Jagex's the captain attacks here, a tick after the search.
                    self.siad_punishes(cx, player, npc, true).await?;
                }
                Siad::SUCCEED => {
                    mes(cx, &["The captain seems distracted with what you just said."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["The captain looks out of the window for the dragon."])?;
                    delay(cx, 3).await?;
                    if !player.get_cache(cx)?.has_key(cx, Some("tourist_chest"))? {
                        player.get_cache(cx)?.store(cx, Some("tourist_chest"), true)?;
                        // if don't have the key, remove the cache.
                    }
                }
                Siad::FIREFIRE => {
                    if !self.succeed_rate(cx, player)? {
                        npcsay(cx, Some(player), npc, &["Where's the fire?", "I don't see any fire?"]).await?;
                        let fire_menu: i32 = multi(
                            cx,
                            player,
                            npc,
                            &[
                                "It's down in the lower mines, sound the alarm!",
                                "Oh yes,  you're right, they must have put it out!",
                            ],
                        )
                        .await?;
                        if fire_menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                npc,
                                &[
                                    "You go and sound the alarm, I can't see anything wrong with the mine.",
                                    "Have you seen the fire yourself?",
                                ],
                            )
                            .await?;
                            let variable_f: i32 =
                                multi(cx, player, npc, &["Yes actually!", "Er, no, one of the slaves told me."])
                                    .await?;
                            if variable_f == 0 {
                                npcsay(cx, Some(player), npc, &["Well, why didn't you raise the alarm?"]).await?;
                                let variable_g: i32 = multi(
                                    cx,
                                    player,
                                    npc,
                                    &[
                                        "I don't know where the alarm is.",
                                        "I was so concerned for your safety that I rushed to save you.",
                                    ],
                                )
                                .await?;
                                if variable_g == 0 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        npc,
                                        &[
                                            "That's the most ridiculous thing I've heard.",
                                            "Who are you? Where do you come from?",
                                            "It doesn't matter...",
                                        ],
                                    )
                                    .await?;
                                    mes(cx, &["The Captain shouts the guards..."])?;
                                    delay(cx, 3).await?;
                                    npcsay(cx, Some(player), npc, &["Guards!", "Show this person out!"]).await?;
                                    Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::PUNISHED, None)).await?;
                                } else if variable_g == 1 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        npc,
                                        &[
                                            "Well, that's very good of you.",
                                            "But as you can see, I am very fine and well thanks!",
                                            "Now, please leave so that I can get back to my work.",
                                        ],
                                    )
                                    .await?;
                                    player.message(cx, Some("The Captain goes back to his desk."))?;
                                }
                            } else if variable_f == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    npc,
                                    &[
                                        "Well...you can't believe them, they're all a bunch of convicts.",
                                        "Anyway, it doesn't look as if there is a fire down there.",
                                        "So I'm going to get on with my work.",
                                        "Please remove yourself from my office.",
                                    ],
                                )
                                .await?;
                                player.message(cx, Some("The Captain goes back to his desk and starts studying."))?;
                            }
                        } else if fire_menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                npc,
                                &[
                                    "Good, now perhaps you can leave me in peace?",
                                    "After all I do have some work to do.",
                                ],
                            )
                            .await?;
                            let er: i32 =
                                multi(cx, player, npc, &["Er, yes Ok then.", "Well, er...erm, I err...."]).await?;
                            if er == 0 {
                                npcsay(cx, Some(player), npc, &["Good!", "Please remove yourself from my office."])
                                    .await?;
                                player.message(cx, Some("The Captain goes back to his desk and starts studying."))?;
                            } else if er == 1 {
                                Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::ERM, None)).await?;
                            }
                        }
                    } else {
                        mes(cx, &["The captain seems distracted with what you just said."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["The captain looks out of the window to see if is a fire."])?;
                        delay(cx, 3).await?;
                        if !player.get_cache(cx)?.has_key(cx, Some("tourist_chest"))? {
                            player.get_cache(cx)?.store(cx, Some("tourist_chest"), true)?;
                            // if don't have the key, remove the cache.
                        }
                    }
                }
                Siad::BOOKS => {
                    npcsay(cx, Some(player), npc, &["Yes, I do. Now please get to the point?"]).await?;
                    let mut books: i32 = 0;
                    if player.get_cache(cx)?.has_key(cx, Some("sailing"))? {
                        books = multi(
                            cx,
                            player,
                            npc,
                            &[
                                "How long have you been interested in books?",
                                "I could get you some books!",
                                "So, you're interested in sailing?",
                            ],
                        )
                        .await?;
                    } else {
                        books = multi(
                            cx,
                            player,
                            npc,
                            &["How long have you been interested in books?", "I could get you some books!"],
                        )
                        .await?;
                    }
                    if books == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            npc,
                            &["Long enough to know when someone is stalling!", "Ok, that's it, get out!", "Guards!"],
                        )
                        .await?;
                        Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::PUNISHED, None)).await?;
                    } else if books == 1 {
                        npcsay(cx, Some(player), npc, &["Oh, really!", "Sorry, not interested!", "GUARDS!"]).await?;
                        Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::PUNISHED, None)).await?;
                    } else if books == 2 {
                        player.message(cx, Some("The captain's interest seems to perk up."))?;
                        npcsay(
                            cx,
                            Some(player),
                            npc,
                            &["Well, yes actually...", "It's been a passion of mine for some years..."],
                        )
                        .await?;
                        let sail: i32 = multi(
                            cx,
                            player,
                            npc,
                            &[
                                "I could tell by the cut of your jib.",
                                "Not much sailing to be done around here though?",
                            ],
                        )
                        .await?;
                        if sail == 0 {
                            npcsay(cx, Some(player), npc, &["Oh yes? Really?"]).await?;
                            player.message(cx, Some("The Captain looks flattered."))?;
                            npcsay(
                                cx,
                                Some(player),
                                npc,
                                &["Well, you know, I was quite the catch in my day you know!"],
                            )
                            .await?;
                            mes(cx, &["The captain starts rambling on about his days as a salty sea dog."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["He looks quite distracted..."])?;
                            delay(cx, 3).await?;
                            if !player.get_cache(cx)?.has_key(cx, Some("tourist_chest"))? {
                                player.get_cache(cx)?.store(cx, Some("tourist_chest"), true)?;
                                // if don't have the key, remove the cache.
                            }
                        } else if sail == 1 {
                            player.message(cx, Some("The captain frowns slightly..."))?;
                            npcsay(
                                cx,
                                Some(player),
                                npc,
                                &[
                                    "Well of course there isn't, we're surrounded by desert.",
                                    "Now, why are you here exactly?",
                                ],
                            )
                            .await?;
                            let again: i32 = multi(
                                cx,
                                player,
                                npc,
                                &["Oh my, a dragon just flew straight past your window!", "Well, er...erm, I err...."],
                            )
                            .await?;
                            if again == 0 {
                                Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::DRAGON, None)).await?;
                            } else if again == 1 {
                                Box::pin(self.captain_siad_dialogue(cx, player, npc, Siad::ERM, None)).await?;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub async fn ana_dialogue(&self, cx: &Cx, player: Player, npc: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                player.message(cx, Some("This slave does not appear interested in talking to you."))?;
                return Ok(());
            }
            if ((!player
                .get_carried_items(cx)?
                .get_equipment(cx)?
                .has_equipped(cx, ItemId::SLAVES_ROBE_BOTTOM.id())?)
                || (!player
                    .get_carried_items(cx)?
                    .get_equipment(cx)?
                    .has_equipped(cx, ItemId::SLAVES_ROBE_TOP.id())?))
                && (player.get_quest_stage_quest_interface(cx, self.rc())? != (-1))
            {
                player.message(cx, Some("A guard notices you and starts running after you."))?;
                let mut npc_n: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MERCENARY.id(), 10)?;
                if npc_n.is_none() {
                    npc_n = addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::MERCENARY.id(),
                        player.get_x(cx)?,
                        player.get_y(cx)?,
                        60000,
                    )?;
                    delay(cx, 2).await?;
                }
                npcsay(cx, Some(player), npc_n, &["Hey! You're no slave!"]).await?;
                nn(&npc_n)?.start_combat(cx, Some(player.into()))?;
                // a deliberate deviation (design §2, U188)
                // The search, only with a key held, and Jagex's pacing: the next line two ticks after the search's, the
                // beating two after it, the cell's line four after that.
                TouristTrap::guards_search(cx, player).await?;
                mes(cx, &["Some guards rush to help their comrade."])?;
                delay(cx, 2).await?;
                mes(cx, &["You are roughed up a bit by the guards as you're manhandlded into a cell."])?;
                delay(cx, 4).await?;
                npcsay(cx, Some(player), npc_n, &["Into the cell you go! I hope this teaches you a lesson."]).await?;
                player.teleport(cx, 75, 3625)?;
                return Ok(());
            }
            say(cx, Some(player), Some(npc), &["Hello!"]).await?;
            npcsay(cx, Some(player), Some(npc), &["Hello there, I don't think I've seen you before."]).await?;
            let menu: i32 = multi(cx, player, Some(npc), &["No, I'm new here!", "What's your name."]).await?;
            if menu == 0 {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "I thought so you know!",
                        "How do you like the hospitality down here?",
                        "Not exactly Al Kharid Inn style is it?",
                        "Well, I guess I'd better get back to work.",
                        "Don't want to get into trouble with the guards again.",
                    ],
                )
                .await?;
                let ooo: i32 = multi(
                    cx,
                    player,
                    Some(npc),
                    &["Do you get into trouble with guards often?", "I want to try and get you out of here."],
                )
                .await?;
                if ooo == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "No, not really, because I'm usually working very hard.",
                            "Come to think of it, I'd better get back to work.",
                        ],
                    )
                    .await?;
                    let often: i32 =
                        multi(cx, player, Some(npc), &["Do you enjoy it down here?", "Ok, see ya!"]).await?;
                    if often == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Of course not!", "I just don't have much choice about it a the moment."],
                        )
                        .await?;
                        let enjoy: i32 = multi(
                            cx,
                            player,
                            Some(npc),
                            &[
                                "I want to try and get you out of here.",
                                "Do you have any ideas about how we can get out of here?",
                            ],
                        )
                        .await?;
                        if enjoy == 0 {
                            Box::pin(self.ana_dialogue(cx, player, npc, Ana::TRYGETYOUOUTOFHERE)).await?;
                        } else if enjoy == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Hmmm, not really, I would have tried them already if I did.",
                                    "The guards seem to live in the compound.",
                                    "How did you get in there anyway?",
                                ],
                            )
                            .await?;
                            let mmm: i32 = multi(
                                cx,
                                player,
                                Some(npc),
                                &[
                                    "I managed to sneak past the guards.",
                                    "Huh, these guards are rubbish, it was easy to sneak past them!",
                                ],
                            )
                            .await?;
                            if mmm == 0 {
                                Box::pin(self.ana_dialogue(cx, player, npc, Ana::SNEAKEDPAST)).await?;
                            } else if mmm == 1 {
                                Box::pin(self.ana_dialogue(cx, player, npc, Ana::GUARDSRUBBISH)).await?;
                            }
                        }
                    } else if often == 1 {
                        npcsay(cx, Some(player), Some(npc), &["Goodbye and good luck!"]).await?;
                    }
                } else if ooo == 1 {
                    Box::pin(self.ana_dialogue(cx, player, npc, Ana::TRYGETYOUOUTOFHERE)).await?;
                }
            } else if menu == 1 {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "My name? Oh, how sweet, my name is Ana,",
                        "I come from Al Kharid, thought the desert might be interesting.",
                        "What a surprise I got!",
                    ],
                )
                .await?;
                let opt: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(npc),
                    false,
                    &["What kind of suprise did you get?", "Do you want to go back to Al Kharid?"],
                )
                .await?;
                //do not send over
                if opt == 0 {
                    say(cx, Some(player), Some(npc), &["What kind of surpise did you get?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Well, I was just touring the desert looking for the nomad tribe to west.",
                            "And I was set upon by these armoured men.",
                            "I think that the guards think I am an escaped prisoner.",
                            "They didn't understand that I was exploring the desert as an adventurer.",
                        ],
                    )
                    .await?;
                } else if opt == 1 {
                    say(cx, Some(player), Some(npc), &["Do you want to go back to Al Kharid?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Sure, I miss my Mum, her name is Irena and she is probably waiting for me.",
                            "how do you propose we get out of here though?",
                            "I'm sure you've noticed the many square jawed guards around here.",
                            "You look like you can handle yourself, ",
                            "but I have my doubts that you can take them all on!",
                        ],
                    )
                    .await?;
                }
            }
        }
        match c_id {
            Ana::TRYGETYOUOUTOFHERE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Wow! You're brave. How do you propose we do that?",
                        "In case you hadn't noticed, this place is quite well guarded.",
                    ],
                )
                .await?;
                let menu: i32 =
                    multi(cx, player, Some(npc), &["We could try to sneak out.", "Have you got any suggestions?"])
                        .await?;
                if menu == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "That doesn't sound very likely. How did you get in here anway?",
                            "Did you deliberately hand yourself over to the guards?",
                            "Ha, ha ha ha! Sorry, just kidding.",
                        ],
                    )
                    .await?;
                    let last: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "I managed to sneak past the guards.",
                            "Huh, these guards are rubbish, it was easy to sneak past them!",
                        ],
                    )
                    .await?;
                    if last == 0 {
                        Box::pin(self.ana_dialogue(cx, player, npc, Ana::SNEAKEDPAST)).await?;
                    } else if last == 1 {
                        Box::pin(self.ana_dialogue(cx, player, npc, Ana::GUARDSRUBBISH)).await?;
                    }
                } else if menu == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Hmmm, let me think...",
                            "Hmmm.",
                            "No, sorry...",
                            "The only thing that gets out of here is the rock that we mine.",
                            "Not even the dead get a decent funeral.",
                            "Bodies are just thrown down dissused mine holes.",
                            "It's very disrespectful...",
                        ],
                    )
                    .await?;
                    let gah: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &["Ok, I'll check around for another way to try and get out.", "How does the rock get out?"],
                    )
                    .await?;
                    if gah == 0 {
                        npcsay(cx, Some(player), Some(npc), &["Good luck!"]).await?;
                    } else if gah == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Well, in this section we mine it, ",
                                "Then someone else scoops it into a barrel. ",
                                "The barrels are loaded onto a mine cart.",
                                "Then they're desposited near the surface lift.",
                                "I have no idea where they go from there.",
                                "But that's not going to help us, is it?",
                            ],
                        )
                        .await?;
                        let kaka: i32 = multi(
                            cx,
                            player,
                            Some(npc),
                            &[
                                "Maybe? I'll come back to you when I have a plan.",
                                "Where would I get one of those barrels from?",
                            ],
                        )
                        .await?;
                        if kaka == 0 {
                            npcsay(cx, Some(player), Some(npc), &["Ok, well, I'm not going anywhere!"]).await?;
                            player.message(cx, Some("Ana nods at a nearby guard!"))?;
                            npcsay(cx, Some(player), Some(npc), &["Unless he feels generous enough to let me go!"])
                                .await?;
                            player.message(cx, Some("The guard ignores the comment."))?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &["Oh well, I'd better get back to work, you take care!"],
                            )
                            .await?;
                        } else if kaka == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Well, you would get one from around by the lift area.",
                                    "But why would you want one of those?",
                                ],
                            )
                            .await?;
                            let tjatja: i32 = multi(
                                cx,
                                player,
                                Some(npc),
                                &[
                                    "Er no reason! Just wondering.",
                                    "You could hide in one of those barrels and I could try to sneak you out!",
                                ],
                            )
                            .await?;
                            if tjatja == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &[
                                        "Hmmm, just don't get any funny ideas...",
                                        "I am not going to get into one of those barrels!",
                                        "Ok, have you got that?",
                                    ],
                                )
                                .await?;
                                Box::pin(self.ana_dialogue(cx, player, npc, Ana::GOTTHAT)).await?;
                            } else if tjatja == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &[
                                        "There is no way that you are getting me into a barrel.",
                                        "No WAY! DO you understand?",
                                    ],
                                )
                                .await?;
                                Box::pin(self.ana_dialogue(cx, player, npc, Ana::GOTTHAT)).await?;
                            }
                        }
                    }
                }
            }
            Ana::GOTTHAT => {
                let gotit: i32 = multi(
                    cx,
                    player,
                    Some(npc),
                    &["Ok, yep, I've got that.", "Well, we'll see, it might be the only way."],
                )
                .await?;
                if gotit == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Good, just make sure you keep it in mind.",
                            "Anyway, I have to get back to work.",
                            "The guards will come along soon and give us some trouble else.",
                        ],
                    )
                    .await?;
                } else if gotit == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "No, there has to be a better way!",
                            "Anyway, I have to get back to work.",
                            "The guards will come along soon and give us some trouble else.",
                        ],
                    )
                    .await?;
                }
            }
            Ana::SNEAKEDPAST => {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Hmm, impressive, but can you so easily sneak out again?",
                        "How did you manage to get through the gate?",
                    ],
                )
                .await?;
                let gosh: i32 =
                    multi_player_npc_bool_strs(cx, player, Some(npc), false, &["I have a key", "It's a trade secret!"])
                        .await?;
                //do not send over
                if gosh == 0 {
                    say(cx, Some(player), Some(npc), &["I used a key."]).await?;
                    let guard: Option<Npc> = addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::MERCENARY.id(),
                        player.get_x(cx)?,
                        player.get_y(cx)?,
                        60000,
                    )?;
                    if guard.is_some() {
                        npcsay(cx, Some(player), guard, &["I heard that! So you used a key did you?! "]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::METAL_KEY.id(), Some(false))? {
                            npcsay(cx, Some(player), guard, &["Right, we'll have that key off you!"]).await?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::METAL_KEY.id())?))?;
                        }
                        npcsay(cx, Some(player), guard, &["Guards! Guards!"]).await?;
                        nn(&guard)?.start_combat(cx, Some(player.into()))?;
                        npcsay(cx, Some(player), Some(npc), &["Oopps! See ya!"]).await?;
                        mes(cx, &["Some guards rush to help their comrade."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You are roughed up a bit by the guards as you're manhandlded into a cell."])?;
                        delay(cx, 3).await?;
                        npcsay(cx, Some(player), guard, &["Into the cell you go! I hope this teaches you a lesson."])
                            .await?;
                        player.teleport(cx, 75, 3625)?;
                    }
                } else if gosh == 1 {
                    say(cx, Some(player), Some(npc), &["It's a trade secret!"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Oh, right, well, I guess you know what you're doing.",
                            "Anyway, I have to get back to work.",
                            "The guards will come along soon and give us some trouble else.",
                        ],
                    )
                    .await?;
                }
            }
            Ana::GUARDSRUBBISH => {
                let guard: Option<Npc> = addnpc(
                    cx,
                    player.get_world(cx)?,
                    NpcId::MERCENARY.id(),
                    player.get_x(cx)?,
                    player.get_y(cx)?,
                    60000,
                )?;
                if guard.is_some() {
                    npcsay(
                        cx,
                        Some(player),
                        guard,
                        &["I heard that! So you managed to sneak in did you!", "Guards! Guards!"],
                    )
                    .await?;
                    nn(&guard)?.start_combat(cx, Some(player.into()))?;
                    npcsay(cx, Some(player), Some(npc), &["Oopps! See ya!"]).await?;
                    // a deliberate deviation (design §2, U188)
                    // The search, only with a key held, and Jagex's pacing: the next line two ticks after the search's,
                    // the beating two after it, the cell's line four after that.
                    TouristTrap::guards_search(cx, player).await?;
                    mes(cx, &["Some guards rush to help their comrade."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["You are roughed up a bit by the guards as you're manhandlded into a cell."])?;
                    delay(cx, 4).await?;
                    npcsay(cx, Some(player), guard, &["Into the cell you go! I hope this teaches you a lesson."])
                        .await?;
                    player.teleport(cx, 75, 3625)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn indirect_talkto_al_shabim(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        if npc.get_id(cx)? == NpcId::AL_SHABIM.id() {
            if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? == 6)
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? == 7)
            {
                TouristTrap::al_shabim_dialogue(cx, player, npc, AlShabim::HAVE_PLANS).await?;
            } else if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? > 7)
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::TOURIST_TRAP)? == (-1))
            {
                mes(cx, &["Al Shabim takes the technical plans off you."])?;
                delay(cx, 3).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["Thanks for the technical plans Effendi!", "We've been lost without them!"],
                )
                .await?;
            }
        }
        Ok(())
    }
    pub async fn try_to_attack_mercenarys(&self, cx: &Cx, player: Player, mut affectedmob: Option<Npc>) -> Result<()> {
        // We should probably return if the player is already in combat.
        // This should only happen if the player is trying to mage another guard while in combat.
        // We don't need them fighting two enemies at once, and we don't want them to be able
        // to get teleported if they accidentally cast on another enemy.
        if player.in_combat(cx)? {
            return Ok(());
        }
        if nn(&affectedmob)?.get_id(cx)? == NpcId::CAPTAIN_SIAD.id() {
            player.message(cx, Some("Captain Siad looks pretty aggressive."))?;
            player.message(cx, Some("Are you sure you want to attack him?"))?;
            let menu: i32 =
                multi_player_strs(cx, player, &["Yes, I want to attack him.", "Nope, I've changed my mind."]).await?;
            if menu == 0 {
                // a deliberate deviation (design §2, U188)
                // Jagex's pacing: the attack a tick after the captain's line, the search two after that.
                TouristTrap::guards_attacked(cx, player, affectedmob, affectedmob).await?;
                self.captain_siad_dialogue(cx, player, affectedmob, Siad::PUNISHED, None).await?;
            } else if menu == 1 {
                player.message(cx, Some("You change your mind about attacking the Captain."))?;
            }
        } else if ((nn(&affectedmob)?.get_id(cx)? == NpcId::MERCENARY_CAPTAIN.id())
            || (nn(&affectedmob)?.get_id(cx)? == NpcId::MERCENARY.id()))
            || (nn(&affectedmob)?.get_id(cx)? == NpcId::MERCENARY_ESCAPEGATES.id())
        {
            player.message(cx, Some("This guard looks fearsome and very aggressive."))?;
            player.message(cx, Some("Are you sure you want to attack him?"))?;
            let menu: i32 =
                multi_player_strs(cx, player, &["Yes, I want to attack him.", "Nope, I've changed my mind."]).await?;
            if menu == 0 {
                player.message(cx, Some("You decide to attack the guard."))?;
                let speaker: Option<Npc> = affectedmob;
                if nn(&affectedmob)?.get_id(cx)? == NpcId::MERCENARY_CAPTAIN.id() {
                    let helpermob: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MERCENARY.id(), 10)?;
                    if helpermob.is_some() {
                        affectedmob = helpermob;
                    }
                }
                // a deliberate deviation (design §2, U188)
                // Jagex's pacing, the attack a tick after "Guards! Guards!", and the guards' search.
                TouristTrap::guards_attacked(cx, player, speaker, affectedmob).await?;
                TouristTrap::guards_search(cx, player).await?;
                // a deliberate deviation (design §2, U192)
                // Where the guards take the player is Jagex's, decided by where it stands, not which guard it attacked:
                // in the cave the cave's guards' scene and cell, the east end's
                // (`Point.java:464-466`) at 89,801, the rest at 75,3625; above, the cell at x 91 or less, else the desert.
                if nn(&player.get_location(cx)?)?.in_tourist_trap_cave(cx)? {
                    mes(cx, &["Some guards rush to help their comrade."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["You are roughed up a bit by the guards as you're manhandlded into a cell."])?;
                    delay(cx, 4).await?;
                    npcsay(cx, Some(player), affectedmob, &["Into the cell you go! I hope this teaches you a lesson."])
                        .await?;
                    if (player.get_x(cx)? >= 79) && (player.get_y(cx)? >= 3614) {
                        player.teleport(cx, 89, 801)?;
                    } else {
                        player.teleport(cx, 75, 3625)?;
                    }
                } else if player.get_x(cx)? <= 91 {
                    player.message(cx, Some("More guards rush to catch you."))?;
                    delay(cx, 3).await?;
                    mes(cx, &["You are roughed up a bit by the guards as you're manhandlded to a cell."])?;
                    delay(cx, 5).await?;
                    npcsay(cx, Some(player), affectedmob, &["Into the cell you go! I hope this teaches you a lesson."])
                        .await?;
                    player.teleport(cx, 89, 801)?;
                } else {
                    npcsay(cx, Some(player), affectedmob, &["Guards, guards!"]).await?;
                    mes(cx, &["Nearby guards quickly grab you and rough you up a bit."])?;
                    // a deliberate deviation (design §2, U190)
                    // Jagex's pacing to the desert, two ticks, the cart leaving with the player.
                    delay(cx, 2).await?;
                    npcsay(
                        cx,
                        Some(player),
                        affectedmob,
                        &["Let's see how good you are with desert survival techniques!"],
                    )
                    .await?;
                    mes(cx, &["You're bundled into the back of a cart and blindfolded..."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["Sometime later you wake up in the desert."])?;
                    delay(cx, 2).await?;
                    let desert_loc: Point = self.desert_tp_points.get().get(
                        nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, self.desert_tp_points.get().len())?,
                    )?;
                    player.teleport(cx, desert_loc.get_x(cx)?, desert_loc.get_y(cx)?)?;
                    let water_guard: Option<Npc> = TouristTrap::take_the_water(cx, player).await?;
                    mes(cx, &["The guards move off in the cart leaving you stranded in the desert."])?;
                    if water_guard.is_some() {
                        nn(&water_guard)?.remove(cx)?;
                    }
                }
            } else if menu == 1 {
                player.message(cx, Some("You decide not to attack the guard."))?;
            }
        } else if (nn(&affectedmob)?.get_id(cx)? == NpcId::MERCENARY_LIFTPLATFORM.id())
            || (nn(&affectedmob)?.get_id(cx)? == NpcId::MERCENARY_JAILDOOR.id())
        {
            player.message(cx, Some("This guard looks fearsome and very aggressive."))?;
            player.message(cx, Some("Are you sure you want to attack him?"))?;
            let menu: i32 =
                multi_player_strs(cx, player, &["Yes, I want to attack him.", "Nope, I've changed my mind."]).await?;
            if menu == 0 {
                player.message(cx, Some("You decide to attack the guard."))?;
                // a deliberate deviation (design §2, U188)
                // Jagex's pacing, the attack a tick after "Guards! Guards!", and the guards' search; then two ticks,
                // two and four to the cell's line.
                TouristTrap::guards_attacked(cx, player, affectedmob, affectedmob).await?;
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ANA_IN_A_BARREL.id(), Some(false))? {
                    npcsay(
                        cx,
                        Some(player),
                        affectedmob,
                        &["Hey, what's in this barrel?", "Right...we'll take that off your hands!"],
                    )
                    .await?;
                    mes(cx, &["The guards drag Ana into the distance..."])?;
                    delay(cx, 2).await?;
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ANA_IN_A_BARREL.id())?))?;
                }
                TouristTrap::guards_search(cx, player).await?;
                mes(cx, &["Some guards rush to help their comrade."])?;
                delay(cx, 2).await?;
                mes(cx, &["You are roughed up a bit by the guards as you're manhandlded into a cell."])?;
                delay(cx, 4).await?;
                npcsay(cx, Some(player), affectedmob, &["Into the cell you go! I hope this teaches you a lesson."])
                    .await?;
                // a deliberate deviation (design §2, U192)
                // The cave's cell at Jagex's tile.
                player.teleport(cx, 75, 3625)?;
            } else if menu == 1 {
                player.message(cx, Some("You decide not to attack the guard."))?;
            }
        }
        Ok(())
    }
    pub async fn captain_want_to_throw_player(&self, cx: &Cx, player: Player, mut n: Option<Npc>) -> Result<()> {
        n = ifnearvisnpc(cx, Some(player), NpcId::MERCENARY.id(), 10)?;
        if n.is_some() {
            // a deliberate deviation (design §2, U190)
            // The punishments in turn, by the player's count of them kept in its cache, as Jagex's came: the three warnings,
            // then the way to the desert, its first "Guard: Ok, that does it!", its second with the guard saying the grab,
            // the rest the beating.
            let count: i32 = if player.get_cache(cx)?.has_key(cx, Some(TouristTrap::CAPTAIN_PUNISHMENTS))? {
                player.get_cache(cx)?.get_int(cx, TouristTrap::CAPTAIN_PUNISHMENTS)?
            } else {
                0
            };
            player.get_cache(cx)?.set(cx, TouristTrap::CAPTAIN_PUNISHMENTS, count + 1)?;
            let punishment: i32 = count.min(3);
            if punishment == 0 {
                player.message(cx, Some("A guard approaches you and pretends to start hiting you."))?;
                npcsay(cx, Some(player), n, &["Take that you infidel!"]).await?;
                player.message(cx, Some("The guard leans closer to you and says in a low voice."))?;
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "We're sick of having to kill every lunatic that comes along",
                        "and insults the captain, it makes such a mess.",
                        "Thankfully, he's a bit decrepid so he doesn't notice",
                        "so please, buzz off and don't come here again.",
                    ],
                )
                .await?;
            } else if punishment == 1 {
                player.message(cx, Some("The guard approaches you again kicks you slightly."))?;
                say(cx, Some(player), n, &["Ow!"]).await?;
                npcsay(cx, Some(player), n, &["Take that you mad child of a dog!"]).await?;
                player.message(cx, Some("The guard leans closer to you and says in a low voice."))?;
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "What are you doing here again?",
                        "Didn't I tell you to get out of here!",
                        "Now get lost, properly this time!",
                        "Or we may be forced to see his orders through properly.",
                    ],
                )
                .await?;
            } else if punishment == 2 {
                player
                    .message(cx, Some("A guard approaches you and looks very angry, he slaps you across the face."))?;
                npcsay(cx, Some(player), n, &["Prepare to die effendi!"]).await?;
                player.message(cx, Some("The guard leans close and whispers"))?;
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "Are you mad effendi!",
                        "This is your last chance.",
                        "Leave now and never come back.",
                        "Or I'll introduce you to my friend.",
                    ],
                )
                .await?;
                player.message(cx, Some("The guard half draws his fearsome looking scimitar."))?;
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &["And we'll be pleased to clean the mess up after you've been dispatched."],
                )
                .await?;
            } else {
                player.message(cx, Some("An angry guard approaches you and whips out his sword."))?;
                // a deliberate deviation (design §2, U190)
                // Jagex's three shapes, each two ticks to the guard's first line: the first time "Guard: Ok, that does it!",
                // the grab two ticks before the cart with 4 damage; the second, the guard saying the grab, the cart with 5
                // damage after its wait; then the beating, the damage two ticks on, of 5 or 6, the cart two after that.
                delay(cx, 2).await?;
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        Some(format!(
                            "{}Ok, that does it!",
                            (if count == 3 { "Guard: ".to_string() } else { "".to_string() })
                        )),
                        Some("You're in serious trouble now!".to_string()),
                    ],
                )
                .await?;
                if count > 4 {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            Some(player.get_text(cx, "TouristTrapCaptainWantsToThrowPlayerOkMenWeNeedToTeachThis")?),
                            Some("about desert survival techniques.".to_string()),
                        ],
                    )
                    .await?;
                    mes(cx, &["The guards grab you and beat you up."])?;
                    delay(cx, 2).await?;
                    player.damage(cx, data_conversions::random(cx, 5, 6)?)?;
                    delay(cx, 2).await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &["Ok men, we need to teach this person a thing or two", "about desert survival techniques."],
                    )
                    .await?;
                    if count == 3 {
                        mes(cx, &["The guards grab you and rough you up a bit."])?;
                        delay(cx, 2).await?;
                    } else {
                        npcsay(cx, Some(player), n, &["The guards grab you and rough you up a bit."]).await?;
                    }
                    player.damage(cx, if count == 3 { 4 } else { 5 })?;
                }
                mes(cx, &["You're grabed and manhandled onto a cart."])?;
                // a deliberate deviation (design §2, U190)
                // Jagex's way from the cart, as the mercenaries': two ticks a line, the water taken in the desert and the
                // cart's line with the player there.
                delay(cx, 2).await?;
                mes(cx, &["Sometime later you're dumped in the middle of the desert."])?;
                delay(cx, 2).await?;
                let desert_loc: Point = self.desert_tp_points.get().get(
                    nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, self.desert_tp_points.get().len())?,
                )?;
                player.teleport(cx, desert_loc.get_x(cx)?, desert_loc.get_y(cx)?)?;
                let water_guard: Option<Npc> = TouristTrap::take_the_water(cx, player).await?;
                mes(cx, &["The guards move off in the cart leaving you stranded in the desert."])?;
                if water_guard.is_some() {
                    nn(&water_guard)?.remove(cx)?;
                }
            }
        }
        Ok(())
    }
    pub async fn fail_escape_ana_in_barrel(&self, cx: &Cx, player: Player, mut n: Option<Npc>) -> Result<()> {
        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ANA_IN_A_BARREL.id(), Some(false))? {
            n = addnpc(cx, player.get_world(cx)?, NpcId::MERCENARY.id(), player.get_x(cx)?, player.get_y(cx)?, 60000)?;
            delay_none(cx).await?;
            npcsay(
                cx,
                Some(player),
                n,
                &[
                    "Hey, where d'ya think you're going with that barrel?",
                    "You should know that they go out on the cart!",
                    "We'd better check this out!",
                ],
            )
            .await?;
            player.message(cx, Some("The guards prize the lid off the barrel."))?;
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ANA_IN_A_BARREL.id())?))?;
            npcsay(cx, Some(player), n, &["Blimey! It's a jail break!", "They're making a break for it!"]).await?;
            let ana: Option<Npc> =
                addnpc(cx, player.get_world(cx)?, NpcId::ANA.id(), player.get_x(cx)?, player.get_y(cx)?, 30000)?;
            delay_none(cx).await?;
            npcsay(
                cx,
                Some(player),
                ana,
                &["I could have told you we wouldn't get away with it!", "Now look at the mess you've caused!"],
            )
            .await?;
            player.message(cx, Some("The guards grab Ana and drag her away."))?;
            if ana.is_some() {
                nn(&ana)?.remove(cx)?;
            }
            mes(cx, &["@gre@Ana: Hey, watch it with the hands buster."])?;
            delay(cx, 3).await?;
            mes(cx, &["@gre@Ana: These are the upper market slaves clothes doncha know!"])?;
            delay(cx, 3).await?;
            npcsay(cx, Some(player), n, &["Right, we'd better teach you a lesson as well!"]).await?;
            mes(cx, &["The guards rough you up a bit."])?;
            delay(cx, 3).await?;
            npcsay(
                cx,
                Some(player),
                n,
                &[
                    Some(player.get_text(cx, "TouristTrapFailEscapeAnaInBarrelRightLadsStuff")?),
                    Some("Specially for our most honoured guests.".to_string()),
                ],
            )
            .await?;
            player.message(cx, Some("The guards drag you away to a cell."))?;
            mes(cx, &["@yel@Guards: There you go, we hope you 'dig' you're stay here."])?;
            delay(cx, 3).await?;
            mes(cx, &["@yel@Guards: Har! Har! Har!"])?;
            delay(cx, 3).await?;
            if n.is_some() {
                nn(&n)?.remove(cx)?;
            }
            player.teleport(cx, 75, 3626)?;
        }
        Ok(())
    }
    pub async fn fail_window_ana_in_barrel(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ANA_IN_A_BARREL.id(), Some(false))? {
            mes(cx, &["You focus all of your strength on the bar. Your muscles ripple!"])?;
            delay(cx, 3).await?;
            mes(cx, &["You manage to bend the bars on the window ."])?;
            delay(cx, 3).await?;
            mes(cx, &["You'll never get Ana in the Barrel through the window."])?;
            delay(cx, 3).await?;
            mes(cx, &["The barrel is just too big."])?;
            delay(cx, 3).await?;
            mes(cx, &["@gre@Ana: Don't think for one minute ..."])?;
            delay(cx, 3).await?;
            mes(cx, &["@gre@Ana: you're gonna get me through that window!"])?;
            delay(cx, 3).await?;
        }
        Ok(())
    }
    pub async fn attempt_bend_bar(&self, cx: &Cx, player: Player) -> Result<()> {
        mes(cx, &["You focus all of your strength on the bar. Your muscles ripple!"])?;
        delay(cx, 3).await?;
        if player.get_x(cx)? <= 89 {
            let attempt: i32 = data_conversions::random(cx, 0, 1)?;
            if attempt == 0 {
                //fail-cell
                mes(cx, &["You find it hard to bend the bar, perhaps you should try again?"])?;
                delay(cx, 3).await?;
                let stay: i32 = multi_player_strs(
                    cx,
                    player,
                    &["Yes, I'll try to bend the bar again.", "No, I'm going to give up."],
                )
                .await?;
                if stay == 0 {
                    Box::pin(self.attempt_bend_bar(cx, player)).await?;
                } else if stay == 1 {
                    mes(cx, &["You decide to stay in the cell."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Maybe they'll let you out soon?"])?;
                    delay(cx, 3).await?;
                }
            } else {
                //success-cell
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ANA_IN_A_BARREL.id(), Some(false))? {
                    self.fail_window_ana_in_barrel(cx, player, None).await?;
                } else {
                    mes(cx, &["You manage to bend the bar and climb out of the window."])?;
                    delay(cx, 3).await?;
                    player.inc_exp(cx, skill::strength(cx)?.id(cx)?, 40, true)?;
                    player.teleport(cx, 90, 802)?;
                    player.message(cx, Some("You land near some rough rocks, which you may be able to climb."))?;
                }
            }
        } else {
            let attempt: i32 = data_conversions::random(cx, 0, 1)?;
            if attempt == 0 {
                //fail-hill
                mes(cx, &["You find it hard to bend the bar, perhaps you should try again?"])?;
                delay(cx, 3).await?;
                let stay: i32 = multi_player_strs(
                    cx,
                    player,
                    &["Yes, I'll try to bend the bar again.", "No, I'm going to give up."],
                )
                .await?;
                if stay == 0 {
                    Box::pin(self.attempt_bend_bar(cx, player)).await?;
                } else if stay == 1 {
                    mes(cx, &["You decide to stay in the cell."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Maybe they'll let you out soon?"])?;
                    delay(cx, 3).await?;
                }
            } else {
                //success-hill
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ANA_IN_A_BARREL.id(), Some(false))? {
                    //from the hill outside the window (fail-safe)
                    self.fail_window_ana_in_barrel(cx, player, None).await?;
                } else {
                    mes(cx, &["You manage to bend the bar !"])?;
                    delay(cx, 3).await?;
                    player.inc_exp(cx, skill::strength(cx)?.id(cx)?, 40, true)?;
                    player.teleport(cx, 89, 802)?;
                    player.message(cx, Some("You climb back inside the cell."))?;
                }
            }
        }
        Ok(())
    }
    pub fn succeed_rate(&self, cx: &Cx, player: Player) -> Result<bool> {
        let random: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 5)?;
        if (random == 4) || (random == 3) {
            return Ok(false);
        } else {
            return Ok(true);
        }
    }
    pub fn player_armed(&self, cx: &Cx, player: Player) -> Result<Armed> {
        for robes in Arr::of(TouristTrap::ALLOW).to_vec() {
            self.allowed.get().add(robes);
        }
        for pos in Arr::of(TouristTrap::RESTRICTED).to_vec() {
            self.wield_pos.get().add(pos);
        }
        let mut has_armour: bool = false;
        let mut has_weapon: bool = false;
        let mut wieldpos: i32 = 0;
        if nn(&config(cx)?)?.want_equipment_tab(cx)? {
            let mut item: Option<Item> = None;
            {
                let mut i: i32 = 0;
                while i < fastrsc_content_api::api::model::container::equipment::SLOT_COUNT {
                    'next17: {
                        item = player.get_carried_items(cx)?.get_equipment(cx)?.get(cx, i)?;
                        if item.is_none() {
                            break 'next17;
                        }
                        if (nn(&nn(&item)?.get_def(cx, player.get_world(cx)?)?)?.get_wield_position(cx)? > 5)
                            && self.allowed.get().contains(&nn(&item)?.get_catalog_id(cx)?)
                        {
                            break 'next17;
                        }
                        if self
                            .wield_pos
                            .get()
                            .contains(&nn(&nn(&item)?.get_def(cx, player.get_world(cx)?)?)?.get_wield_position(cx)?)
                        {
                            if nn(&nn(&item)?.get_def(cx, player.get_world(cx)?)?)?.get_wield_position(cx)? == 3 {
                                if fastrsc_java::string::to_lower_case(
                                    &nn(&nn(&item)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                                )
                                .contains("shield")
                                {
                                    has_armour = true;
                                } else {
                                    has_weapon = true;
                                }
                            } else if nn(&nn(&item)?.get_def(cx, player.get_world(cx)?)?)?.get_wield_position(cx)? == 4
                            {
                                has_weapon = true;
                            } else {
                                has_armour = true;
                            }
                        }
                    }
                    i += 1;
                }
            }
        } else {
            {
                for item in player.get_carried_items(cx)?.get_inventory(cx)?.get_items(cx)?.to_vec() {
                    if (item.is_wielded(cx)?
                        && (nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_wield_position(cx)? > 5))
                        && self.allowed.get().contains(&item.get_catalog_id(cx)?)
                    {
                        continue;
                    }
                    wieldpos = nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_wield_position(cx)?;
                    if item.is_wielded(cx)? && self.wield_pos.get().contains(&wieldpos) {
                        if wieldpos == 3 {
                            if fastrsc_java::string::to_lower_case(
                                &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                            )
                            .contains("shield")
                            {
                                has_armour = true;
                            } else {
                                has_weapon = true;
                            }
                        } else if wieldpos == 4 {
                            has_weapon = true;
                        } else {
                            has_armour = true;
                        }
                    }
                }
            }
        }
        if has_weapon && has_armour {
            return Ok(Armed::BOTH);
        } else if has_weapon {
            return Ok(Armed::WEAPON);
        } else if has_armour {
            return Ok(Armed::ARMOUR);
        } else {
            return Ok(Armed::NONE);
        }
    }
    pub fn delayed_return_slave(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        let caught18: Result<()> = (|| -> Result<()> {
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                cx,
                Some(
                    SingleEvent::new_world_player_i32_str_duplication_strategy_with(
                        cx,
                        player.get_world(cx)?,
                        None,
                        nn(&config(cx)?)?.game_tick(cx)? * 50,
                        "Tourist Trap Delayed Return Slave",
                        DuplicationStrategy::ALLOW_MULTIPLE,
                        Rc::new(TouristTrapAnon1 { outer: self.rc(), n: n.clone() }),
                    )?
                    .into(),
                ),
            )?;
            Ok(())
        })();
        if let Err(e) = caught18 {
            if e.is(Throwable::Exception) {
                cx.statics::<TouristTrapStatics>()?.logger.get().catching(cx, e.clone())?;
            } else {
                return Err(e);
            }
        }
        Ok(())
    }
}
impl QuestInterface for TouristTrap {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::TOURIST_TRAP);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Tourist trap (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.tourist_trap.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some(""))?;
            delay_none(cx).await?;
            player.message(cx, Some("@yel@                          !!!  Well Done !!!   "))?;
            delay_none(cx).await?;
            player.message(cx, Some(""))?;
            delay_none(cx).await?;
            player.message(cx, Some("@gre@***********************************************************"))?;
            delay_none(cx).await?;
            player.message(cx, Some("@gre@*** You have completed the 'Tourist Trap' Quest ! ***"))?;
            delay_none(cx).await?;
            player.message(cx, Some("@gre@***********************************************************"))?;
            delay_none(cx).await?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.tourist_trap.get().reward(cx)?;
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            Ok(())
        })
    }
}
impl AttackNpcTrigger for TouristTrap {
    fn block_attack_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok((player.get_quest_stage_quest_interface(cx, self.rc())? >= 0)
            && ((((((npc.get_id(cx)? == NpcId::CAPTAIN_SIAD.id()) || (npc.get_id(cx)? == NpcId::MERCENARY.id()))
                || (npc.get_id(cx)? == NpcId::MERCENARY_ESCAPEGATES.id()))
                || (npc.get_id(cx)? == NpcId::MERCENARY_LIFTPLATFORM.id()))
                || (npc.get_id(cx)? == NpcId::MERCENARY_JAILDOOR.id()))
                || ((npc.get_id(cx)? == NpcId::MERCENARY_CAPTAIN.id())
                    && (player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .count_id_i32(cx, ItemId::METAL_KEY.id())?
                        < 1))));
    }
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, affectedmob: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            self.try_to_attack_mercenarys(cx, player, Some(affectedmob)).await?;
            Ok(())
        })
    }
}
impl KillNpcTrigger for TouristTrap {
    fn block_kill_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::MERCENARY_CAPTAIN.id());
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::MERCENARY_CAPTAIN.id() {
                player.message(cx, Some("You kill the captain!"))?;
                if (player.get_quest_stage_quest_interface(cx, self.rc())? == 1)
                    && (!player.get_cache(cx)?.has_key(cx, Some("first_kill_captn"))?)
                {
                    player.get_cache(cx)?.store(cx, Some("first_kill_captn"), true)?;
                }
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::METAL_KEY.id(), Some(false))? {
                    give(cx, Some(player), ItemId::METAL_KEY.id(), 1)?;
                    mes(cx, &["The mercenary captain drops a metal key on the floor."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You quickly grab the key and add it to your inventory."])?;
                    delay(cx, 3).await?;
                }
            }
            Ok(())
        })
    }
}
impl OpBoundTrigger for TouristTrap {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok((((((((obj.get_id(cx)? == TouristTrap::JAIL_DOOR) && (obj.get_x(cx)? == 88))
            && (obj.get_y(cx)? == 801))
            || (((obj.get_id(cx)? == TouristTrap::WINDOW) && ((obj.get_x(cx)? == 90) || (obj.get_x(cx)? == 89)))
                && (obj.get_y(cx)? == 802)))
            || (obj.get_id(cx)? == TouristTrap::TENT_DOOR_1))
            || (obj.get_id(cx)? == TouristTrap::TENT_DOOR_2))
            || (obj.get_id(cx)? == TouristTrap::CAVE_JAIL_DOOR))
            || (obj.get_id(cx)? == TouristTrap::STURDY_IRON_GATE));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((obj.get_id(cx)? == TouristTrap::WINDOW) && ((obj.get_x(cx)? == 90) || (obj.get_x(cx)? == 89)))
                && (obj.get_y(cx)? == 802)
            {
                mes(cx, &["You search the window."])?;
                delay(cx, 3).await?;
                mes(cx, &["After some time you find that one of the bars looks weak,  "])?;
                delay(cx, 3).await?;
                mes(cx, &["you may be able to bend one of the bars. "])?;
                delay(cx, 3).await?;
                mes(cx, &["Would you like to try ?"])?;
                delay(cx, 3).await?;
                let menu: i32 =
                    multi_player_strs(cx, player, &["Yes, I'll bend the bar.", "No, I'd better stay here."]).await?;
                if menu == 0 {
                    self.attempt_bend_bar(cx, player).await?;
                } else if menu == 1 {
                    mes(cx, &["You decide to stay in the cell."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Maybe they'll let you out soon?"])?;
                    delay(cx, 3).await?;
                }
            } else if ((obj.get_id(cx)? == TouristTrap::JAIL_DOOR) && (obj.get_x(cx)? == 88)) && (obj.get_y(cx)? == 801)
            {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CELL_DOOR_KEY.id(), Some(false))? {
                    player.message(cx, Some("You unlock the door and walk through."))?;
                    do_door(cx, obj, player)?;
                } else {
                    mes(cx, &["You need a key to unlock this door,"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["And you don't seem to have one that fits."])?;
                    delay(cx, 3).await?;
                }
            } else if obj.get_id(cx)? == TouristTrap::TENT_DOOR_1 {
                if player.get_y(cx)? <= 793 {
                    player.teleport(cx, 171, 795)?;
                } else {
                    let mut n: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::BEDABIN_NOMAD_GUARD.id(), 5)?;
                    if n.is_none() {
                        n = addnpc(
                            cx,
                            player.get_world(cx)?,
                            NpcId::BEDABIN_NOMAD_GUARD.id(),
                            player.get_x(cx)?,
                            player.get_y(cx)?,
                            60000,
                        )?;
                        delay_none(cx).await?;
                    }
                    nn(&n)?.teleport(cx, 170, 794)?;
                    match player.get_quest_stage_quest_interface(cx, self.rc())? {
                        8 | 9 | 10 | -1 => {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "Sorry, but you can't use the tent without permission.",
                                    "But thanks for your help to the Bedabin people.",
                                ],
                            )
                            .await?;
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::TECHNICAL_PLANS.id(),
                                Some(false),
                            )? {
                                npcsay(cx, Some(player), n, &["And we'll take those plans off your hands as well!"])
                                    .await?;
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::TECHNICAL_PLANS.id())?))?;
                            }
                        }
                        _ => {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &["Sorry, this is a private tent, no one is allowed in.", "Orders of Al Shabim..."],
                            )
                            .await?;
                        }
                    }
                }
            } else if obj.get_id(cx)? == TouristTrap::TENT_DOOR_2 {
                /*if(p.getY() >= 805) {
                    p.teleport(169, 804);
                } else {
                    p.teleport(171, 806);
                }*/
                do_tent_door(cx, obj, player)?;
            } else if obj.get_id(cx)? == TouristTrap::CAVE_JAIL_DOOR {
                // a deliberate deviation (design §2, U189): Jagex's pick here, the lowest index within 4 tiles, as the
                // recordings show.
                let mut n: Option<Npc> = lowestnearvisnpc(cx, player, NpcId::MERCENARY_JAILDOOR.id(), 4)?;
                if n.is_some() {
                    if player.get_x(cx)? >= 72 {
                        if !ifheld(cx, player, ItemId::ROCKS.id(), 15)? {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "Hey, move away from the gate.",
                                    "If you wanna get out, you're gonna have to mine for it.",
                                    "You're gonna have to bring me 15 loads of rocks - in one go!",
                                    "And then I'll let you out.",
                                    "You can go back and work with the other slaves then!",
                                ],
                            )
                            .await?;
                        } else {
                            say(cx, Some(player), n, &["Hey, I have your rocks here, let me out."]).await?;
                            // The rocks may be gone by the end of the line, and are taken whole or not at all, a deliberate deviation (design §2, U182).
                            if !ifheld(cx, player, ItemId::ROCKS.id(), 15)? {
                                return Ok(());
                            }
                            for i in 0..15 {
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::ROCKS.id())?))?;
                            }
                            npcsay(cx, Some(player), n, &["Ok, ok, come on out."]).await?;
                            player.teleport(cx, 71, 3626)?;
                            player.message(cx, Some("The guard unlocks the gate and lets you out."))?;
                            player.teleport(cx, 69, 3625)?;
                        }
                    } else {
                        npcsay(cx, Some(player), n, &["Hey, move away from that gate!"]).await?;
                    }
                }
            } else if obj.get_id(cx)? == TouristTrap::STURDY_IRON_GATE {
                if player.get_y(cx)? >= 3617 {
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::WROUGHT_IRON_KEY.id(), Some(false))? {
                        player.message(cx, Some("You use the wrought iron key to unlock the gate."))?;
                        player.teleport(cx, player.get_x(cx)?, player.get_y(cx)? - 1)?;
                    } else {
                        mes(cx, &["You need a key to unlock this door,"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["And you don't seem to have one that fits."])?;
                        delay(cx, 3).await?;
                    }
                } else {
                    player.message(cx, Some("You push the gate open and walk through."))?;
                    player.teleport(cx, player.get_x(cx)?, player.get_y(cx)? + 1)?;
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for TouristTrap {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(obj.get_id(cx)?),
            &[
                Obj::from(TouristTrap::IRON_GATE),
                Obj::from(TouristTrap::ROCK_1),
                Obj::from(TouristTrap::WOODEN_DOORS),
                Obj::from(TouristTrap::DESK),
                Obj::from(TouristTrap::BOOKCASE),
                Obj::from(TouristTrap::CAPTAINS_CHEST),
            ],
        )? || ((obj.get_id(cx)? == TouristTrap::STONE_GATE) && (player.get_y(cx)? >= 735)));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == TouristTrap::STONE_GATE) && (player.get_y(cx)? >= 735) {
                if command == "go through" {
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ANA_IN_A_BARREL.id(), Some(false))? {
                        player.message(cx, Some("you go through the gate"))?;
                        player.teleport(cx, 62, 732)?;
                    } else {
                        if player.get_quest_stage_quest_interface(cx, self.rc())? == 9 {
                            mes(cx, &["Ana looks out of the barrel..."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["@gre@Ana: Hey great, we're at the Shantay Pass!"])?;
                            delay(cx, 3).await?;
                            // Ana in the barrel may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::ANA_IN_A_BARREL.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 10)?;
                            let ana: Option<Npc> = addnpc(
                                cx,
                                player.get_world(cx)?,
                                NpcId::ANA.id(),
                                player.get_x(cx)?,
                                player.get_y(cx)?,
                                60000,
                            )?;
                            nn(&ana)?.teleport(cx, player.get_x(cx)?, player.get_y(cx)? + 1)?;
                            if ana.is_some() {
                                delay_none(cx).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    ana,
                                    &[
                                        "Great! Thanks for getting me out of that mine!",
                                        "And that barrel wasn't too bad anyway!",
                                        "Pop by again sometime, I'm sure we'll have a barrel of laughs!",
                                        "Oh! I nearly forgot, here's a key I found in the tunnels.",
                                        "It might be of some use to you, not sure what it opens.",
                                    ],
                                )
                                .await?;
                                give(cx, Some(player), ItemId::WROUGHT_IRON_KEY.id(), 1)?;
                                mes(cx, &["Ana spots Irena and waves..."])?;
                                delay(cx, 3).await?;
                                npcsay(cx, Some(player), ana, &["Hi Mum!", "Sorry, I have to go now!"]).await?;
                                nn(&ana)?.remove(cx)?;
                            }
                            let irena: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::IRENA.id(), 15)?;
                            if irena.is_some() {
                                npcsay(cx, Some(player), irena, &["Hi Ana!"]).await?;
                                self.reward_menu(cx, player, irena, true).await?;
                                player.get_cache(cx)?.remove(cx, Some("tried_ana_barrel"))?;
                            }
                        } else {
                            //should not have an ana in barrel in other stages
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::ANA_IN_A_BARREL.id())?))?;
                        }
                    }
                } else if command == "look" {
                    mes(cx, &["You look at the huge Stone Gate."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["On the gate is a large poster, it reads."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@gre@The Desert is a VERY Dangerous place...do not enter if you are scared of dying."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@gre@Beware of high temperatures, sand storms, robbers, and slavers..."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@gre@No responsibility is taken by Shantay "])?;
                    delay(cx, 3).await?;
                    mes(cx, &["@gre@If anything bad should happen to you in any circumstances whatsoever."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Despite this warning lots of people seem to pass through the gate."])?;
                    delay(cx, 3).await?;
                }
            } else if obj.get_id(cx)? == TouristTrap::IRON_GATE {
                if command == "open" {
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ANA_IN_A_BARREL.id(), Some(false))? {
                        self.fail_escape_ana_in_barrel(cx, player, None).await?;
                        return Ok(());
                    } else if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::METAL_KEY.id(), Some(false))? {
                        player.message(cx, Some("This gate is locked, you'll need a key to open it."))?;
                    } else {
                        let armed_val: Armed = self.player_armed(cx, player)?;
                        // armed player makes mercenary not follow slave dialogue but that of weapon/armour
                        if (player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::SLAVES_ROBE_BOTTOM.id())?
                            && player
                                .get_carried_items(cx)?
                                .get_equipment(cx)?
                                .has_equipped(cx, ItemId::SLAVES_ROBE_TOP.id())?)
                            && (armed_val == Armed::NONE)
                        {
                            let guard: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MERCENARY.id(), 5)?;
                            if guard.is_some() {
                                player.message(cx, Some("A guard notices you as you try to slip past..."))?;
                                npcsay(cx, Some(player), guard, &["Hey! Where do you think you're going?"]).await?;
                                nn(&guard)?.set_chasing(cx, Some(player))?;
                                npcsay(cx, Some(player), guard, &["Guards! Slave escaping!"]).await?;
                                if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                                    player.message(cx, Some("No other guards come to the rescue."))?;
                                    return Ok(());
                                }
                                if player.get_x(cx)? <= 91 {
                                    // sent to jail
                                    self.mercenary_dialogue(cx, player, guard, Mercenary::THROW_PRISON).await?;
                                } else {
                                    // sent to desert
                                    // a deliberate deviation (design §2, U188)
                                    // The guards' search on the way to the desert.
                                    TouristTrap::guards_search(cx, player).await?;
                                    self.mercenary_dialogue(cx, player, guard, Mercenary::LEAVE_DESERT).await?;
                                }
                            }
                            return Ok(());
                        }
                        mes(cx, &["You use the metal key to unlock the gates."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You manage to sneak past the guards!."])?;
                        delay(cx, 3).await?;
                        do_gate_player_game_object(cx, player, obj).await?;
                        player.message(cx, Some("The gate swings open."))?;
                        delay(cx, 2).await?;
                        player.message(cx, Some("The gates close behind you."))?;
                        let mut n: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MERCENARY_ESCAPEGATES.id(), 15)?;
                        if n.is_some() {
                            if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) { // no dialogue after quest on just opening gates
                                // todo change the coords going in and going out.
                            } else {
                                if armed_val != Armed::NONE {
                                    match armed_val {
                                        Armed::WEAPON => {
                                            npcsay(
                                                cx,
                                                Some(player),
                                                n,
                                                &["Oi You with the weapon, what are you doing?"],
                                            )
                                            .await?;
                                        }
                                        Armed::ARMOUR => {
                                            npcsay(
                                                cx,
                                                Some(player),
                                                n,
                                                &["Oi You with the armour on, what are you doing?"],
                                            )
                                            .await?;
                                        }
                                        _ => {
                                            npcsay(
                                                cx,
                                                Some(player),
                                                n,
                                                &["Oi You with the weapon and armour, what are you doing?"],
                                            )
                                            .await?;
                                        }
                                    }
                                    npcsay(cx, Some(player), n, &["You don't belong in here!"]).await?;
                                    player.message(cx, Some("More guards come to arrest you."))?;
                                    nn(&n)?.start_combat(cx, Some(player.into()))?;
                                    npcsay(cx, Some(player), n, &["Right, you're going in the cell!"]).await?;
                                    mes(cx, &["You're outnumbered by all the guards."])?;
                                    delay(cx, 3).await?;
                                    mes(cx, &["They man-handle you into a cell."])?;
                                    delay(cx, 3).await?;
                                    player.teleport(cx, 89, 801)?;
                                }
                            }
                        }
                    }
                } else if command == "search" {
                    mes(cx, &["You search the gate."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Inside the compound you can see that there are lots of slaves mining away."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["They all seem to be dressed in dirty disgusting desert rags."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["And equiped only with a mining pick."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Each slave is chained to a rock where they seemingly mine all day long."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Guards patrol the area extensively."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["But you might be able to sneak past them if you try to blend in."])?;
                    delay(cx, 3).await?;
                }
            } else if obj.get_id(cx)? == TouristTrap::ROCK_1 {
                player.message(cx, Some("You start climbing the rocky elevation."))?;
                if !self.succeed_rate(cx, player)? {
                    player.message(cx, Some("You slip a little and tumble the rest of the way down the slope."))?;
                    player.damage(cx, 7)?;
                }
                player.teleport(cx, 93, 799)?;
            } else if obj.get_id(cx)? == TouristTrap::WOODEN_DOORS {
                if command == "open" {
                    mes(cx, &["You push the door."])?;
                    delay(cx, 3).await?;
                    say(cx, Some(player), None, &["Ugh!"]).await?;
                    if player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::SLAVES_ROBE_BOTTOM.id())?
                        && player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::SLAVES_ROBE_TOP.id())?
                    {
                        mes(cx, &["The door opens with some effort "])?;
                        delay(cx, 3).await?;
                        if (obj.get_x(cx)? == 81) && (obj.get_y(cx)? == 3633) {
                            player.teleport(cx, 82, 802)?;
                            return Ok(());
                        }
                        player.teleport(cx, 82, 3630)?;
                        mes(cx, &["The huge doors open into a dark, dank and smelly tunnel."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["The associated smells of a hundred sweaty miners greets your nostrils."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["And your ears ring with the 'CLANG CLANG CLANG' as metal hits rock."])?;
                        delay(cx, 3).await?;
                    } else {
                        let mut n: Option<Npc> = addnpc_world_i32_i32_i32(
                            cx,
                            player.get_world(cx)?,
                            NpcId::DRAFT_MERCENARY_GUARD.id(),
                            player.get_x(cx)?,
                            player.get_y(cx)?,
                        )?;
                        player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                            cx,
                            Some(
                                SingleEvent::new_with(
                                    cx,
                                    player.get_world(cx)?,
                                    None,
                                    nn(&config(cx)?)?.game_tick(cx)? * 50,
                                    "Draft Mercenary Talk Delay",
                                    Rc::new(TouristTrapAnon2 {
                                        outer: self.rc(),
                                        player: player.clone(),
                                        n: n.clone(),
                                    }),
                                )?
                                .into(),
                            ),
                        )?;
                        delay(cx, 2).await?;
                        npcsay(cx, Some(player), n, &["Oi You!"]).await?;
                        mes(cx, &["A guard notices you and approaches..."])?;
                        delay(cx, 3).await?;
                        nn(&n)?.start_combat(cx, Some(player.into()))?;
                        npcsay(cx, Some(player), n, &["Hey, you're no slave, where do you think you're going!"])
                            .await?;
                        npcsay(cx, Some(player), n, &["Guards, guards!"]).await?;
                        if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                            player.message(cx, Some("No other guards come to the rescue."))?;
                            return Ok(());
                        }
                        self.mercenary_dialogue(cx, player, n, Mercenary::THROW_PRISON).await?;
                    }
                } else if command == "watch" {
                    if (obj.get_x(cx)? == 81) && (obj.get_y(cx)? == 3633) {
                        player.message(cx, Some("Nothing much seems to happen."))?;
                    } else {
                        mes(cx, &["You watch the doors for some time."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You notice that only slaves seem to go down there."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You might be able to sneak down if you pass as a slave."])?;
                        delay(cx, 3).await?;
                    }
                }
            } else if obj.get_id(cx)? == TouristTrap::DESK {
                mes(cx, &["You search the captains desk while he's not looking."])?;
                delay(cx, 3).await?;
                if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CELL_DOOR_KEY.id(), Some(false))?
                    && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::METAL_KEY.id(), Some(false))?)
                    && (((player.get_quest_stage_quest_interface(cx, self.rc())? >= 0)
                        && (player.get_quest_stage_quest_interface(cx, self.rc())? <= 9))
                        || player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::WROUGHT_IRON_KEY.id(),
                            Some(false),
                        )?)
                {
                    mes(cx, &["...but you find nothing of interest."])?;
                    delay(cx, 3).await?;
                    return Ok(());
                }
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CELL_DOOR_KEY.id(), Some(false))? {
                    mes(cx, &["You find a cell door key."])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::CELL_DOOR_KEY.id(), 1)?;
                }
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::METAL_KEY.id(), Some(false))? {
                    mes(cx, &["You find a large metalic key."])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::METAL_KEY.id(), 1)?;
                }
                //only after player has past to stage of wrought iron key
                if (!((player.get_quest_stage_quest_interface(cx, self.rc())? >= 0)
                    && (player.get_quest_stage_quest_interface(cx, self.rc())? <= 9)))
                    && (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::WROUGHT_IRON_KEY.id(),
                        Some(false),
                    )?)
                {
                    mes(cx, &["You find a large wrought iron key."])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::WROUGHT_IRON_KEY.id(), 1)?;
                }
            } else if obj.get_id(cx)? == TouristTrap::BOOKCASE {
                if command == "search" {
                    player.message(cx, Some("You notice several books on the subject of Sailing."))?;
                    if !player.get_cache(cx)?.has_key(cx, Some("sailing"))? {
                        player.get_cache(cx)?.store(cx, Some("sailing"), true)?;
                    }
                } else if command == "look" {
                    player.message(cx, Some("The captain seems to collect lots of books!"))?;
                }
            } else if obj.get_id(cx)? == TouristTrap::CAPTAINS_CHEST {
                if player.get_cache(cx)?.has_key(cx, Some("tourist_chest"))?
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                {
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BEDOBIN_COPY_KEY.id(), Some(false))? {
                        if !player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::TECHNICAL_PLANS.id(),
                            Some(false),
                        )? {
                            mes(cx, &["While the Captain's distracted, you quickly unlock the chest."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["You use the Bedobin Copy Key to open the chest."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["You open the chest and take out the plans."])?;
                            delay(cx, 3).await?;
                            give(cx, Some(player), ItemId::TECHNICAL_PLANS.id(), 1)?;
                            if !player.get_cache(cx)?.has_key(cx, Some("tech_plans"))? {
                                player.get_cache(cx)?.store(cx, Some("tech_plans"), true)?;
                            }
                        } else {
                            player.message(cx, Some("The chest is empty."))?;
                        }
                        if player.get_cache(cx)?.has_key(cx, Some("sailing"))? {
                            player.get_cache(cx)?.remove(cx, Some("sailing"))?;
                        }
                        if player.get_cache(cx)?.has_key(cx, Some("tourist_chest"))? {
                            player.get_cache(cx)?.remove(cx, Some("tourist_chest"))?;
                        }
                    } else {
                        if player.get_cache(cx)?.has_key(cx, Some("sailing"))? {
                            player.get_cache(cx)?.remove(cx, Some("sailing"))?;
                        }
                        if player.get_cache(cx)?.has_key(cx, Some("tourist_chest"))? {
                            player.get_cache(cx)?.remove(cx, Some("tourist_chest"))?;
                        }
                        player.message(cx, Some("This chest needs a key!"))?;
                    }
                } else {
                    let mut n: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::CAPTAIN_SIAD.id(), 5)?;
                    if n.is_none() {
                        let npc: Option<Npc> =
                            addnpc_world_i32_i32_i32(cx, player.get_world(cx)?, NpcId::CAPTAIN_SIAD.id(), 85, 1745)?;
                        player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                            cx,
                            Some(
                                SingleEvent::new_with(
                                    cx,
                                    player.get_world(cx)?,
                                    None,
                                    nn(&config(cx)?)?.game_tick(cx)? * 490,
                                    "Captain Siad Despawn Delay",
                                    Rc::new(TouristTrapAnon4 {
                                        outer: self.rc(),
                                        player: player.clone(),
                                        npc: npc.clone(),
                                    }),
                                )?
                                .into(),
                            ),
                        )?;
                        n = npc;
                        delay(cx, 2).await?;
                    }
                    self.captain_siad_dialogue(cx, player, n, -1, Some(obj)).await?;
                }
            }
            Ok(())
        })
    }
}
impl OpNpcTrigger for TouristTrap {
    fn block_op_npc(&self, cx: &Cx, player: Player, npc: Npc, command: String) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::MERCENARY_CAPTAIN.id())
            && fastrsc_java::string::equals_ignore_case(&command, "watch"));
    }
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (npc.get_id(cx)? == NpcId::MERCENARY_CAPTAIN.id())
                && fastrsc_java::string::equals_ignore_case(&command, "watch")
            {
                mes(cx, &["You watch the Mercenary Captain for some time."])?;
                delay(cx, 3).await?;
                mes(cx, &["He has a large metal key attached to his belt."])?;
                delay(cx, 3).await?;
                mes(cx, &["You notice that he usually gets his men to do his dirty work."])?;
                delay(cx, 3).await?;
            }
            Ok(())
        })
    }
}
impl PlayerRangeNpcTrigger for TouristTrap {
    fn block_player_range_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok((player.get_quest_stage_quest_interface(cx, self.rc())? >= 0)
            && ((((((npc.get_id(cx)? == NpcId::CAPTAIN_SIAD.id()) || (npc.get_id(cx)? == NpcId::MERCENARY.id()))
                || (npc.get_id(cx)? == NpcId::MERCENARY_ESCAPEGATES.id()))
                || (npc.get_id(cx)? == NpcId::MERCENARY_LIFTPLATFORM.id()))
                || (npc.get_id(cx)? == NpcId::MERCENARY_JAILDOOR.id()))
                || ((npc.get_id(cx)? == NpcId::MERCENARY_CAPTAIN.id())
                    && (player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .count_id_i32(cx, ItemId::METAL_KEY.id())?
                        < 1))));
    }
    fn on_player_range_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            self.try_to_attack_mercenarys(cx, player, Some(npc)).await?;
            Ok(())
        })
    }
}
impl SpellNpcTrigger for TouristTrap {
    fn block_spell_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        let quest_stage: bool = player.get_quest_stage_quest_interface(cx, self.rc())? >= 0;
        let is_merc: bool = ((((npc.get_id(cx)? == NpcId::CAPTAIN_SIAD.id())
            || (npc.get_id(cx)? == NpcId::MERCENARY.id()))
            || (npc.get_id(cx)? == NpcId::MERCENARY_ESCAPEGATES.id()))
            || (npc.get_id(cx)? == NpcId::MERCENARY_LIFTPLATFORM.id()))
            || (npc.get_id(cx)? == NpcId::MERCENARY_JAILDOOR.id());
        let is_merc_captain: bool = (npc.get_id(cx)? == NpcId::MERCENARY_CAPTAIN.id())
            && (player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::METAL_KEY.id())? < 1);
        // Check if we're already in combat. If we are, then we can mage.
        if player.in_combat(cx)? {
            // Make sure that we're casting on the same NPC we're fighting
            let mut victim: Option<Npc> = None;
            if nn(&nn(&player.get_combat_event(cx)?)?.get_attacker(cx)?)?.is_npc(cx)? {
                victim = match nn(&player.get_combat_event(cx)?)?.get_attacker(cx)? {
                    Some(x) => Some(cx.cast::<Npc>(x)?),
                    None => None,
                };
            } else if nn(&nn(&player.get_combat_event(cx)?)?.get_victim(cx)?)?.is_npc(cx)? {
                victim = match nn(&player.get_combat_event(cx)?)?.get_victim(cx)? {
                    Some(x) => Some(cx.cast::<Npc>(x)?),
                    None => None,
                };
            }
            if victim.is_some() && (nn(&victim)?.get_uuid(cx)? == npc.get_uuid(cx)?) {
                // Cast on them
                return Ok(false);
            }
        }
        return Ok(quest_stage && (is_merc || is_merc_captain));
    }
    fn on_spell_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            self.try_to_attack_mercenarys(cx, player, Some(n)).await?;
            Ok(())
        })
    }
}
impl TalkNpcTrigger for TouristTrap {
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(npc.get_id(cx)?),
            &[
                Obj::from(NpcId::IRENA.id()),
                Obj::from(NpcId::MERCENARY.id()),
                Obj::from(NpcId::MERCENARY_CAPTAIN.id()),
                Obj::from(NpcId::MERCENARY_ESCAPEGATES.id()),
                Obj::from(NpcId::CAPTAIN_SIAD.id()),
                Obj::from(NpcId::MINING_SLAVE.id()),
                Obj::from(NpcId::ESCAPING_MINING_SLAVE.id()),
                Obj::from(NpcId::BEDABIN_NOMAD.id()),
                Obj::from(NpcId::BEDABIN_NOMAD_GUARD.id()),
                Obj::from(NpcId::AL_SHABIM.id()),
                Obj::from(NpcId::MERCENARY_LIFTPLATFORM.id()),
                Obj::from(NpcId::MERCENARY_JAILDOOR.id()),
                Obj::from(NpcId::ANA.id()),
            ],
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::IRENA.id() {
                self.irena_dialogue(cx, player, npc, -1).await?;
            } else if npc.get_id(cx)? == NpcId::MERCENARY.id() {
                self.mercenary_dialogue(cx, player, Some(npc), -1).await?;
            } else if npc.get_id(cx)? == NpcId::MERCENARY_CAPTAIN.id() {
                self.mercenary_captain_dialogue(cx, player, npc, -1).await?;
            } else if npc.get_id(cx)? == NpcId::MERCENARY_ESCAPEGATES.id() {
                self.mercenary_inside_dialogue(cx, player, npc, -1).await?;
            } else if npc.get_id(cx)? == NpcId::MINING_SLAVE.id() {
                self.slave_dialogue(cx, player, npc, -1).await?;
            } else if npc.get_id(cx)? == NpcId::ESCAPING_MINING_SLAVE.id() {
                self.escaping_slave_dialogue(cx, player, npc).await?;
            } else if npc.get_id(cx)? == NpcId::BEDABIN_NOMAD.id() {
                self.bedabin_nomad_dialogue(cx, player, npc, -1).await?;
            } else if npc.get_id(cx)? == NpcId::BEDABIN_NOMAD_GUARD.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    8 | 9 | 10 | -1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Sorry, but you can't use the tent without permission.",
                                "But thanks for your help to the Bedabin people.",
                            ],
                        )
                        .await?;
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::TECHNICAL_PLANS.id(),
                            Some(false),
                        )? {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &["And we'll take those plans off your hands as well!"],
                            )
                            .await?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::TECHNICAL_PLANS.id())?))?;
                        }
                    }
                    _ => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Sorry, this is a private tent, no one is allowed in.", "Orders of Al Shabim..."],
                        )
                        .await?;
                    }
                }
            } else if npc.get_id(cx)? == NpcId::AL_SHABIM.id() {
                TouristTrap::al_shabim_dialogue(cx, player, npc, -1).await?;
            } else if npc.get_id(cx)? == NpcId::CAPTAIN_SIAD.id() {
                self.captain_siad_dialogue(cx, player, Some(npc), -1, None).await?;
            } else if npc.get_id(cx)? == NpcId::MERCENARY_LIFTPLATFORM.id() {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                    npcsay(cx, Some(player), Some(npc), &["Move along please, don't want any trouble today!"]).await?;
                    return Ok(());
                }
                npcsay(cx, Some(player), Some(npc), &["Yes, what do you want?"]).await?;
                let menu: i32 = multi(
                    cx,
                    player,
                    Some(npc),
                    &["Nothing thanks - sorry for disturbing you.", "Your head on a stick."],
                )
                .await?;
                if menu == 0 {
                    npcsay(cx, Some(player), Some(npc), &["Well...I guess that's Ok, get on your way though."]).await?;
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(npc), &["Why you ungrateful whelp...I'll teach you some manners."])
                        .await?;
                    if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                        npc.start_combat(cx, Some(player.into()))?;
                    } else {
                        mes(cx, &["The guard shouts for help."])?;
                        delay(cx, 3).await?;
                        npc.start_combat(cx, Some(player.into()))?;
                        mes(cx, &["Other guards start arriving."])?;
                        delay(cx, 3).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[Some(player.get_text(cx, "TouristTrapMercenaryLiftPlatformGetThemMen")?)],
                        )
                        .await?;
                        player.message(cx, Some("The guards rough you up a bit and then drag you to a cell."))?;
                        player.teleport(cx, 76, 3625)?;
                    }
                }
            } else if npc.get_id(cx)? == NpcId::MERCENARY_JAILDOOR.id() {
                npcsay(cx, Some(player), Some(npc), &["Yeah, what do you want?"]).await?;
                let menu: i32 = multi(
                    cx,
                    player,
                    Some(npc),
                    &["What are you guarding?", "Oh, nothing sorry for disturbing you.", "Your head on a stick."],
                )
                .await?;
                if menu == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "I'm guarding troublesome prisoners.",
                            "They think they can get away with attacking the guards.",
                            "Well, we taught them a thing or two.",
                        ],
                    )
                    .await?;
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(npc), &["I should think so to, now get back to work."]).await?;
                } else if menu == 2 {
                    npcsay(cx, Some(player), Some(npc), &["Why you ungrateful whelp...I'll teach you some manners."])
                        .await?;
                    if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                        npc.start_combat(cx, Some(player.into()))?;
                    } else {
                        mes(cx, &["The guard shouts for help."])?;
                        delay(cx, 3).await?;
                        npc.start_combat(cx, Some(player.into()))?;
                        mes(cx, &["Other guards start arriving."])?;
                        delay(cx, 3).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[Some(player.get_text(cx, "TouristTrapMercenaryLiftPlatformGetThemMen")?)],
                        )
                        .await?;
                        player.message(cx, Some("The guards rough you up a bit and then drag you to a cell."))?;
                        player.teleport(cx, 76, 3625)?;
                    }
                }
            } else if npc.get_id(cx)? == NpcId::ANA.id() {
                self.ana_dialogue(cx, player, npc, -1).await?;
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for TouristTrap {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((item.get_catalog_id(cx)? == ItemId::PROTOTYPE_THROWING_DART.id())
            && (npc.get_id(cx)? == NpcId::AL_SHABIM.id()));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (npc.get_id(cx)? == NpcId::AL_SHABIM.id())
                && player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::PROTOTYPE_THROWING_DART.id(),
                    Some(false),
                )?
            {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 7 {
                    TouristTrap::al_shabim_dialogue(cx, player, npc, AlShabim::MADE_WEAPON).await?;
                } else if (player.get_quest_stage_quest_interface(cx, self.rc())? > 7)
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["Where did you get this from Effendi!", "I'll have to confiscate this for your own safety!"],
                    )
                    .await?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::PROTOTYPE_THROWING_DART.id())?))?;
                }
            }
            Ok(())
        })
    }
}
pub struct TouristTrapAnon1 {
    outer: Rc<TouristTrap>,
    n: Option<Npc>,
}
impl SingleEventHooks for TouristTrapAnon1 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        changenpc(cx, self.n, NpcId::MINING_SLAVE.id(), true)?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.touristtrap.TouristTrap$3"
    }
}
pub struct TouristTrapAnon3 {
    outer: Rc<TouristTrap>,
    n: Option<Npc>,
}
impl SingleEventHooks for TouristTrapAnon3 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        nn(&self.n)?.remove(cx)?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.touristtrap.TouristTrap$1$1"
    }
}
pub struct TouristTrapAnon2 {
    outer: Rc<TouristTrap>,
    player: Player,
    n: Option<Npc>,
}
impl SingleEventHooks for TouristTrapAnon2 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        npc_yell(cx, self.player, self.n, &["Is that the time, I ought to be going."])?;
        this.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
            cx,
            Some(
                SingleEvent::new_with(
                    cx,
                    this.get_world(cx)?,
                    None,
                    nn(&self.n)?.get_config(cx)?.game_tick(cx)? * 5,
                    "Draft Mercenary Remove",
                    Rc::new(TouristTrapAnon3 { outer: self.outer.clone(), n: self.n.clone() }),
                )?
                .into(),
            ),
        )?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.touristtrap.TouristTrap$1"
    }
}
pub struct TouristTrapAnon5 {
    outer: Rc<TouristTrap>,
    npc: Option<Npc>,
}
impl SingleEventHooks for TouristTrapAnon5 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        nn(&self.npc)?.remove(cx)?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.touristtrap.TouristTrap$2$1"
    }
}
pub struct TouristTrapAnon4 {
    outer: Rc<TouristTrap>,
    player: Player,
    npc: Option<Npc>,
}
impl SingleEventHooks for TouristTrapAnon4 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        npc_yell(cx, self.player, self.npc, &["Ah, time for my evening snooze!"])?;
        this.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
            cx,
            Some(
                SingleEvent::new_with(
                    cx,
                    this.get_world(cx)?,
                    None,
                    nn(&self.npc)?.get_config(cx)?.game_tick(cx)? * 5,
                    "Captain Siad Remove",
                    Rc::new(TouristTrapAnon5 { outer: self.outer.clone(), npc: self.npc.clone() }),
                )?
                .into(),
            ),
        )?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.touristtrap.TouristTrap$2"
    }
}
/*
 * The guards' search as Jagex's took the keys (U188): each key held on a draw of its own, the cell door key on 1 in
 * 6 and the main gate key on 1 in 4, each with its line, the cell door key's first.
 */
java_enum!(Armed { NONE, ARMOUR, WEAPON, BOTH });
impl Armed {}
pub struct Irene {
    me: Weak<Irene>,
}
impl Irene {
    pub const WHENDIDSHEGO: i32 = 0;
    pub const WHATDIDSHEGO: i32 = 1;
    pub const REWARD: i32 = 2;
    pub const LOOKFORDAUGHTER: i32 = 3;
    pub const GETBACKDAUGHTER: i32 = 4;
    pub fn new(cx: &Cx) -> Result<Rc<Irene>> {
        Ok(Rc::new_cyclic(|me| Irene { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Irene> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct Mercenary {
    me: Weak<Mercenary>,
}
impl Mercenary {
    pub const THROW_PLAYER: i32 = 0;
    pub const PLACE_START: i32 = 1;
    pub const PLACE_SECOND: i32 = 2;
    pub const ORDER_KILL_PEOPLE: i32 = 3;
    pub const GUARDING_FIRST: i32 = 4;
    pub const GUARDING_SECOND: i32 = 5;
    pub const ANA_FIRST: i32 = 6;
    pub const ANA_SECOND: i32 = 7;
    pub const LEAVE_DESERT: i32 = 8;
    pub const THROW_PRISON: i32 = 9;
    pub fn new(cx: &Cx) -> Result<Rc<Mercenary>> {
        Ok(Rc::new_cyclic(|me| Mercenary { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Mercenary> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct MercenaryCaptain {
    me: Weak<MercenaryCaptain>,
}
impl MercenaryCaptain {
    pub const GUARDING: i32 = 0;
    pub const DONTSCAREME: i32 = 1;
    pub const MUSTBESOMETHINGICANDO: i32 = 2;
    pub fn new(cx: &Cx) -> Result<Rc<MercenaryCaptain>> {
        Ok(Rc::new_cyclic(|me| MercenaryCaptain { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MercenaryCaptain> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct Slave {
    me: Weak<Slave>,
}
impl Slave {
    pub const NEWRECRUIT: i32 = 0;
    pub const UNDOTHEM: i32 = 1;
    pub const GIVEITAGO: i32 = 2;
    pub fn new(cx: &Cx) -> Result<Rc<Slave>> {
        Ok(Rc::new_cyclic(|me| Slave { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Slave> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct MercenaryInside {
    me: Weak<MercenaryInside>,
}
impl MercenaryInside {
    pub const PINEAPPLES: i32 = 0;
    pub const UNDERSTAND: i32 = 1;
    pub fn new(cx: &Cx) -> Result<Rc<MercenaryInside>> {
        Ok(Rc::new_cyclic(|me| MercenaryInside { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MercenaryInside> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct BedabinNomad {
    me: Weak<BedabinNomad>,
}
impl BedabinNomad {
    pub const JUGOFWATER: i32 = 0;
    pub const FULLWATERSKIN: i32 = 1;
    pub const BUCKETOFWATER: i32 = 2;
    pub const SHANTAYPASS: i32 = 3;
    pub const PLACE: i32 = 4;
    pub fn new(cx: &Cx) -> Result<Rc<BedabinNomad>> {
        Ok(Rc::new_cyclic(|me| BedabinNomad { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BedabinNomad> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct AlShabim {
    me: Weak<AlShabim>,
}
impl AlShabim {
    pub const WHATISTHISPLACE: i32 = 0;
    pub const HAVE_PLANS: i32 = 1;
    pub const MADE_WEAPON: i32 = 2;
    pub fn new(cx: &Cx) -> Result<Rc<AlShabim>> {
        Ok(Rc::new_cyclic(|me| AlShabim { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<AlShabim> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct Siad {
    me: Weak<Siad>,
}
impl Siad {
    pub const PREPARETODIE: i32 = 0;
    pub const SLAVESBROKENFREE: i32 = 1;
    pub const FIREFIRE: i32 = 2;
    pub const TWOMINUTES: i32 = 3;
    pub const ERM: i32 = 4;
    pub const SERVICE: i32 = 5;
    pub const DRAGON: i32 = 6;
    pub const LONELY: i32 = 7;
    pub const PLANS: i32 = 8;
    pub const SUCCEED: i32 = 9;
    pub const BOOKS: i32 = 10;
    pub const PUNISHED: i32 = 11;
    pub fn new(cx: &Cx) -> Result<Rc<Siad>> {
        Ok(Rc::new_cyclic(|me| Siad { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Siad> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct Ana {
    me: Weak<Ana>,
}
impl Ana {
    pub const TRYGETYOUOUTOFHERE: i32 = 0;
    pub const GOTTHAT: i32 = 1;
    pub const SNEAKEDPAST: i32 = 2;
    pub const GUARDSRUBBISH: i32 = 3;
    pub fn new(cx: &Cx) -> Result<Rc<Ana>> {
        Ok(Rc::new_cyclic(|me| Ana { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Ana> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
