//! The skills a world has.

use fastrsc_world::config::ServerConfig;

pub const HITS: usize = 3;

/// `Skills.originalCurveExperienceArray` (constants/Skills.java:39-183): the stored experience (four per point) a
/// level from 2 up needs; the last entries wrap past `Integer.MAX_VALUE` as upstream's casts do.
const EXPERIENCE: [i32; 142] = [
    332,
    696,
    1104,
    1552,
    2048,
    2600,
    3204,
    3876,
    4616,
    5432,
    6336,
    7332,
    8428,
    9644,
    10984,
    12460,
    14092,
    15892,
    17880,
    20072,
    22496,
    25164,
    28112,
    31368,
    34960,
    38920,
    43296,
    48124,
    53452,
    59332,
    65824,
    72988,
    80896,
    89624,
    99260,
    109892,
    121632,
    134592,
    148896,
    164684,
    182116,
    201356,
    222596,
    246048,
    271932,
    300508,
    332056,
    366884,
    405332,
    447780,
    494640,
    546376,
    603488,
    666544,
    736160,
    813016,
    897864,
    991544,
    1094968,
    1209152,
    1335216,
    1474396,
    1628060,
    1797712,
    1985016,
    2191812,
    2420128,
    2672204,
    2950508,
    3257780,
    3597028,
    3971580,
    4385112,
    4841684,
    5345772,
    5902324,
    6516800,
    7195232,
    7944272,
    8771272,
    9684348,
    10692456,
    11805492,
    13034376,
    14391168,
    15889176,
    17543104,
    19369180,
    21385328,
    23611324,
    26069012,
    28782516,
    31778456,
    35086232,
    38738308,
    42770516,
    47222424,
    52137724,
    57564640,
    63556436,
    70171904,
    77475968,
    85540292,
    94444024,
    104274528,
    115128276,
    127111772,
    140342616,
    154950644,
    171079204,
    188886564,
    208547476,
    230254872,
    254221772,
    280683360,
    309899312,
    342156328,
    377770948,
    417092668,
    460507296,
    508441024,
    561364096,
    619795904,
    684309760,
    755538944,
    834182272,
    921011520,
    1016878848,
    1122724864,
    1239588352,
    1368616064,
    1511074304,
    1668360832,
    1842019200,
    2033753728,
    -2049521664,
    -1815794944,
    -1557739776,
    -1272823552,
    -958250496,
    -610934016,
    -227465216,
];

/// A new character's hits experience: a literal, not the curve's value for level 10 (GameDatabase.java:388-390).
pub const NEW_HITS_XP: i32 = 4000;

/// The skills a world has, in id order, with their starting levels (`Skills`, Skills.java:186-256): the authentic
/// eighteen, then runecraft and harvesting where configured, or the retro influence set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillTable {
    pub names: Vec<&'static str>,
    pub short_names: Vec<&'static str>,
    pub min_levels: Vec<i32>,
}

impl SkillTable {
    pub fn of(config: &ServerConfig) -> SkillTable {
        let mut names: Vec<&'static str> = Vec::new();
        if config.retro.influence_instead_qp {
            names.extend([
                "Attack",
                "Defense",
                "Strength",
                "Hits",
                "Ranged",
                "Thieving",
                "Influence",
                "PrayGood",
                "PrayEvil",
                "GoodMagic",
                "EvilMagic",
                "Cooking",
                "Tailoring",
                "Woodcutting",
                "Firemaking",
                "Crafting",
                "Smithing",
                "Mining",
                "Herblaw",
            ]);
        } else {
            names.extend([
                "Attack",
                "Defense",
                "Strength",
                "Hits",
                "Ranged",
                "Prayer",
                "Magic",
                "Cooking",
                "Woodcutting",
                "Fletching",
                "Fishing",
                "Firemaking",
                "Crafting",
                "Smithing",
                "Mining",
                "Herblaw",
                "Agility",
                "Thieving",
            ]);
            if config.custom.want_runecraft {
                names.push("Runecraft");
            }
            if config.custom.want_harvesting {
                names.push("Harvesting");
            }
        }
        let min_levels = (0..names.len()).map(|i| if i == HITS { 10 } else { 1 }).collect();
        // Only the authentic table shortens woodcutting (constants/Skills.java:210-238): the retro one keeps the
        // long name.
        let mut short_names = names.clone();
        if !config.retro.influence_instead_qp {
            let at = short_names.iter().position(|&n| n == "Woodcutting").expect("the authentic table has woodcutting");
            short_names[at] = "Woodcut";
        }
        SkillTable { names, short_names, min_levels }
    }

    pub fn count(&self) -> usize {
        self.names.len()
    }

    /// `Skills.getSkillIndex` (constants/Skills.java:274-283): by short or long name, ignoring case; -1 for none.
    pub fn index(&self, name: &str) -> i32 {
        for i in 0..self.names.len() {
            if fastrsc_java::string::equals_ignore_case(self.short_names[i], name)
                || fastrsc_java::string::equals_ignore_case(self.names[i], name)
            {
                return i as i32;
            }
        }
        -1
    }

    /// A new character's experience per skill: 0 at level 1, the hits literal for hits.
    pub fn new_xp(&self) -> Vec<i32> {
        let mut xp = vec![0; self.count()];
        xp[HITS] = NEW_HITS_XP;
        xp
    }
}

/// `Skills.originalCurveExperienceArray[index]` (constants/Skills.java:39): the experience a level past index + 1
/// needs.
pub fn curve(index: usize) -> i32 {
    EXPERIENCE[index]
}

/// `Skills.experienceForLevel` (model/Skills.java:74-81): 0 for level 1 and off the table.
pub fn experience_for_level(level: i32) -> i32 {
    let i = level.wrapping_sub(2);
    if i == -1 {
        return 0;
    }
    // Upstream bounds the index by the table's length, not its last index, so one past the end throws: no level a
    // world's table starts a skill at reaches it.
    if i < 0 || i as usize > EXPERIENCE.len() {
        return 0;
    }
    EXPERIENCE[i as usize]
}

/// [`experience_for_level`] for a level a command names: one past the table's end throws, as upstream's bound lets
/// it.
pub fn checked_experience_for_level(level: i32) -> Result<i32, crate::fault::Fault> {
    if level.wrapping_sub(2) == EXPERIENCE.len() as i32 {
        return Err(crate::fault::Fault::index_out_of_bounds(format!(
            "Index {} out of bounds for length {}",
            EXPERIENCE.len(),
            EXPERIENCE.len()
        )));
    }
    Ok(experience_for_level(level))
}

/// `Skills.getLevelForExperience(exp, start, limit)` (model/Skills.java:63-72): the first level from `start` up
/// whose next step is not reached, a negative experience past every non-negative step.
pub fn level_for_experience(exp: i32, start: i32, limit: i32) -> i32 {
    for level in start - 1..limit - 1 {
        let step = EXPERIENCE[level as usize];
        if exp < 0 && step >= 0 {
            continue;
        }
        if exp >= step {
            continue;
        }
        return level + 1;
    }
    limit
}
