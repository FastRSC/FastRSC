//! `WorldGateTest`.

use fastrsc_game_data::data::item_id;
use fastrsc_game_data::world_profile::Feature;
use fastrsc_nav::transports::npc_routes::NpcRoutes;
use fastrsc_nav::transports::spec::object_teleport;
use fastrsc_nav::transports::spec::rows::{by_world, only_in};
use fastrsc_nav::transports::spec::transport_def::TransportDef;
use fastrsc_nav::transports::spec::transport_spec::Spec;
use fastrsc_nav::transports::spec::world_gate::{feature, item, location_data, rule};

use crate::real_defs;

// Two mechanics that expand on every world: only a gate keeps them off one.
fn talk() -> Spec {
    NpcRoutes::GLIDER_TO_VARROCK.spec()
}

fn object() -> Spec {
    object_teleport::object(349, 180, 129, 621, 596, 30)
}

#[test]
fn a_feature_gate_declares_only_with_the_switch_on() {
    let uranium = real_defs::server_data();
    let coleslaw = real_defs::server_data_of(real_defs::COLESLAW);
    for spec in [talk(), object()] {
        assert!(!spec.expand(uranium, "X").is_empty(), "ungated, the row is on Uranium: {spec:?}");
        let gated = only_in(feature(Feature::CustomLandscape), spec.clone());
        assert!(gated.expand(uranium, "X").is_empty(), "gated off Uranium: {spec:?}");
        assert_eq!(spec.expand(coleslaw, "X").len(), gated.expand(coleslaw, "X").len(), "and on Coleslaw: {spec:?}");
    }
}

#[test]
fn a_rule_gate_splits_the_worlds() {
    let uranium = real_defs::server_data();
    let coleslaw = real_defs::server_data_of(real_defs::COLESLAW);
    let open = rule(|rules| rules.post_quest_regions_open);
    assert!(only_in(open.clone(), talk()).expand(uranium, "X").is_empty(), "Uranium locks post-quest regions");
    assert!(!only_in(open, talk()).expand(coleslaw, "X").is_empty(), "Coleslaw keeps them open");
}

#[test]
fn an_item_gate_follows_the_worlds_item_ceiling() {
    let uranium = real_defs::server_data();
    let coleslaw = real_defs::server_data_of(real_defs::COLESLAW);
    let cape = item_id::CRAFTING_CAPE;
    assert!(!item(cape).admits(uranium.world()), "Uranium's restrict_item_id 1289 keeps capes out");
    assert!(item(cape).admits(coleslaw.world()), "Coleslaw has no ceiling");
    assert!(item(item_id::COINS).admits(uranium.world()), "an authentic item is on Uranium");
}

#[test]
fn a_location_data_gate_follows_the_worlds_locs_set() {
    let uranium = real_defs::server_data();
    let coleslaw = real_defs::server_data_of(real_defs::COLESLAW);
    assert!(!location_data(2).admits(uranium.world()), "Uranium loads location_data 1");
    assert!(location_data(2).admits(coleslaw.world()), "Coleslaw loads the *Other locs too");
}

#[test]
fn a_world_picked_row_is_one_of_its_two_declarations_on_each_world() {
    let uranium = real_defs::server_data();
    let coleslaw = real_defs::server_data_of(real_defs::COLESLAW);
    let picked = by_world(location_data(2), talk(), object());
    assert_eq!(
        object().expand(uranium, "X")[0].entries(),
        picked.expand(uranium, "X")[0].entries(),
        "elsewhere: the second"
    );
    assert_eq!(
        talk().expand(coleslaw, "X")[0].entries(),
        picked.expand(coleslaw, "X")[0].entries(),
        "where admitted: the first"
    );
}
