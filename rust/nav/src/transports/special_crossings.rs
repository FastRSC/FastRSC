//! `openrsc.nav.transports.SpecialCrossings`.

use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world_profile::Feature;

use crate::registry_enum;
use crate::transport::Transport;
use crate::transports::al_kharid_gate_transport::AlKharidGateTransport;
use crate::transports::banana_plantation_transport::BananaPlantationTransport;
use crate::transports::ernest_basement_maze_transport;
use crate::transports::keep_le_faye_ship_transport::KeepLeFayeShipTransport;
use crate::transports::nightshade_pickup_transport::{self, NightshadePickupTransport};
use crate::transports::scot_ruth_tunnel_transport;
use crate::transports::shantay_pass_return_transport::ShantayPassReturnTransport;
use crate::transports::shantay_pass_transport;
use crate::transports::spec::bespoke::bespoke;
use crate::transports::spec::rows::only_in;
use crate::transports::spec::transport_def::{Registry, TransportDef};
use crate::transports::spec::world_gate::{feature, rule};
use crate::transports::spell_loc_transport::SpellLocTransport;
use crate::transports::spell_transport::RuneCost;

registry_enum! {
    /// Crossings built by a transport class of their own rather than from a shared spec.
    pub enum SpecialCrossings: Registry::SpecialCrossings {
        AL_KHARID_BORDER => bespoke(|_env, id| {
            vec![
                Box::new(AlKharidGateTransport::toll_westward().with_placement(id)) as Box<dyn Transport>,
                Box::new(AlKharidGateTransport::toll_eastward().with_placement(id)),
                Box::new(AlKharidGateTransport::free_westward().with_placement(id)),
                Box::new(AlKharidGateTransport::free_eastward().with_placement(id)),
            ]
        }),
        SHANTAY_PASS_INTO_DESERT => bespoke(shantay_pass_transport::for_world),
        SHANTAY_PASS_TO_AL_KHARID => bespoke(|_env, id| {
            vec![Box::new(ShantayPassReturnTransport::new().with_placement(id)) as Box<dyn Transport>]
        }),

        BANANA_ESCAPE_TO_PORT_SARIM => bespoke(|_env, id| {
            vec![Box::new(BananaPlantationTransport::new(269, 648).with_placement(id)) as Box<dyn Transport>]
        }),
        BANANA_ESCAPE_TO_ARDOUGNE => bespoke(|_env, id| {
            vec![Box::new(BananaPlantationTransport::new(538, 617).with_placement(id)) as Box<dyn Transport>]
        }),

        // The guard takes a nightshade after the quest only where locked post-quest regions stay open.
        NIGHTSHADE_PICKUP_NORTH_CAVE => only_in(
            rule(|rules| rules.post_quest_regions_open),
            bespoke(|_env, id| {
                vec![Box::new(
                    NightshadePickupTransport::new(
                        nightshade_pickup_transport::NORTH_SPAWN,
                        nightshade_pickup_transport::NORTH_COST,
                    )
                    .with_placement(id),
                ) as Box<dyn Transport>]
            }),
        ),
        NIGHTSHADE_PICKUP_SOUTH_CAVE => only_in(
            rule(|rules| rules.post_quest_regions_open),
            bespoke(|_env, id| {
                vec![Box::new(
                    NightshadePickupTransport::new(
                        nightshade_pickup_transport::SOUTH_SPAWN,
                        nightshade_pickup_transport::SOUTH_COST,
                    )
                    .with_placement(id),
                ) as Box<dyn Transport>]
            }),
        ),

        // Any charge-orb spell cast on the gate moves the player to (474,3714), from either side.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestDarkMetalGate.java#L97
        LEGENDS_DARK_METAL_GATE_CHARGE_ORB_S_RETURN => bespoke(|_env, id| {
            vec![Box::new(
                SpellLocTransport::new(
                    29,
                    56,
                    RuneCost::new(&[611, 1, 32, 30, 46, 3]),
                    1165,
                    474,
                    3719,
                    474,
                    3719,
                    474,
                    3714,
                    220,
                )
                .with_placement(id),
            ) as Box<dyn Transport>]
        }),

        ARHEIN_STOW_AWAY_SHIP_CATHERBY_DOCK_KEEP_LE_FAYE => bespoke(|_env, id| {
            vec![Box::new(KeepLeFayeShipTransport::new().with_placement(id)) as Box<dyn Transport>]
        }),

        SCOT_RUTH_TUNNEL_BUY => only_in(feature(Feature::CustomQuests), bespoke(scot_ruth_tunnel_transport::for_world)),

        ERNEST_BASEMENT_MAZE => bespoke(ernest_basement_maze_transport::for_world),
    }
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for c in SpecialCrossings::VALUES {
        out.extend(c.expand(env));
    }
    out
}
