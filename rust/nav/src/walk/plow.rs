//! `Plow`: when a walk may attack the NPC that body-blocks its only way on. The attacker is moved onto its victim's
//! tile, so the fight carries the walk past the block, and walking on is a retreat, which the server allows once the
//! opponent has struck three times.
//!
//! See [Mob.startCombat](https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/Mob.java#L799)
//! and [WalkRequest.process](https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/WalkRequest.java#L37).

use fastrsc_game_data::defs::NpcDef;

/// Ticks a sealed way is waited out, in case the blocker moves off, before it is attacked.
pub const PATIENCE: i32 = 10;

/// Whether a blocker of `def` may be attacked: it is attackable and not already fighting, and `can_engage` says it
/// can be reached from where the walker stands.
pub fn plowable(def: Option<&NpcDef>, in_combat: bool, can_engage: bool) -> bool {
    def.is_some_and(|d| d.attackable) && !in_combat && can_engage
}
