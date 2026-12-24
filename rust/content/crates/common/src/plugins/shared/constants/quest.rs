// Translated from fastrsc/content/plugins/shared/constants/Quest.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::shared::constants::quests::Quests;
use crate::plugins::shared::model::quest_reward::QuestReward;
use crate::plugins::shared::model::quest_reward::QuestRewardStatics;
use fastrsc_content_api::ext::java::util::collections;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `Quest` that are no constants, one set per world.
pub struct QuestStatics {
    pub logger: Field<Logger>,
    /// Quest name -> Quest, replaced whole by {@link #init}: plugin classes are shared by every server
    /// in a JVM (embedded test servers), which init concurrently while others read.
    pub name_map: Field<Map<String, Rc<Quest>>>,
    pub none: Field<Rc<Quest>>,
    pub black_knights_fortress: Field<Rc<Quest>>,
    pub cooks_assistant: Field<Rc<Quest>>,
    pub demon_slayer: Field<Rc<Quest>>,
    pub dorics_quest: Field<Rc<Quest>>,
    pub the_restless_ghost: Field<Rc<Quest>>,
    pub goblin_diplomacy: Field<Rc<Quest>>,
    pub ernest_the_chicken: Field<Rc<Quest>>,
    pub imp_catcher: Field<Rc<Quest>>,
    pub pirates_treasure: Field<Rc<Quest>>,
    pub prince_ali_rescue: Field<Rc<Quest>>,
    pub romeo_n_juliet: Field<Rc<Quest>>,
    pub sheep_shearer: Field<Rc<Quest>>,
    pub shield_of_arrav: Field<Rc<Quest>>,
    pub the_knights_sword: Field<Rc<Quest>>,
    pub vampire_slayer: Field<Rc<Quest>>,
    pub witchs_potion: Field<Rc<Quest>>,
    pub dragon_slayer: Field<Rc<Quest>>,
    pub witchs_house: Field<Rc<Quest>>,
    pub lost_city: Field<Rc<Quest>>,
    pub heros_quest: Field<Rc<Quest>>,
    pub druidic_ritual: Field<Rc<Quest>>,
    pub merlins_crystal: Field<Rc<Quest>>,
    pub scorpion_catcher: Field<Rc<Quest>>,
    pub family_crest: Field<Rc<Quest>>,
    pub tribal_totem: Field<Rc<Quest>>,
    pub fishing_contest: Field<Rc<Quest>>,
    pub monks_friend: Field<Rc<Quest>>,
    pub temple_of_ikov: Field<Rc<Quest>>,
    pub clock_tower: Field<Rc<Quest>>,
    pub the_holy_grail: Field<Rc<Quest>>,
    pub fight_arena: Field<Rc<Quest>>,
    pub tree_gnome_village: Field<Rc<Quest>>,
    pub the_hazeel_cult: Field<Rc<Quest>>,
    pub sheep_herder: Field<Rc<Quest>>,
    pub plague_city: Field<Rc<Quest>>,
    pub sea_slug: Field<Rc<Quest>>,
    pub waterfall_quest: Field<Rc<Quest>>,
    pub biohazard: Field<Rc<Quest>>,
    pub jungle_potion: Field<Rc<Quest>>,
    pub grand_tree: Field<Rc<Quest>>,
    pub shilo_village: Field<Rc<Quest>>,
    pub underground_pass: Field<Rc<Quest>>,
    pub observatory_quest: Field<Rc<Quest>>,
    pub tourist_trap: Field<Rc<Quest>>,
    pub watchtower: Field<Rc<Quest>>,
    pub dwarf_cannon: Field<Rc<Quest>>,
    pub murder_mystery: Field<Rc<Quest>>,
    pub digsite: Field<Rc<Quest>>,
    pub gertrudes_cat: Field<Rc<Quest>>,
    pub legends_quest: Field<Rc<Quest>>,
    pub rune_mysteries: Field<Rc<Quest>>,
    pub peeling_the_onion: Field<Rc<Quest>>,
}
impl Statics for QuestStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger_none(cx)?;
        #[allow(unused_mut)]
        let mut st_name_map: Map<String, Rc<Quest>> = collections::singleton_map(
            cx,
            Quests::NONE.to_string(),
            Quest::new_str_i32_quest_reward(
                cx,
                Quests::NONE.to_string(),
                -1,
                cx.statics::<QuestRewardStatics>()?.none.get(),
            )?,
        )?;
        #[allow(unused_mut)]
        let mut st_none: Rc<Quest> = Quest::new(cx, Quests::NONE.to_string())?;
        #[allow(unused_mut)]
        let mut st_black_knights_fortress: Rc<Quest> = Quest::new(cx, Quests::BLACK_KNIGHTS_FORTRESS.to_string())?;
        #[allow(unused_mut)]
        let mut st_cooks_assistant: Rc<Quest> = Quest::new(cx, Quests::COOKS_ASSISTANT.to_string())?;
        #[allow(unused_mut)]
        let mut st_demon_slayer: Rc<Quest> = Quest::new(cx, Quests::DEMON_SLAYER.to_string())?;
        #[allow(unused_mut)]
        let mut st_dorics_quest: Rc<Quest> = Quest::new(cx, Quests::DORICS_QUEST.to_string())?;
        #[allow(unused_mut)]
        let mut st_the_restless_ghost: Rc<Quest> = Quest::new(cx, Quests::THE_RESTLESS_GHOST.to_string())?;
        #[allow(unused_mut)]
        let mut st_goblin_diplomacy: Rc<Quest> = Quest::new(cx, Quests::GOBLIN_DIPLOMACY.to_string())?;
        #[allow(unused_mut)]
        let mut st_ernest_the_chicken: Rc<Quest> = Quest::new(cx, Quests::ERNEST_THE_CHICKEN.to_string())?;
        #[allow(unused_mut)]
        let mut st_imp_catcher: Rc<Quest> = Quest::new(cx, Quests::IMP_CATCHER.to_string())?;
        #[allow(unused_mut)]
        let mut st_pirates_treasure: Rc<Quest> = Quest::new(cx, Quests::PIRATES_TREASURE.to_string())?;
        #[allow(unused_mut)]
        let mut st_prince_ali_rescue: Rc<Quest> = Quest::new(cx, Quests::PRINCE_ALI_RESCUE.to_string())?;
        #[allow(unused_mut)]
        let mut st_romeo_n_juliet: Rc<Quest> = Quest::new(cx, Quests::ROMEO_N_JULIET.to_string())?;
        #[allow(unused_mut)]
        let mut st_sheep_shearer: Rc<Quest> = Quest::new(cx, Quests::SHEEP_SHEARER.to_string())?;
        #[allow(unused_mut)]
        let mut st_shield_of_arrav: Rc<Quest> = Quest::new(cx, Quests::SHIELD_OF_ARRAV.to_string())?;
        #[allow(unused_mut)]
        let mut st_the_knights_sword: Rc<Quest> = Quest::new(cx, Quests::THE_KNIGHTS_SWORD.to_string())?;
        #[allow(unused_mut)]
        let mut st_vampire_slayer: Rc<Quest> = Quest::new(cx, Quests::VAMPIRE_SLAYER.to_string())?;
        #[allow(unused_mut)]
        let mut st_witchs_potion: Rc<Quest> = Quest::new(cx, Quests::WITCHS_POTION.to_string())?;
        #[allow(unused_mut)]
        let mut st_dragon_slayer: Rc<Quest> = Quest::new(cx, Quests::DRAGON_SLAYER.to_string())?;
        #[allow(unused_mut)]
        let mut st_witchs_house: Rc<Quest> = Quest::new(cx, Quests::WITCHS_HOUSE.to_string())?;
        #[allow(unused_mut)]
        let mut st_lost_city: Rc<Quest> = Quest::new(cx, Quests::LOST_CITY.to_string())?;
        #[allow(unused_mut)]
        let mut st_heros_quest: Rc<Quest> = Quest::new(cx, Quests::HEROS_QUEST.to_string())?;
        #[allow(unused_mut)]
        let mut st_druidic_ritual: Rc<Quest> = Quest::new(cx, Quests::DRUIDIC_RITUAL.to_string())?;
        #[allow(unused_mut)]
        let mut st_merlins_crystal: Rc<Quest> = Quest::new(cx, Quests::MERLINS_CRYSTAL.to_string())?;
        #[allow(unused_mut)]
        let mut st_scorpion_catcher: Rc<Quest> = Quest::new(cx, Quests::SCORPION_CATCHER.to_string())?;
        #[allow(unused_mut)]
        let mut st_family_crest: Rc<Quest> = Quest::new(cx, Quests::FAMILY_CREST.to_string())?;
        #[allow(unused_mut)]
        let mut st_tribal_totem: Rc<Quest> = Quest::new(cx, Quests::TRIBAL_TOTEM.to_string())?;
        #[allow(unused_mut)]
        let mut st_fishing_contest: Rc<Quest> = Quest::new(cx, Quests::FISHING_CONTEST.to_string())?;
        #[allow(unused_mut)]
        let mut st_monks_friend: Rc<Quest> = Quest::new(cx, Quests::MONKS_FRIEND.to_string())?;
        #[allow(unused_mut)]
        let mut st_temple_of_ikov: Rc<Quest> = Quest::new(cx, Quests::TEMPLE_OF_IKOV.to_string())?;
        #[allow(unused_mut)]
        let mut st_clock_tower: Rc<Quest> = Quest::new(cx, Quests::CLOCK_TOWER.to_string())?;
        #[allow(unused_mut)]
        let mut st_the_holy_grail: Rc<Quest> = Quest::new(cx, Quests::THE_HOLY_GRAIL.to_string())?;
        #[allow(unused_mut)]
        let mut st_fight_arena: Rc<Quest> = Quest::new(cx, Quests::FIGHT_ARENA.to_string())?;
        #[allow(unused_mut)]
        let mut st_tree_gnome_village: Rc<Quest> = Quest::new(cx, Quests::TREE_GNOME_VILLAGE.to_string())?;
        #[allow(unused_mut)]
        let mut st_the_hazeel_cult: Rc<Quest> = Quest::new(cx, Quests::THE_HAZEEL_CULT.to_string())?;
        #[allow(unused_mut)]
        let mut st_sheep_herder: Rc<Quest> = Quest::new(cx, Quests::SHEEP_HERDER.to_string())?;
        #[allow(unused_mut)]
        let mut st_plague_city: Rc<Quest> = Quest::new(cx, Quests::PLAGUE_CITY.to_string())?;
        #[allow(unused_mut)]
        let mut st_sea_slug: Rc<Quest> = Quest::new(cx, Quests::SEA_SLUG.to_string())?;
        #[allow(unused_mut)]
        let mut st_waterfall_quest: Rc<Quest> = Quest::new(cx, Quests::WATERFALL_QUEST.to_string())?;
        #[allow(unused_mut)]
        let mut st_biohazard: Rc<Quest> = Quest::new(cx, Quests::BIOHAZARD.to_string())?;
        #[allow(unused_mut)]
        let mut st_jungle_potion: Rc<Quest> = Quest::new(cx, Quests::JUNGLE_POTION.to_string())?;
        #[allow(unused_mut)]
        let mut st_grand_tree: Rc<Quest> = Quest::new(cx, Quests::GRAND_TREE.to_string())?;
        #[allow(unused_mut)]
        let mut st_shilo_village: Rc<Quest> = Quest::new(cx, Quests::SHILO_VILLAGE.to_string())?;
        #[allow(unused_mut)]
        let mut st_underground_pass: Rc<Quest> = Quest::new(cx, Quests::UNDERGROUND_PASS.to_string())?;
        #[allow(unused_mut)]
        let mut st_observatory_quest: Rc<Quest> = Quest::new(cx, Quests::OBSERVATORY_QUEST.to_string())?;
        #[allow(unused_mut)]
        let mut st_tourist_trap: Rc<Quest> = Quest::new(cx, Quests::TOURIST_TRAP.to_string())?;
        #[allow(unused_mut)]
        let mut st_watchtower: Rc<Quest> = Quest::new(cx, Quests::WATCHTOWER.to_string())?;
        #[allow(unused_mut)]
        let mut st_dwarf_cannon: Rc<Quest> = Quest::new(cx, Quests::DWARF_CANNON.to_string())?;
        #[allow(unused_mut)]
        let mut st_murder_mystery: Rc<Quest> = Quest::new(cx, Quests::MURDER_MYSTERY.to_string())?;
        #[allow(unused_mut)]
        let mut st_digsite: Rc<Quest> = Quest::new(cx, Quests::DIGSITE.to_string())?;
        #[allow(unused_mut)]
        let mut st_gertrudes_cat: Rc<Quest> = Quest::new(cx, Quests::GERTRUDES_CAT.to_string())?;
        #[allow(unused_mut)]
        let mut st_legends_quest: Rc<Quest> = Quest::new(cx, Quests::LEGENDS_QUEST.to_string())?;
        #[allow(unused_mut)]
        let mut st_rune_mysteries: Rc<Quest> = Quest::new(cx, Quests::RUNE_MYSTERIES.to_string())?;
        #[allow(unused_mut)]
        let mut st_peeling_the_onion: Rc<Quest> = Quest::new(cx, Quests::PEELING_THE_ONION.to_string())?;
        Ok(QuestStatics {
            logger: Field::new(st_logger),
            name_map: Field::new(st_name_map),
            none: Field::new(st_none),
            black_knights_fortress: Field::new(st_black_knights_fortress),
            cooks_assistant: Field::new(st_cooks_assistant),
            demon_slayer: Field::new(st_demon_slayer),
            dorics_quest: Field::new(st_dorics_quest),
            the_restless_ghost: Field::new(st_the_restless_ghost),
            goblin_diplomacy: Field::new(st_goblin_diplomacy),
            ernest_the_chicken: Field::new(st_ernest_the_chicken),
            imp_catcher: Field::new(st_imp_catcher),
            pirates_treasure: Field::new(st_pirates_treasure),
            prince_ali_rescue: Field::new(st_prince_ali_rescue),
            romeo_n_juliet: Field::new(st_romeo_n_juliet),
            sheep_shearer: Field::new(st_sheep_shearer),
            shield_of_arrav: Field::new(st_shield_of_arrav),
            the_knights_sword: Field::new(st_the_knights_sword),
            vampire_slayer: Field::new(st_vampire_slayer),
            witchs_potion: Field::new(st_witchs_potion),
            dragon_slayer: Field::new(st_dragon_slayer),
            witchs_house: Field::new(st_witchs_house),
            lost_city: Field::new(st_lost_city),
            heros_quest: Field::new(st_heros_quest),
            druidic_ritual: Field::new(st_druidic_ritual),
            merlins_crystal: Field::new(st_merlins_crystal),
            scorpion_catcher: Field::new(st_scorpion_catcher),
            family_crest: Field::new(st_family_crest),
            tribal_totem: Field::new(st_tribal_totem),
            fishing_contest: Field::new(st_fishing_contest),
            monks_friend: Field::new(st_monks_friend),
            temple_of_ikov: Field::new(st_temple_of_ikov),
            clock_tower: Field::new(st_clock_tower),
            the_holy_grail: Field::new(st_the_holy_grail),
            fight_arena: Field::new(st_fight_arena),
            tree_gnome_village: Field::new(st_tree_gnome_village),
            the_hazeel_cult: Field::new(st_the_hazeel_cult),
            sheep_herder: Field::new(st_sheep_herder),
            plague_city: Field::new(st_plague_city),
            sea_slug: Field::new(st_sea_slug),
            waterfall_quest: Field::new(st_waterfall_quest),
            biohazard: Field::new(st_biohazard),
            jungle_potion: Field::new(st_jungle_potion),
            grand_tree: Field::new(st_grand_tree),
            shilo_village: Field::new(st_shilo_village),
            underground_pass: Field::new(st_underground_pass),
            observatory_quest: Field::new(st_observatory_quest),
            tourist_trap: Field::new(st_tourist_trap),
            watchtower: Field::new(st_watchtower),
            dwarf_cannon: Field::new(st_dwarf_cannon),
            murder_mystery: Field::new(st_murder_mystery),
            digsite: Field::new(st_digsite),
            gertrudes_cat: Field::new(st_gertrudes_cat),
            legends_quest: Field::new(st_legends_quest),
            rune_mysteries: Field::new(st_rune_mysteries),
            peeling_the_onion: Field::new(st_peeling_the_onion),
        })
    }
}
pub struct Quest {
    me: Weak<Quest>,
    // internal quest index
    pub id: Field<Option<i32>>,
    // external quest alias
    pub name: Field<Option<String>>,
    // quest reward
    pub reward: Field<Option<Rc<QuestReward>>>,
}
impl Quest {
    pub fn new_str_i32_quest_reward(cx: &Cx, name: String, id: i32, reward: Rc<QuestReward>) -> Result<Rc<Quest>> {
        #[allow(unused_mut)]
        let mut this_id: Option<i32> = None;
        #[allow(unused_mut)]
        let mut this_name: Option<String> = None;
        #[allow(unused_mut)]
        let mut this_reward: Option<Rc<QuestReward>> = None;
        this_name = Some(name.clone());
        this_id = Some(id);
        this_reward = Some(reward.clone());
        Ok(Rc::new_cyclic(|me| Quest {
            me: me.clone(),
            id: Field::new(this_id),
            name: Field::new(this_name),
            reward: Field::new(this_reward),
        }))
    }
    pub fn new(cx: &Cx, name: String) -> Result<Rc<Quest>> {
        Self::new_str_i32_quest_reward(cx, name.clone(), -1, cx.statics::<QuestRewardStatics>()?.none.get())
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Quest> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    /// Returns the index associated to the Quest
    /// @return
    pub fn id(&self, cx: &Cx) -> Result<Option<i32>> {
        if self.name(cx)?.is_some() {
            return Ok(nn(&Quest::of(cx, self.name(cx)?)?)?.id.get());
        } else {
            return Ok(self.id.get());
        }
    }
    /// Returns the name associated to the Quest
    /// @return
    pub fn name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(self.name.get());
    }
    /// Returns the reward associated to the Quest
    /// @return
    pub fn reward(&self, cx: &Cx) -> Result<Option<Rc<QuestReward>>> {
        if self.name(cx)?.is_some() {
            return Ok(nn(&Quest::of(cx, self.name(cx)?)?)?.reward.get());
        } else {
            return Ok(self.reward.get());
        }
    }
    /// Retrieves a Quest with the present name or one associated to NONE if not found.
    /// Prefer the use by the named Quest alias, e.g. Quest.COOKS_ASSISTANT whenever possible
    /// @param name the quest name. These are found on {@link com.openrsc.server.plugins.shared.constants.Quests}, e.g. COOKS_ASSISTANT
    /// @return the appropriate Quest object
    pub fn of(cx: &Cx, name: Option<String>) -> Result<Option<Rc<Quest>>> {
        let quests: Map<String, Rc<Quest>> = cx.statics::<QuestStatics>()?.name_map.get();
        let quest: Option<Rc<Quest>> = quests.get(&fastrsc_java::string::to_upper_case(&nn(&name)?));
        return Ok(if quest.is_some() { quest.clone() } else { quests.get(&Quests::NONE.to_string()) });
    }
    /// (Re)build the quest table and publish it whole — readers never see a half-built one.
    pub fn init(cx: &Cx, map_quests: Map<String, (i32, Rc<QuestReward>)>) -> Result<()> {
        let quests: Map<String, Rc<Quest>> = Map::hash();
        quests.put(
            Quests::NONE.to_string(),
            Quest::new_str_i32_quest_reward(
                cx,
                Quests::NONE.to_string(),
                -1,
                cx.statics::<QuestRewardStatics>()?.none.get(),
            )?,
        );
        for quest in map_quests.entries() {
            Quest::add_quest(
                cx,
                quests.clone(),
                quest.0.clone(),
                quest.1.clone().0.clone(),
                quest.1.clone().1.clone(),
            )?;
        }
        cx.statics::<QuestStatics>()?.name_map.set(collections::unmodifiable_map(cx, quests.clone())?);
        Ok(())
    }
    pub fn add_quest(
        cx: &Cx,
        quests: Map<String, Rc<Quest>>,
        name: String,
        id: i32,
        reward: Rc<QuestReward>,
    ) -> Result<()> {
        if (!(name == Quests::NONE)) && quests.contains_key(&name.clone()) {
            return Err(Fault::with(Throwable::IllegalArgumentException, format!("duplicate name: {}", name)));
        }
        quests.put(name.clone(), Quest::new_str_i32_quest_reward(cx, name.clone(), id, reward.clone())?);
        Ok(())
    }
}
