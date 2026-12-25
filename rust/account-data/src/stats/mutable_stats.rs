use std::sync::Arc;

use super::{Skill, Stats};

/// Skill levels being written skill by skill; read them through [`MutableStats::snapshot`]. Not thread-safe.
#[derive(Clone, Debug)]
pub struct MutableStats {
    levels: [i32; Skill::COUNT],
    base_levels: [i32; Skill::COUNT],
    xp: [i64; Skill::COUNT],
    server_skill_count: i32,
    snapshot: Option<Arc<Stats>>,
}

impl Default for MutableStats {
    fn default() -> Self {
        MutableStats::new()
    }
}

impl MutableStats {
    pub fn new() -> MutableStats {
        MutableStats {
            levels: [0; Skill::COUNT],
            base_levels: [0; Skill::COUNT],
            xp: [0; Skill::COUNT],
            server_skill_count: Skill::COUNT as i32,
            snapshot: None,
        }
    }

    /// Sets how many skills the server has, which [`Stats::total_level`] sums over.
    pub fn set_server_skill_count(&mut self, count: i32) {
        if count == self.server_skill_count {
            return;
        }
        self.snapshot = None;
        self.server_skill_count = count;
    }

    /// The current levels, frozen. The same instance is returned until the next change.
    pub fn snapshot(&mut self) -> Arc<Stats> {
        self.snapshot
            .get_or_insert_with(|| {
                Arc::new(Stats::new(self.levels, self.base_levels, self.xp, self.server_skill_count))
            })
            .clone()
    }

    /// Sets every skill from arrays indexed by skill id; entries past [`Skill::COUNT`] are ignored.
    pub fn set_all(&mut self, levels: &[i32], base_levels: &[i32], xp: &[i64]) {
        self.snapshot = None;
        let n = levels.len().min(self.levels.len());
        self.levels[..n].copy_from_slice(&levels[..n]);
        let n = base_levels.len().min(self.base_levels.len());
        self.base_levels[..n].copy_from_slice(&base_levels[..n]);
        let n = xp.len().min(self.xp.len());
        self.xp[..n].copy_from_slice(&xp[..n]);
    }

    pub fn set_skill(&mut self, skill: i32, level: i32, base_level: i32, xp: i64) {
        let Some(i) = usize::try_from(skill).ok().filter(|&i| i < self.levels.len()) else { return };

        self.snapshot = None;
        self.levels[i] = level;
        self.base_levels[i] = base_level;
        self.xp[i] = xp;
    }

    pub fn set_levels(&mut self, skill: i32, level: i32, base_level: i32) {
        let Some(i) = usize::try_from(skill).ok().filter(|&i| i < self.levels.len()) else { return };

        self.snapshot = None;
        self.levels[i] = level;
        self.base_levels[i] = base_level;
    }

    pub fn set_xp(&mut self, skill: i32, xp: i64) {
        let Some(i) = usize::try_from(skill).ok().filter(|&i| i < self.xp.len()) else { return };

        self.snapshot = None;
        self.xp[i] = xp;
    }
}
