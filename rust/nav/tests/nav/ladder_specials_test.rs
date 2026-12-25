//! `LadderSpecialsTest`.

use crate::real_defs;

#[test]
fn the_black_holes_random_landing_walks_nowhere() {
    // The server lands the player on a random tile of this 5x5, and the one declared landing stands for all of them
    // only while none walks anywhere:
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L230
    for env in [real_defs::server_data(), real_defs::server_data_of(real_defs::COLESLAW)] {
        let map = env.collision_map();
        for dx in -2..=2 {
            for dz in -2..=2 {
                assert_eq!(
                    0,
                    map.component_id(305 + dx, 3300 + dz),
                    "{} ({},{})",
                    env.world().name(),
                    305 + dx,
                    3300 + dz
                );
            }
        }
    }
}
