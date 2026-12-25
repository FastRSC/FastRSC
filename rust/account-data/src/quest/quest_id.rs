/// The server's quest ids. A stage is 0 before a quest starts, positive while it is under way and negative once it is
/// complete, so test completion with [`QuestId::is_completed`]: Shield of Arrav completes at -1 or -2, by gang.
///
/// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/constants/Quests.java#L4">Quests.BLACK_KNIGHTS_FORTRESS</a>
/// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/player/Player.java#L1404">Player.calculateQuestPoints</a>
/// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/player/Player.java#L1416">Player.getQuestStage</a>
/// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/ShieldOfArrav.java#L32">ShieldOfArrav.BLACK_ARM_COMPLETE</a>
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum QuestId {
    BLACK_KNIGHTS_FORTRESS,
    COOKS_ASSISTANT,
    DEMON_SLAYER,
    DORICS_QUEST,
    THE_RESTLESS_GHOST,
    GOBLIN_DIPLOMACY,
    ERNEST_THE_CHICKEN,
    IMP_CATCHER,
    PIRATES_TREASURE,
    PRINCE_ALI_RESCUE,
    ROMEO_N_JULIET,
    SHEEP_SHEARER,
    SHIELD_OF_ARRAV,
    THE_KNIGHTS_SWORD,
    VAMPIRE_SLAYER,
    WITCHS_POTION,
    DRAGON_SLAYER,
    WITCHS_HOUSE,
    LOST_CITY,
    HEROS_QUEST,
    DRUIDIC_RITUAL,
    MERLINS_CRYSTAL,
    SCORPION_CATCHER,
    FAMILY_CREST,
    TRIBAL_TOTEM,
    FISHING_CONTEST,
    MONKS_FRIEND,
    TEMPLE_OF_IKOV,
    CLOCK_TOWER,
    THE_HOLY_GRAIL,
    FIGHT_ARENA,
    TREE_GNOME_VILLAGE,
    THE_HAZEEL_CULT,
    SHEEP_HERDER,
    PLAGUE_CITY,
    SEA_SLUG,
    WATERFALL_QUEST,
    BIOHAZARD,
    JUNGLE_POTION,
    GRAND_TREE,
    SHILO_VILLAGE,
    UNDERGROUND_PASS,
    OBSERVATORY_QUEST,
    TOURIST_TRAP,
    WATCHTOWER,
    DWARF_CANNON,
    MURDER_MYSTERY,
    DIGSITE,
    GERTRUDES_CAT,
    LEGENDS_QUEST,
    RUNE_MYSTERIES,
    PEELING_THE_ONION,
}

