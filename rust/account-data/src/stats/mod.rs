//! `openrsc.bot.api.stats`.

mod mutable_stats;
mod skill;
#[allow(clippy::module_inception)]
mod stats;

pub use mutable_stats::MutableStats;
pub use skill::Skill;
pub use stats::Stats;
