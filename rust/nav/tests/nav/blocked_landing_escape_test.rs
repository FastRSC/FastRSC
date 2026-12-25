//! `BlockedLandingEscapeTest`.

use std::collections::HashSet;

use crate::real_defs;

/// The blocked landing (301, 111): the server steps a body on it to (302, 112) in one tick, both sides open, but to
/// (302, 110) only through (302, 111), as the side (301, 110) is shut.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/Path.java#L102>.
#[test]
fn a_blocked_landing_steps_off_diagonally_only_where_both_sides_lead_on() {
    let engine = real_defs::pathfinder().nav();
    let g = engine.graph();
    assert!(real_defs::collision_map().fully_blocked(301, 111));
    let mut off = HashSet::new();
    for n in 0..g.total_nodes() {
        if g.node_x(n) == 301 && g.node_y(n) == 111 {
            for &m in g.out_boundary(n) {
                off.insert(format!("{},{}", g.node_x(m), g.node_y(m)));
            }
        }
    }
    assert!(off.contains("302,112"), "the diagonal both sides lead on to: {off:?}");
    assert!(off.contains("302,111"), "the open cardinal: {off:?}");
    assert!(!off.contains("302,110"), "the diagonal past a shut side: {off:?}");
}
