/// The skills, by the server's skill id on a world without the custom skill set. Runecraft and Harvesting exist only
/// where the world turns them on; elsewhere their ids read as 0.
///
/// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/constants/Skills.java#L250">Skills.Skills</a>
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Skill {
    ATTACK,
    DEFENSE,
    STRENGTH,
    HITS,
    RANGED,
    PRAYER,
    MAGIC,
    COOKING,
    WOODCUTTING,
    FLETCHING,
    FISHING,
    FIREMAKING,
    CRAFTING,
    SMITHING,
    MINING,
    HERBLAW,
    AGILITY,
    THIEVING,
    RUNECRAFT,
    HARVESTING,
}

impl Skill {
    pub const VALUES: [Skill; 20] = [
        Skill::ATTACK,
        Skill::DEFENSE,
        Skill::STRENGTH,
        Skill::HITS,
        Skill::RANGED,
        Skill::PRAYER,
        Skill::MAGIC,
        Skill::COOKING,
        Skill::WOODCUTTING,
        Skill::FLETCHING,
        Skill::FISHING,
        Skill::FIREMAKING,
        Skill::CRAFTING,
        Skill::SMITHING,
        Skill::MINING,
        Skill::HERBLAW,
        Skill::AGILITY,
        Skill::THIEVING,
        Skill::RUNECRAFT,
        Skill::HARVESTING,
    ];

    pub const COUNT: usize = Skill::VALUES.len();

    /// The server's skill id.
    pub const fn id(self) -> i32 {
        match self {
            Skill::ATTACK => 0,
            Skill::DEFENSE => 1,
            Skill::STRENGTH => 2,
            Skill::HITS => 3,
            Skill::RANGED => 4,
            Skill::PRAYER => 5,
            Skill::MAGIC => 6,
            Skill::COOKING => 7,
            Skill::WOODCUTTING => 8,
            Skill::FLETCHING => 9,
            Skill::FISHING => 10,
            Skill::FIREMAKING => 11,
            Skill::CRAFTING => 12,
            Skill::SMITHING => 13,
            Skill::MINING => 14,
            Skill::HERBLAW => 15,
            Skill::AGILITY => 16,
            Skill::THIEVING => 17,
            Skill::RUNECRAFT => 18,
            Skill::HARVESTING => 19,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Skill::ATTACK => "ATTACK",
            Skill::DEFENSE => "DEFENSE",
            Skill::STRENGTH => "STRENGTH",
            Skill::HITS => "HITS",
            Skill::RANGED => "RANGED",
            Skill::PRAYER => "PRAYER",
            Skill::MAGIC => "MAGIC",
            Skill::COOKING => "COOKING",
            Skill::WOODCUTTING => "WOODCUTTING",
            Skill::FLETCHING => "FLETCHING",
            Skill::FISHING => "FISHING",
            Skill::FIREMAKING => "FIREMAKING",
            Skill::CRAFTING => "CRAFTING",
            Skill::SMITHING => "SMITHING",
            Skill::MINING => "MINING",
            Skill::HERBLAW => "HERBLAW",
            Skill::AGILITY => "AGILITY",
            Skill::THIEVING => "THIEVING",
            Skill::RUNECRAFT => "RUNECRAFT",
            Skill::HARVESTING => "HARVESTING",
        }
    }

    pub(crate) const fn index(self) -> usize {
        self.id() as usize
    }
}

impl std::fmt::Display for Skill {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}
