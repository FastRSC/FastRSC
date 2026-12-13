package openrsc.nav.engine;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.HashSet;
import java.util.Set;
import openrsc.nav.RealDefs;
import org.junit.jupiter.api.Test;

class BlockedLandingEscapeTest {

    /**
     * The blocked landing (301, 111): the server steps a body on it to (302, 112) in one tick, both sides open, but to
     * (302, 110) only through (302, 111), as the side (301, 110) is shut.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/Path.java#L102">Path.addStep</a>
     */
    @Test
    void aBlockedLandingStepsOffDiagonallyOnlyWhereBothSidesLeadOn() {
        Engine engine = (Engine) RealDefs.pathfinder().nav();
        ClusterGraph g = engine.graph();
        assertTrue(engine.map.fullyBlocked(301, 111));
        Set<String> off = new HashSet<>();
        for (int n = 0; n < g.totalNodes(); n++) {
            if (g.nodeX(n) == 301 && g.nodeY(n) == 111) {
                for (int m : g.outBoundary(n)) {
                    off.add(g.nodeX(m) + "," + g.nodeY(m));
                }
            }
        }
        assertTrue(off.contains("302,112"), "the diagonal both sides lead on to: " + off);
        assertTrue(off.contains("302,111"), "the open cardinal: " + off);
        assertFalse(off.contains("302,110"), "the diagonal past a shut side: " + off);
    }
}
