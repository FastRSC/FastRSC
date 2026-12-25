use std::sync::{Arc, LazyLock};

use super::{MutableStats, Skill};
use crate::eligibility::account_facts;

/// An account's skills, frozen. Each skill has a current level, which drains and boosts; a base level, which its
/// experience earns; and the experience itself, in the server's quarter points: 0 to [`Stats::XP_LIMIT`], which a
/// world without an experience cap passes by starting again from 0.
///
/// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/Skills.java#L208-L219">Skills.addExperience</a>
#[derive(Clone, Debug)]
pub struct Stats {
    levels: [i32; Skill::COUNT],
    base_levels: [i32; Skill::COUNT],
    xp: [i64; Skill::COUNT],

    server_skill_count: i32,
    combat_level: i32,
}

static EMPTY: LazyLock<Arc<Stats>> = LazyLock::new(|| MutableStats::new().snapshot());

impl Stats {
    /// The most experience a skill holds, in quarter points: the server's unsigned 32 bits.
    pub const XP_LIMIT: i64 = 0xFFFF_FFFF;

    /// `Stats.EMPTY`.
    pub fn empty() -> Arc<Stats> {
        EMPTY.clone()
    }

    pub(crate) fn new(
        levels: [i32; Skill::COUNT],
        base_levels: [i32; Skill::COUNT],
        xp: [i64; Skill::COUNT],
        server_skill_count: i32,
    ) -> Stats {
        let mut stats = Stats { levels, base_levels, xp, server_skill_count, combat_level: 0 };
        stats.combat_level = account_facts::combat_level(&stats);
        stats
    }

    pub fn server_skill_count(&self) -> i32 {
        self.server_skill_count
    }

    /// The current level of skill `skill_id`; 0 when out of range, as for the raw-id reads below.
    pub fn level_by_id(&self, skill_id: i32) -> i32 {
        usize::try_from(skill_id).ok().and_then(|i| self.levels.get(i)).copied().unwrap_or(0)
    }

    pub fn base_level_by_id(&self, skill_id: i32) -> i32 {
        usize::try_from(skill_id).ok().and_then(|i| self.base_levels.get(i)).copied().unwrap_or(0)
    }

    pub fn xp_by_id(&self, skill_id: i32) -> i64 {
        usize::try_from(skill_id).ok().and_then(|i| self.xp.get(i)).copied().unwrap_or(0)
    }

    pub fn level(&self, skill: Skill) -> i32 {
        self.levels[skill.index()]
    }

    pub fn base_level(&self, skill: Skill) -> i32 {
        self.base_levels[skill.index()]
    }

    pub fn xp(&self, skill: Skill) -> i64 {
        self.xp[skill.index()]
    }

    /// The experience gained from `before` to `after`, both in quarter points: a skill that passed
    /// [`Stats::XP_LIMIT`] and started again from 0 gained what it took to get there, and one that fell gained a
    /// negative amount.
    pub fn xp_gained(before: i64, after: i64) -> i64 {
        i64::from(after.wrapping_sub(before) as i32)
    }

    /// The base levels summed over the server's skills, as the server sums them.
    ///
    /// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/Skills.java#L88">Skills.getTotalLevel</a>
    pub fn total_level(&self) -> i32 {
        let n = usize::try_from(self.server_skill_count).unwrap_or(0).min(self.base_levels.len());
        let mut total = 0i32;
        for &level in &self.base_levels[..n] {
            total = total.wrapping_add(level);
        }
        total
    }

    /// A copy with `skill`'s current level set to `level`.
    pub fn with_level(&self, skill: Skill, level: i32) -> Stats {
        let mut projected = self.levels;
        projected[skill.index()] = level;
        Stats::new(projected, self.base_levels, self.xp, self.server_skill_count)
    }

    /// The combat level of the base levels, by [`account_facts::combat_level`].
    pub fn combat_level(&self) -> i32 {
        self.combat_level
    }
}
