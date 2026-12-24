// Translated from fastrsc/content/plugins/authentic/quests/members/FamilyCrest.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::shared::constants::quest::Quest;
use crate::plugins::shared::constants::quest::QuestStatics;
use crate::plugins::shared::model::quest_reward::QuestReward;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::external::gauntlets::Gauntlets;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct FamilyCrest {
    me: Weak<FamilyCrest>,
}
impl FamilyCrest {
    pub fn new(cx: &Cx) -> Result<Rc<FamilyCrest>> {
        Ok(Rc::new_cyclic(|me| FamilyCrest { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<FamilyCrest> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    /// NPCS: #309 - Dimintheis - quest starter #310 - Chef - 1st son in catherby
    /// #307 - man in alkharid #314 - wizard 3rd son.
    pub async fn dimintheis_dialogue(cx: &Cx, player: Player, npc: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)? {
                0 => {
                    rune_script::npcsay(cx, &["Hello, my name is Dimintheis", "Of the noble family of Fitzharmon"])
                        .await?;
                    //do not send over
                    let menu: i32 = rune_script::multi_bool_strs(
                        cx,
                        false,
                        &[
                            "Why would a nobleman live in a little hut like this?",
                            "You're rich then?, can I have some money?",
                            "Hi, I am bold adventurer",
                        ],
                    )
                    .await?;
                    if menu == 0 {
                        rune_script::say(cx, &["Why would a nobleman live in a little hut like this?"]).await?;
                        rune_script::npcsay(
                            cx,
                            &["The king has taken my estate from me", "Until I can show him my family crest"],
                        )
                        .await?;
                        let first: i32 =
                            rune_script::multi(cx, &["Why would he do that?", "So where is this crest?"]).await?;
                        if first == 0 {
                            Box::pin(FamilyCrest::dimintheis_dialogue(cx, player, npc, Dimintheis::TRADITION)).await?;
                        } else if first == 1 {
                            Box::pin(FamilyCrest::dimintheis_dialogue(cx, player, npc, Dimintheis::THREE_SONS)).await?;
                        }
                    } else if menu == 1 {
                        rune_script::say(cx, &["You're rich then?", "Can I have some money?"]).await?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "Lousy beggar",
                                "There's to many of your sort about these days",
                                "If I gave money to each of you who asked",
                                "I'd be living on the streets myself",
                            ],
                        )
                        .await?;
                    } else if menu == 2 {
                        rune_script::say(cx, &["Hi, I am a bold adventurer"]).await?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "An adventurer hmm?",
                                "I may have an adventure for you",
                                "I desperatly need my family crest returning to me",
                            ],
                        )
                        .await?;
                        let menu2: i32 = rune_script::multi_bool_strs(
                            cx,
                            false,
                            &[
                                "Why are you so desperate for it?",
                                "So where is this crest?",
                                "I'm not interested in that adventure right now",
                            ],
                        )
                        .await?;
                        //do not send over
                        if menu2 == 0 {
                            rune_script::say(cx, &["Why are you desperate for it?"]).await?;
                            Box::pin(FamilyCrest::dimintheis_dialogue(cx, player, npc, Dimintheis::TRADITION)).await?;
                        } else if menu2 == 1 {
                            rune_script::say(cx, &["so where is this crest?"]).await?;
                            Box::pin(FamilyCrest::dimintheis_dialogue(cx, player, npc, Dimintheis::THREE_SONS)).await?;
                        } else if menu2 == 2 {
                            rune_script::say(cx, &["I'm not interested in that adventure right now"]).await?;
                        }
                    }
                }
                1 => {
                    rune_script::say(cx, &["Where did you say I could find Caleb?"]).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "I heard word that my son Caleb is alive trying to earn his fortune",
                            "As a great chef, far away in the lands beyond white wolf mountain",
                        ],
                    )
                    .await?;
                }
                2 | 3 | 4 | 5 | 6 | 7 | 8 => {
                    let mut gave_crest: bool = false;
                    if rune_script::ifheld(cx, ItemId::FAMILY_CREST.id(), 1)? {
                        rune_script::say(cx, &["I have retrieved your crest"]).await?;
                        rune_script::mes(cx, &["You give the crest to Dimintheis"])?;
                        rune_script::delay(cx, 3).await?;
                        // The crest may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                        if !rune_script::ifheld(cx, ItemId::FAMILY_CREST.id(), 1)? {
                            return Ok(());
                        }
                        rune_script::remove(cx, ItemId::FAMILY_CREST.id(), 1)?;
                        gave_crest = true;
                    } else if (rune_script::ifheld(cx, ItemId::CREST_FRAGMENT_ONE.id(), 1)?
                        && rune_script::ifheld(cx, ItemId::CREST_FRAGMENT_TWO.id(), 1)?)
                        && rune_script::ifheld(cx, ItemId::CREST_FRAGMENT_THREE.id(), 1)?
                    {
                        rune_script::say(cx, &["I have retrieved your crest"]).await?;
                        rune_script::mes(cx, &["You give the parts of the crest to Dimintheis"])?;
                        // The crest parts may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                        if ((!rune_script::ifheld(cx, ItemId::CREST_FRAGMENT_ONE.id(), 1)?)
                            || (!rune_script::ifheld(cx, ItemId::CREST_FRAGMENT_TWO.id(), 1)?))
                            || (!rune_script::ifheld(cx, ItemId::CREST_FRAGMENT_THREE.id(), 1)?)
                        {
                            return Ok(());
                        }
                        rune_script::remove(cx, ItemId::CREST_FRAGMENT_ONE.id(), 1)?;
                        rune_script::remove(cx, ItemId::CREST_FRAGMENT_TWO.id(), 1)?;
                        rune_script::remove(cx, ItemId::CREST_FRAGMENT_THREE.id(), 1)?;
                        gave_crest = true;
                    }
                    if gave_crest {
                        player.get_cache(cx)?.remove(cx, Some("north_leverA"))?;
                        player.get_cache(cx)?.remove(cx, Some("south_lever"))?;
                        player.get_cache(cx)?.remove(cx, Some("north_leverB"))?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "Thankyou for your kindness",
                                "I cannot express my gratitude enough",
                                "You truly are a great hero",
                            ],
                        )
                        .await?;
                        player
                            .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)
                            .await?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "How can I reward you I wonder?",
                                "I suppose these gauntlets would make a good reward",
                                "If you die you will always retain these gauntlets",
                            ],
                        )
                        .await?;
                        rune_script::mes(cx, &["Dimintheis gives you a pair of gauntlets"])?;
                        rune_script::give(cx, ItemId::STEEL_GAUNTLETS.id(), 1)?;
                        player.get_cache(cx)?.set(cx, "famcrest_gauntlets", Gauntlets::STEEL.id())?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "These gautlets can be granted extra powers",
                                "Take them to one of my boys, they can each do something to them",
                                "Though they can only receive one of the three powers",
                            ],
                        )
                        .await?;
                        return Ok(());
                    }
                    rune_script::npcsay(cx, &["How are you doing finding the crest"]).await?;
                    rune_script::say(cx, &["I don't have it yet"]).await?;
                }
                -1 => {
                    rune_script::npcsay(cx, &["Thankyou for saving our family honour", "We will never forget you"])
                        .await?;
                    if nn(&config(cx)?)?.can_retrieve_post_quest_items(cx)? {
                        let gauntlets_id: i32 =
                            Gauntlets::get_by_id(cx, FamilyCrest::get_gauntlet_enchantment(cx, player)?)?.catalog_id();
                        // Recover gauntlets without dying
                        if ((!rune_script::ifheld(cx, gauntlets_id, 1)?) && (!rune_script::ifworn(cx, gauntlets_id)?))
                            && (!nn(&player.get_bank(cx)?)?.has_item_id(cx, gauntlets_id)?)
                        {
                            if rune_script::multi(cx, &["You're welcome!", "I've lost my gauntlets"]).await? != 1 {
                                return Ok(());
                            }
                            rune_script::npcsay(
                                cx,
                                &[
                                    "That's unfortunate",
                                    "However they are magically bound to you",
                                    "You can get them back by simply dying",
                                ],
                            )
                            .await?;
                            if rune_script::multi(cx, &["Oh okay I'll go do that", "I don't want to die!"]).await? != 1
                            {
                                return Ok(());
                            }
                            rune_script::npcsay(
                                cx,
                                &["I guess that's fair enough", "Thankfully I know a bit of magic myself"],
                            )
                            .await?;
                            rune_script::mes(cx, &["Dimintheis produces your gauntlets and hands them to you"])?;
                            rune_script::give(cx, gauntlets_id, 1)?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::npcsay(
                                cx,
                                &["There you are", "I trust you'll take better care of them this time"],
                            )
                            .await?;
                        } else {
                            FamilyCrest::disenchant_gauntlets(cx, player, npc).await?;
                        }
                    }
                }
                _ => {}
            }
        }
        match c_id {
            Dimintheis::THREE_SONS => {
                rune_script::npcsay(
                    cx,
                    &[
                        "Well my 3 sons took it with them many years ago",
                        "When they rode out to fight in the war",
                        "Against the undead necromancer and his army",
                        "I didn't hear from them for many years and mourned them dead",
                        "However recently I heard word that my son Caleb is alive",
                        "trying to earn his fortune",
                        "As a great chef, far away in the lands beyond white wolf mountain",
                    ],
                )
                .await?;
                let menu3: i32 = rune_script::multi_bool_strs(
                    cx,
                    false,
                    &["Ok I will help you", "I'm not interested in that adventure right now"],
                )
                .await?;
                //do not send over
                if menu3 == 0 {
                    rune_script::say(cx, &["Ok, I will help you"]).await?;
                    rune_script::npcsay(cx, &["I thank you greatly", "If you find Caleb send him my love"]).await?;
                    player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST, 1)?; // QUEST STARTED.
                } else if menu3 == 1 {
                    rune_script::say(cx, &["I'm not interested in that adventure right now"]).await?;
                }
            }
            Dimintheis::TRADITION => {
                rune_script::npcsay(
                    cx,
                    &[
                        "We have this tradition in the Varrocian arostocracy",
                        "Each noble family has an ancient crest",
                        "This represents the honour and lineage of the family",
                        "If you are to lose this crest, the family's estate is given to the crown",
                        "until the crest is returned",
                        "In times past when there was much infighting between the various families",
                        "Capturing a family's crest meant you captured their land",
                    ],
                )
                .await?;
                rune_script::say(cx, &["so where is this crest?"]).await?;
                Box::pin(FamilyCrest::dimintheis_dialogue(cx, player, npc, Dimintheis::THREE_SONS)).await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn disenchant_gauntlets(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        let gold_cost: i32 = 200000;
        let drunk_dragons: i32 = 3;
        if player.get_carried_items(cx)?.get_inventory(cx)?.has_catalog_id(
            cx,
            Gauntlets::get_by_id(cx, FamilyCrest::get_gauntlet_enchantment(cx, player)?)?.catalog_id(),
        )? && (FamilyCrest::get_gauntlet_enchantment(cx, player)? != Gauntlets::STEEL.id())
        {
            let has_bought_drinks: bool = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                cx,
                ItemId::BLURBERRY_BARMAN_DRUNK_DRAGON.id(),
                Some(false),
            )? >= drunk_dragons;
            let has_made_drinks: bool = player.get_carried_items(cx)?.get_inventory(cx)?.count_id(
                cx,
                ItemId::DRUNK_DRAGON.id(),
                Some(false),
            )? >= drunk_dragons;
            if (has_bought_drinks || has_made_drinks)
                && (player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())? >= gold_cost)
            {
                if rune_script::multi(cx, &["You're welcome", "I've got your stuff, let's do this"]).await? == 1 {
                    for i in 0..drunk_dragons {
                        rune_script::mes(cx, &["You give a Drunk dragon to Dimintheis"])?;
                        rune_script::delay(cx, 3).await?;
                        // The drinks or coins may be gone by this pass, the drinks given come back, a deliberate deviation (design §2, U179).
                        if (!ifheld(
                            cx,
                            player,
                            if has_bought_drinks {
                                ItemId::BLURBERRY_BARMAN_DRUNK_DRAGON.id()
                            } else {
                                ItemId::DRUNK_DRAGON.id()
                            },
                            drunk_dragons - i,
                        )?) || (!ifheld(cx, player, ItemId::COINS.id(), gold_cost)?)
                        {
                            if i > 0 {
                                rune_script::give(
                                    cx,
                                    if has_bought_drinks {
                                        ItemId::BLURBERRY_BARMAN_DRUNK_DRAGON.id()
                                    } else {
                                        ItemId::DRUNK_DRAGON.id()
                                    },
                                    i,
                                )?;
                            }
                            return Ok(());
                        }
                        if has_bought_drinks {
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::BLURBERRY_BARMAN_DRUNK_DRAGON.id())?))?;
                        } else if has_made_drinks {
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::DRUNK_DRAGON.id())?))?;
                        }
                    }
                    rune_script::mes(cx, &[format!("You give {} coins to Dimintheis", gold_cost).as_str()])?;
                    rune_script::delay(cx, 3).await?;
                    // The coins may be gone by the end of the talk, the drinks given come back, a deliberate deviation (design §2, U179).
                    if !ifheld(cx, player, ItemId::COINS.id(), gold_cost)? {
                        rune_script::give(
                            cx,
                            if has_bought_drinks {
                                ItemId::BLURBERRY_BARMAN_DRUNK_DRAGON.id()
                            } else {
                                ItemId::DRUNK_DRAGON.id()
                            },
                            drunk_dragons,
                        )?;
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), gold_cost)?))?;
                    rune_script::mes(cx, &["You give your gauntlets to Dimintheis"])?;
                    rune_script::delay(cx, 3).await?;
                    let mut item_to_remove: Option<Item> = player.get_carried_items(cx)?.get_equipment(cx)?.get(
                        cx,
                        player.get_carried_items(cx)?.get_equipment(cx)?.search_equipment_for_item(
                            cx,
                            Gauntlets::get_by_id(cx, FamilyCrest::get_gauntlet_enchantment(cx, player)?)?.catalog_id(),
                        )?,
                    )?;
                    if item_to_remove.is_none() {
                        item_to_remove = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                            cx,
                            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                                cx,
                                Gauntlets::get_by_id(cx, FamilyCrest::get_gauntlet_enchantment(cx, player)?)?
                                    .catalog_id(),
                                Some(false),
                            )?,
                        )?;
                    }
                    // The gauntlets may be gone by the end of the talk, the drinks and coins given come back, a deliberate deviation (design §2, U179).
                    if item_to_remove.is_none() {
                        rune_script::give(
                            cx,
                            if has_bought_drinks {
                                ItemId::BLURBERRY_BARMAN_DRUNK_DRAGON.id()
                            } else {
                                ItemId::DRUNK_DRAGON.id()
                            },
                            drunk_dragons,
                        )?;
                        rune_script::give(cx, ItemId::COINS.id(), gold_cost)?;
                        return Ok(());
                    }
                    let _ = player.get_carried_items(cx)?.remove(cx, item_to_remove)?;
                    rune_script::mes(cx, &["Dimintheis takes your gauntlets"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["He mutters some words that you don't understand"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["He hands you back a pair of steel gauntlets"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::give(cx, Gauntlets::STEEL.catalog_id(), 1)?;
                    player.get_cache(cx)?.set(cx, "famcrest_gauntlets", Gauntlets::STEEL.id())?;
                    rune_script::npcsay(cx, &["It's done", "Just don't tell my kids about this"]).await?;
                }
            } else {
                if rune_script::multi(cx, &["You're welcome", "I may have made an error in judgement..."]).await? == 1 {
                    rune_script::npcsay(cx, &["How so?"]).await?;
                    let mut choice: i32 = rune_script::multi(
                        cx,
                        &[
                            "I should have sided with the demon",
                            "While I love my enchanted gauntlets, I would like a different enchantment",
                        ],
                    )
                    .await?;
                    if choice == 0 {
                        rune_script::npcsay(cx, &["Bit late for that now..."]).await?;
                    } else if choice == 1 {
                        rune_script::npcsay(cx, &["Alright I can disenchant your gauntlets", "If you do me a favor"])
                            .await?;
                        rune_script::say(cx, &["I'm all ears"]).await?;
                        rune_script::npcsay(
                            cx,
                            &[Some(format!(
                                "I'm going to need {} Drunk dragons and {} coins",
                                drunk_dragons, gold_cost
                            ))],
                        )
                        .await?;
                        choice = rune_script::multi(
                            cx,
                            &["Sure no problem", "No way", "How am I supposed to get a dragon drunk?"],
                        )
                        .await?;
                        if choice == 2 {
                            rune_script::npcsay(
                                cx,
                                &[
                                    "You don't",
                                    "It's a fancy-schmancy cocktail made by the little folk that live in trees",
                                ],
                            )
                            .await?;
                            rune_script::multi(
                                cx,
                                &["Sure I can do that", "That seems like too much effort, I'll pass"],
                            )
                            .await?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
    // All recreated/reconstructed
    pub async fn free_player_dialogue(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        if npc.get_id(cx)? == NpcId::DIMINTHEIS.id() {
            rune_script::npcsay(cx, &["Hello traveller, can't talk now", "maybe you can come back later"]).await?;
        } else if npc.get_id(cx)? == NpcId::JOHNATHON.id() {
            rune_script::npcsay(cx, &["I am so very tired, leave me to rest"]).await?;
        } else if npc.get_id(cx)? == NpcId::AVAN.id() {
            rune_script::npcsay(cx, &["Can't you see I'm busy?"]).await?;
        }
        Ok(())
    }
    pub fn get_gauntlet_enchantment(cx: &Cx, player: Player) -> Result<i32> {
        let caught3: Result<()> = 'try3: {
            return Ok(tri!('try3, tri!('try3, player.get_cache(cx)).get_int(cx, "famcrest_gauntlets")));
            Ok(())
        };
        if let Err(e) = caught3 {
            if e.is(Throwable::Exception) {
                return Ok(Gauntlets::STEEL.id());
            } else {
                return Err(e);
            }
        }
        #[allow(unreachable_code)]
        {
            unreachable!("Java's control flow does not reach here")
        }
    }
    pub fn inspect_lever(&self, cx: &Cx, player: Player, object_id: i32) -> Result<()> {
        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)? == (-1) {
            player.message(cx, Some("nothing interesting happens"))?;
            // SAID SO ON WIKI.
            return Ok(());
        }
        let mut lever_name: Option<String> = None;
        if object_id == 316 {
            lever_name = Some("north_leverA".to_string());
        } else if object_id == 317 {
            lever_name = Some("south_lever".to_string());
        } else if object_id == 318 {
            lever_name = Some("north_leverB".to_string());
        }
        player.message(
            cx,
            Some(&format!(
                "The lever is {}",
                (if player.get_cache(cx)?.has_key(cx, lever_name.as_deref())?
                    && player.get_cache(cx)?.get_boolean(cx, lever_name.as_deref())?
                {
                    "down".to_string()
                } else {
                    "up".to_string()
                })
            )),
        )?;
        Ok(())
    }
    pub fn do_lever(&self, cx: &Cx, player: Player, object_id: i32) -> Result<()> {
        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)? == (-1) {
            player.message(cx, Some("nothing interesting happens"))?;
            // SAID SO ON WIKI.
            return Ok(());
        }
        if !player.get_cache(cx)?.has_key(cx, Some("north_leverA"))? {
            player.get_cache(cx)?.store(cx, Some("north_leverA"), false)?;
            player.get_cache(cx)?.store(cx, Some("south_lever"), false)?;
            player.get_cache(cx)?.store(cx, Some("north_leverB"), false)?;
        }
        let mut lever_name: Option<String> = None;
        if object_id == 316 {
            lever_name = Some("north_leverA".to_string());
        } else if object_id == 317 {
            lever_name = Some("south_lever".to_string());
        } else if object_id == 318 {
            lever_name = Some("north_leverB".to_string());
        }
        player.get_cache(cx)?.store(
            cx,
            lever_name.as_deref(),
            !player.get_cache(cx)?.get_boolean(cx, lever_name.as_deref())?,
        )?;
        player.message(
            cx,
            Some(&format!(
                "You pull the lever {}",
                (if player.get_cache(cx)?.get_boolean(cx, lever_name.as_deref())? {
                    "down".to_string()
                } else {
                    "up".to_string()
                })
            )),
        )?;
        player.message(cx, Some("you hear a clunk"))?;
        Ok(())
    }
    pub async fn defeat(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        rune_script::npcsay(
            cx,
            &[
                "Well you will need to be a good mage",
                "And I don't seem to be able to manage it",
                "He will need to be hit by the 4 elemental spells of death",
                "Before he can be defeated",
            ],
        )
        .await?;
        let menu: i32 = rune_script::multi(
            cx,
            &["Where can I find Chronozon?", "So how did you end up getting poisoned", "I will be on my way now"],
        )
        .await?;
        if menu == 0 {
            Box::pin(self.find(cx, player, n)).await?;
        } else if menu == 1 {
            Box::pin(self.poisoned(cx, player, n)).await?;
        }
        Ok(())
    }
    pub async fn poisoned(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        rune_script::npcsay(
            cx,
            &["There are spiders towards the entrance to Chronozon's cave", "I must have taken a nip from one of them"],
        )
        .await?;
        let menu2: i32 = rune_script::multi(
            cx,
            &["So is this Chronozon hard to defeat?", "Where can I find Chronozon?", "I will be on my way now"],
        )
        .await?;
        if menu2 == 0 {
            Box::pin(self.defeat(cx, player, n)).await?;
        } else if menu2 == 1 {
            Box::pin(self.find(cx, player, n)).await?;
        }
        Ok(())
    }
    pub async fn find(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        rune_script::npcsay(cx, &["He is in the wilderness, somewhere below the obelisk of air"]).await?;
        let menu: i32 = rune_script::multi(
            cx,
            &[
                "So is this Chronozon hard to defeat?",
                "So how did you end up getting poisoned",
                "I will be on my way now",
            ],
        )
        .await?;
        if menu == 0 {
            Box::pin(self.defeat(cx, player, n)).await?;
        } else if menu == 1 {
            Box::pin(self.poisoned(cx, player, n)).await?;
        }
        Ok(())
    }
}
impl QuestInterface for FamilyCrest {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::FAMILY_CREST);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Family crest (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.family_crest.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.family_crest.get().reward(cx)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            player.message(cx, Some("Well done you have completed the family crest quest"))?;
            Ok(())
        })
    }
}
impl KillNpcTrigger for FamilyCrest {
    fn block_kill_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::CHRONOZON.id());
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::CHRONOZON.id() {
                let elementals: Arr<String> =
                    arr!["wind".to_string(), "water".to_string(), "earth".to_string(), "fire".to_string(),];
                let mut regenerate: bool = false;
                for s in elementals.to_vec() {
                    if !nn(&player.get_attribute::<bool>(cx, &format!("chronoz_{}", s), Some(false))?)? {
                        regenerate = true;
                        break;
                    }
                }
                if regenerate {
                    npc.get_skills(cx)?.set_level(cx, skill::hits(cx)?.id(cx)?, nn(&npc.get_def(cx)?)?.hits(cx)?)?;
                    player.message(cx, Some("Chronozon regenerates"))?;
                    npc.set_killed(cx, false)?;
                } else {
                    player.get_world(cx)?.register_item(
                        cx,
                        GroundItem::new(
                            cx,
                            player.get_world(cx)?,
                            ItemId::ASHES.id(),
                            npc.get_x(cx)?,
                            npc.get_y(cx)?,
                            1,
                            Some(player),
                        )?,
                    )?;
                    if player.get_quest_stage_quest_interface(cx, self.rc())? == 8 {
                        player.get_world(cx)?.register_item(
                            cx,
                            GroundItem::new(
                                cx,
                                player.get_world(cx)?,
                                ItemId::CREST_FRAGMENT_THREE.id(),
                                npc.get_x(cx)?,
                                npc.get_y(cx)?,
                                1,
                                Some(player),
                            )?,
                        )?;
                    }
                    npc.remove(cx)?;
                }
            }
            Ok(())
        })
    }
}
impl OpBoundTrigger for FamilyCrest {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok((((((obj.get_id(cx)? == 88) && (obj.get_x(cx)? == 509)) && (obj.get_y(cx)? == 3441))
            || (((obj.get_id(cx)? == 90) && (obj.get_x(cx)? == 512)) && (obj.get_y(cx)? == 3441)))
            || (obj.get_id(cx)? == 91))
            || (obj.get_id(cx)? == 92));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match obj.get_id(cx)? {
                88 => {
                    if ((player.get_cache(cx)?.has_key(cx, Some("north_leverA"))?
                        && player.get_cache(cx)?.has_key(cx, Some("south_lever"))?)
                        && player.get_cache(cx)?.get_boolean(cx, Some("north_leverA"))?)
                        && player.get_cache(cx)?.get_boolean(cx, Some("south_lever"))?
                    {
                        player.message(cx, Some("The door swings open"))?;
                        player.message(cx, Some("You go through the door"))?;
                        do_door(cx, obj, player)?;
                    } else if ((((player.get_cache(cx)?.has_key(cx, Some("north_leverA"))?
                        && player.get_cache(cx)?.has_key(cx, Some("north_leverB"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("south_lever"))?)
                        && player.get_cache(cx)?.get_boolean(cx, Some("north_leverA"))?)
                        && player.get_cache(cx)?.get_boolean(cx, Some("north_leverB"))?)
                        && player.get_cache(cx)?.get_boolean(cx, Some("south_lever"))?
                    {
                        player.message(cx, Some("The door swings open"))?;
                        player.message(cx, Some("You go through the door"))?;
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("The door is locked"))?;
                    }
                }
                90 => {
                    if ((player.get_cache(cx)?.has_key(cx, Some("north_leverA"))?
                        && player.get_cache(cx)?.has_key(cx, Some("south_lever"))?)
                        && player.get_cache(cx)?.get_boolean(cx, Some("north_leverA"))?)
                        && (!player.get_cache(cx)?.get_boolean(cx, Some("south_lever"))?)
                    {
                        player.message(cx, Some("The door swings open"))?;
                        player.message(cx, Some("You go through the door"))?;
                        do_door(cx, obj, player)?;
                    } else if ((((player.get_cache(cx)?.has_key(cx, Some("north_leverA"))?
                        && player.get_cache(cx)?.has_key(cx, Some("north_leverB"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("south_lever"))?)
                        && player.get_cache(cx)?.get_boolean(cx, Some("north_leverA"))?)
                        && player.get_cache(cx)?.get_boolean(cx, Some("north_leverB"))?)
                        && (!player.get_cache(cx)?.get_boolean(cx, Some("south_lever"))?)
                    {
                        player.message(cx, Some("The door swings open"))?;
                        player.message(cx, Some("You go through the door"))?;
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("The door is locked"))?;
                    }
                }
                91 => {
                    if ((((player.get_cache(cx)?.has_key(cx, Some("north_leverA"))?
                        && player.get_cache(cx)?.has_key(cx, Some("north_leverB"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("south_lever"))?)
                        && player.get_cache(cx)?.get_boolean(cx, Some("north_leverA"))?)
                        && player.get_cache(cx)?.get_boolean(cx, Some("north_leverB"))?)
                        && (!player.get_cache(cx)?.get_boolean(cx, Some("south_lever"))?)
                    {
                        player.message(cx, Some("The door swings open"))?;
                        player.message(cx, Some("You go through the door"))?;
                        do_door(cx, obj, player)?;
                    } else if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                        // FREE ACCESS TO THE
                        // HELLHOUND ROOM AFTER
                        // COMPLETING QUEST
                        player.message(cx, Some("The door swings open"))?;
                        player.message(cx, Some("You go through the door"))?;
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("The door is locked"))?;
                    }
                }
                92 => {
                    if ((player.get_cache(cx)?.has_key(cx, Some("north_leverA"))?
                        && (player.get_cache(cx)?.has_key(cx, Some("north_leverB"))?
                            || player.get_cache(cx)?.has_key(cx, Some("south_lever"))?))
                        && (!player.get_cache(cx)?.get_boolean(cx, Some("north_leverA"))?))
                        && (player.get_cache(cx)?.get_boolean(cx, Some("south_lever"))?
                            || player.get_cache(cx)?.get_boolean(cx, Some("north_leverB"))?)
                    {
                        player.message(cx, Some("The door swings open"))?;
                        player.message(cx, Some("You go through the door"))?;
                        do_door(cx, obj, player)?;
                    } else {
                        player.message(cx, Some("The door is locked"))?;
                    }
                }
                _ => {}
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for FamilyCrest {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == 316) || (obj.get_id(cx)? == 317)) || (obj.get_id(cx)? == 318));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if fastrsc_java::string::equals_ignore_case(&command, "pull")
                && (((obj.get_id(cx)? == 316) || (obj.get_id(cx)? == 317)) || (obj.get_id(cx)? == 318))
            {
                self.do_lever(cx, player, obj.get_id(cx)?)?;
            } else if fastrsc_java::string::equals_ignore_case(&command, "inspect")
                && (((obj.get_id(cx)? == 316) || (obj.get_id(cx)? == 317)) || (obj.get_id(cx)? == 318))
            {
                self.inspect_lever(cx, player, obj.get_id(cx)?)?;
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for FamilyCrest {
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(((npc.get_id(cx)? == NpcId::DIMINTHEIS.id()) || (npc.get_id(cx)? == NpcId::AVAN.id()))
            || (npc.get_id(cx)? == NpcId::JOHNATHON.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if !player.get_world(cx)?.get_server(cx)?.get_config(cx)?.member_world(cx)? {
                self.free_player_dialogue(cx, player, npc).await?;
                return Ok(());
            }
            if npc.get_id(cx)? == NpcId::DIMINTHEIS.id() {
                FamilyCrest::dimintheis_dialogue(cx, player, npc, -1).await?;
            } else if npc.get_id(cx)? == NpcId::AVAN.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    -1 => {
                        rune_script::npcsay(
                            cx,
                            &["I have heard word from my father", "Thankyou for helping to restore our family honour"],
                        )
                        .await?;
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::STEEL_GAUNTLETS.id(),
                            Some(false),
                        )? && (FamilyCrest::get_gauntlet_enchantment(cx, player)? == Gauntlets::STEEL.id())
                        {
                            rune_script::say(
                                cx,
                                &["Your father said that you could improve these Gauntlets in some way for me"],
                            )
                            .await?;
                            rune_script::npcsay(
                                cx,
                                &[
                                    "Indeed I can",
                                    "In my quest to find the perfect gold I learned a lot",
                                    "I can make it so when you're wearing these",
                                ],
                            )
                            .await?;
                            rune_script::npcsay(cx, &["You gain more experience when smithing gold"]).await?;
                            let menu: i32 = rune_script::multi_bool_strs(
                                cx,
                                false,
                                &[
                                    "That sounds good, improve them for me",
                                    "I think I'll check my other options with your brothers",
                                ],
                            )
                            .await?;
                            //do not send over
                            if menu == 0 {
                                rune_script::say(cx, &["That sounds good, enchant them for me"]).await?;
                                rune_script::mes(cx, &["Avan takes out a little hammer"])?;
                                rune_script::delay(cx, 3).await?;
                                rune_script::mes(cx, &["He starts pounding on the gauntlets"])?;
                                rune_script::delay(cx, 3).await?;
                                rune_script::mes(cx, &["Avan hands the gauntlets to you"])?;
                                rune_script::delay(cx, 3).await?;
                                let mut item_to_remove: Option<Item> =
                                    player.get_carried_items(cx)?.get_equipment(cx)?.get(
                                        cx,
                                        player
                                            .get_carried_items(cx)?
                                            .get_equipment(cx)?
                                            .search_equipment_for_item(cx, ItemId::STEEL_GAUNTLETS.id())?,
                                    )?;
                                if item_to_remove.is_none() {
                                    item_to_remove = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                                        cx,
                                        player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                                            cx,
                                            ItemId::STEEL_GAUNTLETS.id(),
                                            Some(false),
                                        )?,
                                    )?;
                                }
                                if item_to_remove.is_none() {
                                    return Ok(());
                                }
                                let _ = player.get_carried_items(cx)?.remove(cx, item_to_remove)?;
                                let _ = player
                                    .get_carried_items(cx)?
                                    .get_inventory(cx)?
                                    .add(cx, Some(Item::new(cx, ItemId::GAUNTLETS_OF_GOLDSMITHING.id())?))?;
                                player.get_cache(cx)?.set(cx, "famcrest_gauntlets", Gauntlets::GOLDSMITHING.id())?;
                            } else if menu == 1 {
                                rune_script::say(cx, &["I think I'll check my other options with your brothers"])
                                    .await?;
                                rune_script::npcsay(cx, &["Ok if you insist on getting help from the likes of them"])
                                    .await?;
                            }
                        }
                    }
                    0 | 1 | 2 | 3 => {
                        rune_script::npcsay(cx, &["Can't you see I'm busy?"]).await?;
                    }
                    4 => {
                        let menu: i32 = rune_script::multi_bool_strs(
                            cx,
                            false,
                            &["Why are you hanging around in a scorpion pit?", "I'm looking for a man named Avan"],
                        )
                        .await?;
                        //do not send over
                        if menu == 0 {
                            rune_script::say(cx, &["Why are you hanging about in a scorpion pit?"]).await?;
                            rune_script::npcsay(cx, &["It's a good place to find gold"]).await?;
                        } else if menu == 1 {
                            rune_script::say(cx, &["I'm looking for a man named Avan"]).await?;
                            rune_script::npcsay(cx, &["I'm called Avan yes"]).await?;
                            rune_script::say(cx, &["You have part of a crest", "I have been sent to fetch it"]).await?;
                            rune_script::npcsay(cx, &["Is one of my good for nothing brothers after it again?"])
                                .await?;
                            rune_script::say(cx, &["no your father would like it back"]).await?;
                            rune_script::npcsay(
                                cx,
                                &[
                                    "Oh Dad wants it this time",
                                    "Well I'll tell you what I'll do",
                                    "I'm trying to obtain the perfect jewellry",
                                    "There is a lady I am trying to impress",
                                    "What I want is a gold ring with a red stone in",
                                    "And a necklace to match",
                                    "Not just any gold mind you",
                                    "The gold in these rocks doesn't seem to be of the best quality",
                                    "I want as good a quality as you can get",
                                ],
                            )
                            .await?;
                            rune_script::say(cx, &["Any ideas where I can find that?"]).await?;
                            rune_script::npcsay(
                                cx,
                                &[
                                    "Well I have been looking for such gold for a while",
                                    "My latest lead was a dwarf named Boot",
                                    "Though he has gone back to his home in the mountain now",
                                ],
                            )
                            .await?;
                            rune_script::say(cx, &["Ok I will try to get what you are after"]).await?;
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 5)?;
                        }
                    }
                    5 => {
                        rune_script::npcsay(cx, &["So how are you doing getting the jewellry?"]).await?;
                        rune_script::say(cx, &["I'm still after that perfect gold"]).await?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "Well I have been looking for such gold for a while",
                                "My latest lead was a dwarf named Boot",
                                "Though he has gone back to his home in the mountain now",
                            ],
                        )
                        .await?;
                    }
                    6 => {
                        rune_script::npcsay(cx, &["So how are you doing getting the jewellry?"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::RUBY_RING_FAMILYCREST.id(),
                            Some(false),
                        )? && player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::RUBY_NECKLACE_FAMILYCREST.id(),
                            Some(false),
                        )? {
                            rune_script::say(cx, &["I have it"]).await?;
                            rune_script::npcsay(cx, &["These are brilliant"]).await?;
                            player.message(cx, Some("You exchange the jewellry for a piece of crest"))?;
                            // The jewellery may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                            if (!ifheld(cx, player, ItemId::RUBY_RING_FAMILYCREST.id(), 1)?)
                                || (!ifheld(cx, player, ItemId::RUBY_NECKLACE_FAMILYCREST.id(), 1)?)
                            {
                                return Ok(());
                            }
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::RUBY_RING_FAMILYCREST.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::RUBY_NECKLACE_FAMILYCREST.id())?))?;
                            rune_script::give(cx, ItemId::CREST_FRAGMENT_TWO.id(), 1)?;
                            rune_script::npcsay(
                                cx,
                                &[
                                    "These are a fine piece of work",
                                    "Such marvelous gold to",
                                    "I suppose you will be after the last piece of crest now",
                                    "I heard my brother Johnathon is now a young mage",
                                    "He is hunting some demon in the wilderness",
                                    "But he's not doing a very good job of it",
                                    "He spends most his time recovering in an inn",
                                    "on the edge of the wilderness",
                                ],
                            )
                            .await?;
                            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 7)?;
                        } else {
                            rune_script::say(
                                cx,
                                &[
                                    "I have spoken to boot about the perfect gold",
                                    "I haven't bought you your jewellry yet though",
                                ],
                            )
                            .await?;
                            rune_script::npcsay(
                                cx,
                                &["Remember I want a gold ring with a red stone in", "And a necklace to match"],
                            )
                            .await?;
                        }
                    }
                    7 => {
                        rune_script::say(cx, &["Where did you say I could find Johnathon again?"]).await?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "I heard my brother Johnathon is now a young mage",
                                "He is hunting some demon in the wilderness",
                                "But he's not doing a very good job of it",
                                "He spends most his time recovering in an inn",
                                "on the edge of the wilderness",
                            ],
                        )
                        .await?;
                    }
                    8 => {
                        rune_script::npcsay(cx, &["How are you doing getting the rest of the crest?"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::FAMILY_CREST.id(), Some(false))? {
                            rune_script::say(cx, &["I have found it"]).await?;
                            rune_script::npcsay(cx, &["Well done, take it to my father"]).await?;
                        } else if !player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::CREST_FRAGMENT_TWO.id(),
                            Some(false),
                        )? {
                            let menu2: i32 = rune_script::multi(
                                cx,
                                &["I am still working on it", "I have lost the piece you gave me"],
                            )
                            .await?;
                            if menu2 == 0 {
                                rune_script::npcsay(cx, &["Well good luck in your quest"]).await?;
                            } else if menu2 == 1 {
                                rune_script::npcsay(cx, &["Ah well here is another one"]).await?;
                                rune_script::give(cx, ItemId::CREST_FRAGMENT_TWO.id(), 1)?;
                            }
                        } else {
                            rune_script::say(cx, &["I am still working on it"]).await?;
                            rune_script::npcsay(cx, &["Well good luck in your quest"]).await?;
                        }
                    }
                    _ => {}
                }
            } else if npc.get_id(cx)? == NpcId::JOHNATHON.id() {
                if (player.get_quest_stage_quest_interface(cx, self.rc())? >= 0)
                    && (player.get_quest_stage_quest_interface(cx, self.rc())? < 7)
                {
                    rune_script::npcsay(cx, &["I am so very tired, leave me to rest"]).await?;
                } else if player.get_quest_stage_quest_interface(cx, self.rc())? == 7 {
                    if player.get_cache(cx)?.has_key(cx, Some("johnathon_ill"))? {
                        rune_script::npcsay(
                            cx,
                            &["Arrgh what has that spider done to me", "I feel so ill, I can hardly think"],
                        )
                        .await?;
                        return Ok(());
                    }
                    rune_script::say(cx, &["Greetings, are you Johnathon Fitzharmon?"]).await?;
                    rune_script::npcsay(cx, &["That is I"]).await?;
                    rune_script::say(cx, &["I seek your fragment of the Fitzharmon family quest"]).await?;
                    rune_script::npcsay(cx, &["The poison it is too much", "arrgh my head is all of a spin"]).await?;
                    player.message(cx, Some("Sweat is pouring down Johnathon's face"))?;
                    player.get_cache(cx)?.store(cx, Some("johnathon_ill"), true)?;
                } else if player.get_quest_stage_quest_interface(cx, self.rc())? == 8 {
                    if player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::CREST_FRAGMENT_THREE.id(),
                        Some(false),
                    )? {
                        rune_script::say(cx, &["I have your part of the crest now"]).await?;
                        rune_script::npcsay(cx, &["Well done take it to my father"]).await?;
                        return Ok(());
                    }
                    rune_script::npcsay(cx, &["I'm trying to kill the demon chronozon  that you mentioned"]).await?;
                    let menu: i32 = rune_script::multi(
                        cx,
                        &["So is this Chronozon hard to defeat?", "Where can I find Chronozon?", "Wish me luck"],
                    )
                    .await?;
                    if menu == 0 {
                        self.defeat(cx, player, npc).await?;
                    } else if menu == 1 {
                        self.find(cx, player, npc).await?;
                    } else if menu == 2 {
                        rune_script::npcsay(cx, &["Good luck"]).await?;
                    }
                } else if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                    rune_script::npcsay(cx, &["Hello again"]).await?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::STEEL_GAUNTLETS.id(), Some(false))?
                        && (FamilyCrest::get_gauntlet_enchantment(cx, player)? == Gauntlets::STEEL.id())
                    {
                        rune_script::say(cx, &["Your father tells me, you can improve these gauntlets a bit"]).await?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "He would be right",
                                "Though I didn't get good enough at the death spells to defeat chronozon",
                                "I am pretty good at the chaos spells",
                                "I can enchant your gauntlets so that your bolt spells are more effective",
                            ],
                        )
                        .await?;
                        let menu: i32 = rune_script::multi(
                            cx,
                            &["That sounds good to me", "I shall see what options your brothers can offer me first"],
                        )
                        .await?;
                        if menu == 0 {
                            rune_script::mes(cx, &["Johnathon waves his staff"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::mes(cx, &["The gauntlets sparkle and shimmer"])?;
                            rune_script::delay(cx, 3).await?;
                            let mut item_to_remove: Option<Item> =
                                player.get_carried_items(cx)?.get_equipment(cx)?.get(
                                    cx,
                                    player
                                        .get_carried_items(cx)?
                                        .get_equipment(cx)?
                                        .search_equipment_for_item(cx, ItemId::STEEL_GAUNTLETS.id())?,
                                )?;
                            if item_to_remove.is_none() {
                                item_to_remove = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                                    cx,
                                    player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                                        cx,
                                        ItemId::STEEL_GAUNTLETS.id(),
                                        Some(false),
                                    )?,
                                )?;
                            }
                            if item_to_remove.is_none() {
                                return Ok(());
                            }
                            let _ = player.get_carried_items(cx)?.remove(cx, item_to_remove)?;
                            let _ = player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .add(cx, Some(Item::new(cx, ItemId::GAUNTLETS_OF_CHAOS.id())?))?;
                            player.get_cache(cx)?.set(cx, "famcrest_gauntlets", Gauntlets::CHAOS.id())?;
                        } else if menu == 0 {
                            rune_script::npcsay(cx, &["Boring crafting and cooking enhacements knowing them"]).await?;
                        }
                    } else {
                        rune_script::npcsay(cx, &["My family now considers you a hero"]).await?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for FamilyCrest {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok(((npc.get_id(cx)? == NpcId::JOHNATHON.id()) && (!item.get_noted(cx)?))
            && data_conversions::in_array(
                cx,
                Some(arr![
                    ItemId::FULL_CURE_POISON_POTION.id(),
                    ItemId::TWO_CURE_POISON_POTION.id(),
                    ItemId::ONE_CURE_POISON_POTION.id(),
                ]),
                item.get_catalog_id(cx)?,
            )?);
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((npc.get_id(cx)? == NpcId::JOHNATHON.id()) && (!item.get_noted(cx)?))
                && data_conversions::in_array(
                    cx,
                    Some(arr![
                        ItemId::FULL_CURE_POISON_POTION.id(),
                        ItemId::TWO_CURE_POISON_POTION.id(),
                        ItemId::ONE_CURE_POISON_POTION.id(),
                    ]),
                    item.get_catalog_id(cx)?,
                )?
            {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 7 {
                    rune_script::mes(cx, &["You feed your potion to Johnathon"])?;
                    rune_script::delay(cx, 3).await?;
                    // The potion may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 8)?;
                    if player.get_cache(cx)?.has_key(cx, Some("johnathon_ill"))? {
                        player.get_cache(cx)?.remove(cx, Some("johnathon_ill"))?;
                    }
                    rune_script::npcsay(cx, &["Wow I'm feeling a lot better now", "Thankyou, what can I do for you?"])
                        .await?;
                    rune_script::say(cx, &["I'm after your part of the fitzharmon family crest"]).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "Ooh I don't think I have that anymore",
                            "I have been trying to slay chronozon the blood demon",
                            "and I think I dropped a lot of my things near him when he drove me away",
                            "He will have it now",
                        ],
                    )
                    .await?;
                    let menu: i32 = rune_script::multi(
                        cx,
                        &[
                            "So is this Chronozon hard to defeat?",
                            "Where can I find Chronozon?",
                            "So how did you end up getting poisoned",
                        ],
                    )
                    .await?;
                    if menu == 0 {
                        self.defeat(cx, player, npc).await?;
                    } else if menu == 1 {
                        self.find(cx, player, npc).await?;
                    } else if menu == 2 {
                        self.poisoned(cx, player, npc).await?;
                    }
                } else {
                    player.message(cx, Some("nothing interesting happens"))?;
                }
            }
            Ok(())
        })
    }
}
/*
 * DOORS: #91 - front door #88 - south left door #90 - south right door #92
 * - north door
 * <p>
 * p.message("The door is locked"); p.message("The door swings open");
 * p.message("You go through the door");
 **/
/*
 * LEVERS: #316 - north lever infront of door #318 - north lever inside door
 * #317 - south lever inside door
 * <p>
 * p.message("You pull the lever down"); p.message("you hear a clunk");
 **/
/*
 * LAST FIGHT MESSAGES p.message("chronozon weakens");
 * p.message("Chronozon regenerates"); FINALLY IF ALL SPELLS CASTED HE DIES
 * AND DROP LAST CREST PIECE: ID: 697 (ONLY DROPPING IF QUEST STAGE 8)
 */
pub struct Dimintheis {
    me: Weak<Dimintheis>,
}
impl Dimintheis {
    pub const THREE_SONS: i32 = 0;
    pub const TRADITION: i32 = 1;
    pub fn new(cx: &Cx) -> Result<Rc<Dimintheis>> {
        Ok(Rc::new_cyclic(|me| Dimintheis { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Dimintheis> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
