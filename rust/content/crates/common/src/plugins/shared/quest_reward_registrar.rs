// Translated from fastrsc/content/plugins/shared/QuestRewardRegistrar.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::shared::constants::quest::Quest;
use crate::plugins::shared::constants::quests::Quests;
use crate::plugins::shared::model::quest_reward::QuestReward;
use crate::plugins::shared::model::xp_reward::XPReward;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::plugins::abstract_registrar::AbstractRegistrar;
use fastrsc_content_api::api::server::Server;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/*
 * Registrar of Quest Rewards based on Server's config
 */
pub struct QuestRewardRegistrar {
    me: Weak<QuestRewardRegistrar>,
    pub map_quests: Field<Map<String, (i32, Rc<QuestReward>)>>,
}
impl QuestRewardRegistrar {
    pub fn new(cx: &Cx) -> Result<Rc<QuestRewardRegistrar>> {
        #[allow(unused_mut)]
        let mut this_map_quests: Map<String, (i32, Rc<QuestReward>)> = Map::hash();
        Ok(Rc::new_cyclic(|me| QuestRewardRegistrar { me: me.clone(), map_quests: Field::new(this_map_quests) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<QuestRewardRegistrar> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn clone_qp(&self, cx: &Cx, target_map: Map<i32, i32>) -> Result<()> {
        for entry in self.map_quests.get().entries() {
            let entry_reward: (i32, Rc<QuestReward>) = entry.1.clone();
            target_map.put(entry_reward.0.clone(), entry_reward.1.clone().get_quest_points(cx)?);
        }
        Ok(())
    }
}
impl AbstractRegistrar for QuestRewardRegistrar {
    fn init(&self, cx: &Cx, server: Server) -> Result<()> {
        let divided_good_evil: bool = server.get_config(cx)?.divided_good_evil(cx)?;
        let award_influence: bool = server.get_config(cx)?.influence_instead_qp(cx)?;
        let mut rewards_list: List<Rc<XPReward>>;
        let mut skill_rewards_add: Arr<Option<Rc<XPReward>>>;
        let mut quest_num: i32 = -1;
        // 0 - BLACK_KNIGHTS_FORTRESS
        rewards_list = List::new();
        if award_influence {
            rewards_list.add(XPReward::new(cx, skill::thieving(cx)?, 400, 300)?);
            rewards_list.add(XPReward::new(cx, skill::influence(cx)?, 300, 200)?);
        }
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::BLACK_KNIGHTS_FORTRESS.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 3, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 1 - COOKS_ASSISTANT
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::cooking(cx)?, 1000, 200)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::COOKS_ASSISTANT.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 2 - DEMON_SLAYER
        rewards_list = List::new();
        if award_influence {
            rewards_list.add(XPReward::new(cx, skill::influence(cx)?, 400, 300)?);
        }
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::DEMON_SLAYER.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 3, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 3 - DORICS_QUEST
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::mining(cx)?, 700, 300)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::DORICS_QUEST.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 4 - THE_RESTLESS_GHOST
        rewards_list = List::new();
        rewards_list.add(XPReward::new(
            cx,
            if divided_good_evil { skill::praygood(cx)? } else { skill::prayer(cx)? },
            2000,
            250,
        )?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::THE_RESTLESS_GHOST.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 5 - GOBLIN_DIPLOMACY
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::crafting(cx)?, 500, 60)?);
        if award_influence {
            rewards_list.add(XPReward::new(cx, skill::influence(cx)?, 200, 300)?);
        }
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::GOBLIN_DIPLOMACY.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 5, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 6 - ERNEST_THE_CHICKEN
        rewards_list = List::new();
        if award_influence {
            rewards_list.add(XPReward::new(cx, skill::influence(cx)?, 900, 300)?);
        }
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::ERNEST_THE_CHICKEN.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 4, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 7 - IMP_CATCHER
        rewards_list = List::new();
        rewards_list.add(XPReward::new(
            cx,
            if divided_good_evil { skill::goodmagic(cx)? } else { skill::magic(cx)? },
            1500,
            400,
        )?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::IMP_CATCHER.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 8 - PIRATES_TREASURE
        rewards_list = List::new();
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::PIRATES_TREASURE.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 2, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 9 - PRINCE_ALI_RESCUE
        rewards_list = List::new();
        if award_influence {
            rewards_list.add(XPReward::new(cx, skill::influence(cx)?, 200, 200)?);
        }
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::PRINCE_ALI_RESCUE.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 3, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 10 - ROMEO_N_JULIET
        rewards_list = List::new();
        if award_influence {
            rewards_list.add(XPReward::new(cx, skill::influence(cx)?, 1200, 400)?);
        }
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::ROMEO_N_JULIET.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 5, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 11 - SHEEP_SHEARER
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::crafting(cx)?, 500, 100)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::SHEEP_SHEARER.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 12 - SHIELD_OF_ARRAV
        rewards_list = List::new();
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::SHIELD_OF_ARRAV.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 13 - THE_KNIGHTS_SWORD
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::smithing(cx)?, 1400, 1500)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::THE_KNIGHTS_SWORD.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 14 - VAMPIRE_SLAYER
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::attack(cx)?, 1300, 600)?);
        if award_influence {
            rewards_list.add(XPReward::new(cx, skill::influence(cx)?, 400, 300)?);
        }
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::VAMPIRE_SLAYER.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 3, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 15 - WITCHS_POTION
        rewards_list = List::new();
        rewards_list.add(XPReward::new(
            cx,
            if divided_good_evil { skill::evilmagic(cx)? } else { skill::magic(cx)? },
            900,
            200,
        )?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::WITCHS_POTION.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 16 - DRAGON_SLAYER
        rewards_list = List::new();
        rewards_list.add_each(&[
            XPReward::new(cx, skill::strength(cx)?, 2600, 1200)?,
            XPReward::new(cx, skill::defense(cx)?, 2600, 1200)?,
        ]);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::DRAGON_SLAYER.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 2, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 17 - WITCHS_HOUSE
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::hits(cx)?, 1300, 600)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::WITCHS_HOUSE.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 4, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 18 - LOST_CITY
        rewards_list = List::new();
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::LOST_CITY.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 3, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 19 - HEROS_QUEST
        rewards_list = List::new();
        rewards_list.add_each(&[
            XPReward::new(cx, skill::strength(cx)?, 300, 200)?,
            XPReward::new(cx, skill::defense(cx)?, 300, 200)?,
            XPReward::new(cx, skill::hits(cx)?, 300, 200)?,
            XPReward::new(cx, skill::attack(cx)?, 300, 200)?,
            XPReward::new(cx, skill::ranged(cx)?, 300, 200)?,
            XPReward::new(cx, skill::herblaw(cx)?, 300, 200)?,
            XPReward::new(cx, skill::fishing(cx)?, 300, 200)?,
            XPReward::new(cx, skill::cooking(cx)?, 300, 200)?,
            XPReward::new(cx, skill::firemaking(cx)?, 300, 200)?,
            XPReward::new(cx, skill::woodcutting(cx)?, 300, 200)?,
            XPReward::new(cx, skill::mining(cx)?, 300, 200)?,
            XPReward::new(cx, skill::smithing(cx)?, 300, 200)?,
        ]);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::HEROS_QUEST.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 20 - DRUIDIC_RITUAL
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::herblaw(cx)?, 1000, 0)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::DRUIDIC_RITUAL.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 4, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 21 - MERLINS_CRYSTAL
        rewards_list = List::new();
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::MERLINS_CRYSTAL.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 6, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 22 - SCORPION_CATCHER
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::strength(cx)?, 1500, 500)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::SCORPION_CATCHER.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 23 - FAMILY_CREST
        rewards_list = List::new();
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::FAMILY_CREST.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 24 - TRIBAL_TOTEM
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::thieving(cx)?, 800, 300)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::TRIBAL_TOTEM.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 25 - FISHING_CONTEST
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::fishing(cx)?, 900, 300)?); // baseXP + 800 if level >= 24
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::FISHING_CONTEST.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 26 - MONKS_FRIEND
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::woodcutting(cx)?, 500, 500)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::MONKS_FRIEND.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 27 - TEMPLE_OF_IKOV
        rewards_list = List::new();
        rewards_list.add_each(&[
            XPReward::new(cx, skill::ranged(cx)?, 2000, 1000)?,
            XPReward::new(cx, skill::fletching(cx)?, 2000, 1000)?,
        ]);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::TEMPLE_OF_IKOV.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 28 - CLOCK_TOWER
        rewards_list = List::new();
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::CLOCK_TOWER.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 29 - THE_HOLY_GRAIL
        rewards_list = List::new();
        rewards_list.add_each(&[
            XPReward::new(cx, if divided_good_evil { skill::prayevil(cx)? } else { skill::prayer(cx)? }, 1000, 1000)?,
            XPReward::new(cx, skill::defense(cx)?, 1200, 1200)?,
        ]);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::THE_HOLY_GRAIL.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 2, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 30 - FIGHT_ARENA
        rewards_list = List::new();
        rewards_list.add_each(&[
            XPReward::new(cx, skill::attack(cx)?, 700, 800)?,
            XPReward::new(cx, skill::thieving(cx)?, 700, 800)?,
        ]);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::FIGHT_ARENA.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 2, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 31 - TREE_GNOME_VILLAGE
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::attack(cx)?, 800, 900)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::TREE_GNOME_VILLAGE.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 2, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 32 - THE_HAZEEL_CULT
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::thieving(cx)?, 2000, 200)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::THE_HAZEEL_CULT.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 33 - SHEEP_HERDER
        rewards_list = List::new();
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::SHEEP_HERDER.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 4, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 34 - PLAGUE_CITY
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::mining(cx)?, 700, 300)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::PLAGUE_CITY.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 35 - SEA_SLUG
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::fishing(cx)?, 700, 800)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::SEA_SLUG.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 36 - WATERFALL_QUEST
        rewards_list = List::new();
        rewards_list.add_each(&[
            XPReward::new(cx, skill::strength(cx)?, 1000, 900)?,
            XPReward::new(cx, skill::attack(cx)?, 1000, 900)?,
        ]);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::WATERFALL_QUEST.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 37 - BIOHAZARD
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::thieving(cx)?, 2000, 200)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::BIOHAZARD.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 3, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 38 - JUNGLE_POTION
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::herblaw(cx)?, 1600, 500)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::JUNGLE_POTION.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 39 - GRAND_TREE
        rewards_list = List::new();
        rewards_list.add_each(&[
            XPReward::new(cx, skill::agility(cx)?, 1600, 1200)?,
            XPReward::new(cx, skill::attack(cx)?, 1600, 1200)?,
            XPReward::new(cx, if divided_good_evil { skill::goodmagic(cx)? } else { skill::magic(cx)? }, 600, 200)?,
        ]);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::GRAND_TREE.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 5, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 40 - SHILO_VILLAGE
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::crafting(cx)?, 500, 500)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::SHILO_VILLAGE.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 2, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 41 - UNDERGROUND_PASS
        rewards_list = List::new();
        rewards_list.add_each(&[
            XPReward::new(cx, skill::agility(cx)?, 2000, 200)?,
            XPReward::new(cx, skill::attack(cx)?, 2000, 200)?,
        ]);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::UNDERGROUND_PASS.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 5, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 42 - OBSERVATORY_QUEST
        rewards_list = List::new();
        rewards_list.add_each(&[
            XPReward::new(cx, skill::none(cx)?, 500, 100)?,
            XPReward::new(cx, skill::crafting(cx)?, 1000, 400)?,
        ]); // Optional
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::OBSERVATORY_QUEST.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 2, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 43 - TOURIST_TRAP
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::none(cx)?, 600, 600)?); // Menu choice
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::TOURIST_TRAP.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 2, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 44 - WATCHTOWER
        rewards_list = List::new();
        rewards_list.add(XPReward::new(
            cx,
            if divided_good_evil { skill::evilmagic(cx)? } else { skill::magic(cx)? },
            1000,
            1000,
        )?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::WATCHTOWER.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 4, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 45 - DWARF_CANNON
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::crafting(cx)?, 1000, 200)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::DWARF_CANNON.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 46 - MURDER_MYSTERY
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::crafting(cx)?, 750, 150)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::MURDER_MYSTERY.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 3, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 47 - DIGSITE
        rewards_list = List::new();
        rewards_list.add_each(&[
            XPReward::new(cx, skill::mining(cx)?, 1200, 1200)?,
            XPReward::new(cx, skill::herblaw(cx)?, 500, 500)?,
        ]);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::DIGSITE.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 2, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 48 - GERTRUDES_CAT
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::cooking(cx)?, 700, 180)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::GERTRUDES_CAT.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 49 - LEGENDS_QUEST
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::none(cx)?, 600, 600)?); // Menu choice
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::LEGENDS_QUEST.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 4, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 50 - RUNE_MYSTERIES
        rewards_list = List::new();
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::RUNE_MYSTERIES.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 1, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // 51 - PEELING_THE_ONION
        rewards_list = List::new();
        rewards_list.add(XPReward::new(cx, skill::cooking(cx)?, 200, 100)?);
        rewards_list.add(XPReward::new(cx, skill::crafting(cx)?, 200, 75)?);
        skill_rewards_add = Arr::filled(rewards_list.size(), None)?;
        self.map_quests.get().put(
            Quests::PEELING_THE_ONION.to_string(),
            (
                {
                    quest_num += 1;
                    quest_num
                },
                QuestReward::new(cx, 2, rewards_list.to_array_into(&skill_rewards_add).some())?,
            ),
        );
        // /////////////////////////////////////
        // Call to initialize into Enum-like //
        // /////////////////////////////////////
        Quest::init(cx, self.map_quests.get())?;
        Ok(())
    }
}
