//! `openrsc.nav.transports.ItemTeleports`.

use std::collections::HashMap;

use fastrsc_game_data::data::item_id;
use fastrsc_game_data::server_data::ServerData;

use crate::charge::Charge;
use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::nav_policy::NavPolicy;
use crate::registry_enum;
use crate::transport::Transport;
use crate::transport_ref::TransportRef;
use crate::transports::spec::item_rub::rub;
use crate::transports::spec::operate_item::operate;
use crate::transports::spec::rows::{can_kill_at, note, only_in, to, when};
use crate::transports::spec::transport_def::{Registry, TransportDef};
use crate::transports::spec::world_gate::item;
use crate::transports::spell_transport::SpellTransport;

registry_enum! {
    pub enum ItemTeleports: Registry::ItemTeleports {
        DRAGONSTONE_AMULET_EDGEVILLE => rub(Charge::DRAGONSTONE_AMULET, to(226, 447), 60, &["edgeville"]),
        DRAGONSTONE_AMULET_KARAMJA => rub(Charge::DRAGONSTONE_AMULET, to(360, 696), 60, &["karamja"]),
        DRAGONSTONE_AMULET_DRAYNOR => rub(Charge::DRAGONSTONE_AMULET, to(214, 632), 60, &["draynor"]),
        DRAGONSTONE_AMULET_AL_KHARID => rub(Charge::DRAGONSTONE_AMULET, to(72, 696), 60, &["al kharid"]),

        /// Trips on 2 in 255 uses, for 1 damage, and leaves the player where they stood.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/misc/AgilityCape.java#L39>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/plugins/RuneScript.java#L173>.
        AGILITY_CAPE_YANILLE_AGILITY_DUNGEON => only_in(
            item(item_id::AGILITY_CAPE),
            operate(
                item_id::AGILITY_CAPE,
                to(591, 765),
                60,
                0,
                &[
                    when(Prereq::fact(SpellTransport::not_holding_ana())),
                    can_kill_at(1),
                    note("soft roll: trips 2/255 of uses (ifrandom(2)) for 1 damage and stays put"),
                ],
            ),
        ),
        /// The server destroys a carried plague sample rather than refusing; the gate keeps the sample.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/misc/CraftingCape.java#L39>.
        CRAFTING_CAPE_CRAFTING_GUILD => only_in(
            item(item_id::CRAFTING_CAPE),
            operate(
                item_id::CRAFTING_CAPE,
                to(347, 599),
                60,
                0,
                &[when(Prereq::all(&[
                    Prereq::fact(SpellTransport::not_holding_ana()),
                    Prereq::fact(SpellTransport::not_carrying_plague_sample()),
                ]))],
            ),
        ),
        /// Each use spends one of up to 10 sharks stored in the cape. The server destroys a carried plague sample,
        /// and Karamja rum when used in Karamja, rather than refusing; the gate keeps both.
        ///
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/misc/FishingCape.java#L65>.
        /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/misc/FishingCape.java#L54>.
        FISHING_CAPE_FISHING_GUILD => only_in(
            item(item_id::FISHING_CAPE),
            operate(
                item_id::FISHING_CAPE,
                to(586, 522),
                60,
                0,
                &[when(Prereq::all(&[
                    Prereq::fact(SpellTransport::not_holding_ana()),
                    Prereq::fact(SpellTransport::not_carrying_plague_sample()),
                    Prereq::fact(SpellTransport::not_carrying_karamja_rum()),
                    Prereq::fact(Fact::cache_bool(ItemTeleports::FISHING_CAPE_EMPTY, false)),
                ]))],
            ),
        ),
    }
}

impl ItemTeleports {
    /// The cache key that is `true` once the fishing cape is known to hold no sharks. Unset counts as usable: the
    /// server fills a cape it has no count for on its first use.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/misc/FishingCape.java#L47>.
    pub const FISHING_CAPE_EMPTY: &'static str = "fishing.capeEmpty";
}

pub fn prohibit_all(policy: &NavPolicy) -> NavPolicy {
    let mut out = policy.clone();
    for t in ItemTeleports::VALUES {
        out = out.prohibit(t);
    }
    out
}

pub fn all_prohibited(policy: &NavPolicy) -> bool {
    for t in ItemTeleports::VALUES {
        if policy.cost_overrides.get(&t.key()) != Some(&NavPolicy::PROHIBITIVE) {
            return false;
        }
    }
    true
}

/// Returns `policy` without any cost override on an item teleport, whatever its value.
pub fn without_prohibits(policy: &NavPolicy) -> NavPolicy {
    let mut kept: HashMap<String, i32> = policy.cost_overrides.clone();
    for t in ItemTeleports::VALUES {
        kept.remove(&t.key());
    }
    NavPolicy::of(
        Some(policy.danger),
        policy.teleport_spells,
        policy.teleport_jewellery,
        Some(kept),
        policy.assume_all_eligible,
        policy.avoid_skulled,
        Some(policy.berth.clone()),
    )
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for t in ItemTeleports::VALUES {
        out.extend(t.expand(env));
    }
    out
}
