//! `SpellHandler` (net/rsc/handlers/SpellHandler.java): the spell helpers content calls, the engine's.

use crate::api::external::spell_def::SpellDef;
use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::{engine, world};
use crate::fault::{Fault, Result};

/// The engine's definition of a spell's handle; a null spell throws, as `spell.engine()` does.
fn def(cx: &Cx, spell: Option<SpellDef>) -> Result<fastrsc_world::defs::SpellDef> {
    let spell = spell.ok_or_else(Fault::null)?;
    if !handles::is(spell.0, Tag::SpellDef) {
        return Err(Fault::null());
    }
    let at = handles::payload(spell.0) as usize;
    world(cx, |w| w.image.definitions.spells.get(at).cloned()).ok_or_else(Fault::null)
}

/// `checkAndRemoveRunes(player, spell)` (SpellHandler.java:12-15): the runes checked and taken, the magic cape's roll
/// included.
pub fn check_and_remove_runes(cx: &Cx, player: Player, spell: Option<SpellDef>) -> Result<bool> {
    let p = handles::player_id(player)?;
    let spell = def(cx, spell)?;
    engine(cx, |w| fastrsc_server::player::magic::check_and_remove_runes(w, p, &spell, None))
}

/// `finalizeSpell(player, spell, message)` (SpellHandler.java:17-20): with the experience.
pub fn finalize_spell(cx: &Cx, player: Player, spell: Option<SpellDef>, message: &str) -> Result<()> {
    let p = handles::player_id(player)?;
    let spell = def(cx, spell)?;
    engine(cx, |w| fastrsc_server::player::magic::finalize_spell(w, p, &spell, Some(message), true))
}
