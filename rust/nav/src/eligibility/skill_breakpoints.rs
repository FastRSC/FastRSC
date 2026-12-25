//! `openrsc.nav.eligibility.SkillBreakpoints`.

use std::collections::BTreeSet;

use fastrsc_account_data::stats::{Skill, Stats};

use super::eligibility_inputs::{Fact, Kind};

/// The levels at which some gate's answer changes: per skill, the thresholds of the current-level and base-level
/// facts it was built from, and those of the total-level facts. A level's rung is how many of its thresholds it has
/// reached; every level on one rung answers each of those gates alike, so two accounts with equal rungs are
/// indistinguishable to them. A skill no fact names has no thresholds and every level is on rung 0.
///
/// Immutable, and safe to share between threads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillBreakpoints {
    current: Vec<Vec<i32>>,
    base: Vec<Vec<i32>>,
    current_skills: Vec<usize>,
    base_skills: Vec<usize>,
    total: Vec<i32>,
}

impl SkillBreakpoints {
    fn new(current: Vec<Vec<i32>>, base: Vec<Vec<i32>>, total: Vec<i32>) -> SkillBreakpoints {
        let current_skills = gated(&current);
        let base_skills = gated(&base);
        SkillBreakpoints { current, base, current_skills, base_skills, total }
    }

    /// The breakpoints of `facts`; facts that read no level are ignored. Java's `of(Iterable)` and `of(Fact[])`.
    pub fn of<'f>(facts: impl IntoIterator<Item = &'f Fact>) -> SkillBreakpoints {
        let mut cur = sets();
        let mut bas = sets();
        let mut tot: BTreeSet<i32> = BTreeSet::new();
        for f in facts {
            if f.kind == Kind::SKILL_AT_LEAST {
                cur[ordinal(skill_of(f))].insert(f.threshold);
            } else if f.kind == Kind::BASE_SKILL_AT_LEAST {
                bas[ordinal(skill_of(f))].insert(f.threshold);
            } else if f.kind == Kind::TOTAL_LEVEL_AT_LEAST {
                tot.insert(f.threshold);
            }
        }
        SkillBreakpoints::new(arrays(&cur), arrays(&bas), tot.into_iter().collect())
    }

    /// The distinct current-level thresholds of `skill`, ascending; empty when none.
    pub fn current(&self, skill: Skill) -> Vec<i32> {
        self.current[ordinal(skill)].clone()
    }

    /// The distinct base-level thresholds of `skill`, ascending; empty when none.
    pub fn base(&self, skill: Skill) -> Vec<i32> {
        self.base[ordinal(skill)].clone()
    }

    /// How many of `skill`'s current-level thresholds are at or below `level`.
    pub fn current_rung(&self, skill: Skill, level: i32) -> i32 {
        rung(&self.current[ordinal(skill)], level)
    }

    /// Every rung of `stats`, written into a new array from index `offset` on: the current-level rung of each skill
    /// with such thresholds, then the base-level ones, both in skill order, then the total level's when there are
    /// total-level thresholds. The first `offset` entries are left 0 for the caller.
    pub fn rungs(&self, stats: &Stats, offset: usize) -> Vec<i32> {
        let mut out =
            vec![
                0;
                offset + self.current_skills.len() + self.base_skills.len() + if self.total.is_empty() { 0 } else { 1 }
            ];
        let mut k = offset;
        for &s in &self.current_skills {
            out[k] = rung(&self.current[s], stats.level_by_id(s as i32));
            k += 1;
        }
        for &s in &self.base_skills {
            out[k] = rung(&self.base[s], stats.base_level_by_id(s as i32));
            k += 1;
        }
        if !self.total.is_empty() {
            out[k] = rung(&self.total, stats.total_level());
        }
        out
    }
}

fn skill_of(f: &Fact) -> Skill {
    f.skill.expect("a skill fact has its skill")
}

/// Java's `Skill.ordinal()`, which is the skill's id.
fn ordinal(skill: Skill) -> usize {
    skill.id() as usize
}

fn rung(thresholds: &[i32], level: i32) -> i32 {
    let mut lo = 0usize;
    let mut hi = thresholds.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        if thresholds[mid] <= level {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo as i32
}

fn sets() -> Vec<BTreeSet<i32>> {
    (0..Skill::COUNT).map(|_| BTreeSet::new()).collect()
}

fn arrays(sets: &[BTreeSet<i32>]) -> Vec<Vec<i32>> {
    sets.iter().map(|s| s.iter().copied().collect()).collect()
}

fn gated(thresholds: &[Vec<i32>]) -> Vec<usize> {
    (0..thresholds.len()).filter(|&i| !thresholds[i].is_empty()).collect()
}