/// Each constant's server id, name and display name, in declaration order.
const TABLE: [(QuestId, i32, &str, &str); 52] = [
    (QuestId::BLACK_KNIGHTS_FORTRESS, 0, "BLACK_KNIGHTS_FORTRESS", "Black Knight's Fortress"),
    (QuestId::COOKS_ASSISTANT, 1, "COOKS_ASSISTANT", "Cook's Assistant"),
    (QuestId::DEMON_SLAYER, 2, "DEMON_SLAYER", "Demon Slayer"),
    (QuestId::DORICS_QUEST, 3, "DORICS_QUEST", "Doric's Quest"),
    (QuestId::THE_RESTLESS_GHOST, 4, "THE_RESTLESS_GHOST", "The Restless Ghost"),
    (QuestId::GOBLIN_DIPLOMACY, 5, "GOBLIN_DIPLOMACY", "Goblin Diplomacy"),
    (QuestId::ERNEST_THE_CHICKEN, 6, "ERNEST_THE_CHICKEN", "Ernest the Chicken"),
    (QuestId::IMP_CATCHER, 7, "IMP_CATCHER", "Imp Catcher"),
    (QuestId::PIRATES_TREASURE, 8, "PIRATES_TREASURE", "Pirate's Treasure"),
    (QuestId::PRINCE_ALI_RESCUE, 9, "PRINCE_ALI_RESCUE", "Prince Ali Rescue"),
    (QuestId::ROMEO_N_JULIET, 10, "ROMEO_N_JULIET", "Romeo & Juliet"),
    (QuestId::SHEEP_SHEARER, 11, "SHEEP_SHEARER", "Sheep Shearer"),
    (QuestId::SHIELD_OF_ARRAV, 12, "SHIELD_OF_ARRAV", "Shield of Arrav"),
    (QuestId::THE_KNIGHTS_SWORD, 13, "THE_KNIGHTS_SWORD", "The Knight's Sword"),
    (QuestId::VAMPIRE_SLAYER, 14, "VAMPIRE_SLAYER", "Vampire Slayer"),
    (QuestId::WITCHS_POTION, 15, "WITCHS_POTION", "Witch's Potion"),
    (QuestId::DRAGON_SLAYER, 16, "DRAGON_SLAYER", "Dragon Slayer"),
    (QuestId::WITCHS_HOUSE, 17, "WITCHS_HOUSE", "Witch's House"),
    (QuestId::LOST_CITY, 18, "LOST_CITY", "Lost City"),
    (QuestId::HEROS_QUEST, 19, "HEROS_QUEST", "Hero's Quest"),
    (QuestId::DRUIDIC_RITUAL, 20, "DRUIDIC_RITUAL", "Druidic Ritual"),
    (QuestId::MERLINS_CRYSTAL, 21, "MERLINS_CRYSTAL", "Merlin's Crystal"),
    (QuestId::SCORPION_CATCHER, 22, "SCORPION_CATCHER", "Scorpion Catcher"),
    (QuestId::FAMILY_CREST, 23, "FAMILY_CREST", "Family Crest"),
    (QuestId::TRIBAL_TOTEM, 24, "TRIBAL_TOTEM", "Tribal Totem"),
    (QuestId::FISHING_CONTEST, 25, "FISHING_CONTEST", "Fishing Contest"),
    (QuestId::MONKS_FRIEND, 26, "MONKS_FRIEND", "Monk's Friend"),
    (QuestId::TEMPLE_OF_IKOV, 27, "TEMPLE_OF_IKOV", "Temple of Ikov"),
    (QuestId::CLOCK_TOWER, 28, "CLOCK_TOWER", "Clock Tower"),
    (QuestId::THE_HOLY_GRAIL, 29, "THE_HOLY_GRAIL", "The Holy Grail"),
    (QuestId::FIGHT_ARENA, 30, "FIGHT_ARENA", "Fight Arena"),
    (QuestId::TREE_GNOME_VILLAGE, 31, "TREE_GNOME_VILLAGE", "Tree Gnome Village"),
    (QuestId::THE_HAZEEL_CULT, 32, "THE_HAZEEL_CULT", "The Hazeel Cult"),
    (QuestId::SHEEP_HERDER, 33, "SHEEP_HERDER", "Sheep Herder"),
    (QuestId::PLAGUE_CITY, 34, "PLAGUE_CITY", "Plague City"),
    (QuestId::SEA_SLUG, 35, "SEA_SLUG", "Sea Slug"),
    (QuestId::WATERFALL_QUEST, 36, "WATERFALL_QUEST", "Waterfall Quest"),
    (QuestId::BIOHAZARD, 37, "BIOHAZARD", "Biohazard"),
    (QuestId::JUNGLE_POTION, 38, "JUNGLE_POTION", "Jungle Potion"),
    (QuestId::GRAND_TREE, 39, "GRAND_TREE", "The Grand Tree"),
    (QuestId::SHILO_VILLAGE, 40, "SHILO_VILLAGE", "Shilo Village"),
    (QuestId::UNDERGROUND_PASS, 41, "UNDERGROUND_PASS", "Underground Pass"),
    (QuestId::OBSERVATORY_QUEST, 42, "OBSERVATORY_QUEST", "Observatory Quest"),
    (QuestId::TOURIST_TRAP, 43, "TOURIST_TRAP", "Tourist Trap"),
    (QuestId::WATCHTOWER, 44, "WATCHTOWER", "Watchtower"),
    (QuestId::DWARF_CANNON, 45, "DWARF_CANNON", "Dwarf Cannon"),
    (QuestId::MURDER_MYSTERY, 46, "MURDER_MYSTERY", "Murder Mystery"),
    (QuestId::DIGSITE, 47, "DIGSITE", "Digsite"),
    (QuestId::GERTRUDES_CAT, 48, "GERTRUDES_CAT", "Gertrude's Cat"),
    (QuestId::LEGENDS_QUEST, 49, "LEGENDS_QUEST", "Legends Quest"),
    (QuestId::RUNE_MYSTERIES, 50, "RUNE_MYSTERIES", "Rune Mysteries"),
    (QuestId::PEELING_THE_ONION, 51, "PEELING_THE_ONION", "Peeling the Onion"),
];

impl QuestId {
    pub const STAGE_NOT_STARTED: i32 = 0;
    pub const STAGE_COMPLETED: i32 = -1;
    /// Shield of Arrav's completed stage for the Black Arm gang; [`QuestId::STAGE_COMPLETED`] is the Phoenix one.
    pub const STAGE_COMPLETED_BLACK_ARM: i32 = -2;

    pub const VALUES: [QuestId; 52] = {
        let mut values = [QuestId::BLACK_KNIGHTS_FORTRESS; 52];
        let mut i = 0;
        while i < TABLE.len() {
            values[i] = TABLE[i].0;
            i += 1;
        }
        values
    };

    pub const fn id(self) -> i32 {
        TABLE[self as usize].1
    }

    /// The Java constant's name.
    pub const fn name(self) -> &'static str {
        TABLE[self as usize].2
    }

    pub const fn display_name(self) -> &'static str {
        TABLE[self as usize].3
    }

    pub fn is_completed(stage: i32) -> bool {
        stage < 0
    }

    /// The quest with server id `id`, or none.
    pub fn get_by_id(id: i32) -> Option<QuestId> {
        TABLE.iter().find(|row| row.1 == id).map(|row| row.0)
    }

    /// The display name of `quest_id`, or `"quest <id>"` for an unknown one.
    pub fn name_of(quest_id: i32) -> String {
        match QuestId::get_by_id(quest_id) {
            Some(q) => q.display_name().to_string(),
            None => format!("quest {quest_id}"),
        }
    }
}

impl std::fmt::Display for QuestId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

#[cfg(test)]
mod tests {
    use super::TABLE;

    #[test]
    fn table_is_in_declaration_order() {
        for (i, row) in TABLE.iter().enumerate() {
            assert_eq!(row.0 as usize, i, "{}", row.2);
        }
    }
}
