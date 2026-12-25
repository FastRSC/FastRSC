//! `openrsc.nav.transports.TeleportSpellRoutes`.

use fastrsc_account_data::quest::QuestId;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::server_data::ServerData;

use crate::registry_enum;
use crate::transport::Transport;
use crate::transports::spec::spell_teleport::{quest_spell, spell};
use crate::transports::spec::transport_def::{Registry, TransportDef};
use crate::transports::spell_transport::RuneCost;

registry_enum! {
    /// The standard spellbook's teleports, one constant each: spell id, magic level, runes (both the gate and the
    /// spend) and the tile the server lands the caster on.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/SpellHandler.java#L1874>.
    pub enum TeleportSpellRoutes: Registry::TeleportSpellRoutes {
        VARROCK_TELEPORT => spell(
            12,
            25,
            RuneCost::new(&[item_id::LAW_RUNE, 1, item_id::FIRE_RUNE, 1, item_id::AIR_RUNE, 3]),
            120,
            504,
        ),
        LUMBRIDGE_TELEPORT => spell(
            15,
            31,
            RuneCost::new(&[item_id::LAW_RUNE, 1, item_id::EARTH_RUNE, 1, item_id::AIR_RUNE, 3]),
            120,
            648,
        ),
        FALADOR_TELEPORT => spell(
            18,
            37,
            RuneCost::new(&[item_id::LAW_RUNE, 1, item_id::WATER_RUNE, 1, item_id::AIR_RUNE, 3]),
            312,
            552,
        ),
        CAMELOT_TELEPORT => spell(22, 45, RuneCost::new(&[item_id::LAW_RUNE, 1, item_id::AIR_RUNE, 5]), 456, 456),

        ARDOUGNE_TELEPORT => quest_spell(
            26,
            51,
            RuneCost::new(&[item_id::LAW_RUNE, 2, item_id::WATER_RUNE, 2]),
            588,
            621,
            QuestId::PLAGUE_CITY.id(),
            "ardougne_scroll",
        ),
        WATCHTOWER_TELEPORT => quest_spell(
            31,
            58,
            RuneCost::new(&[item_id::LAW_RUNE, 2, item_id::EARTH_RUNE, 2]),
            493,
            3525,
            QuestId::WATCHTOWER.id(),
            "watchtower_scroll",
        ),
    }
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for s in TeleportSpellRoutes::VALUES {
        out.extend(s.expand(env));
    }
    out
}
