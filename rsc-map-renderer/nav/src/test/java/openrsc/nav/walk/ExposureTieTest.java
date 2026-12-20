package openrsc.nav.walk;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.HashSet;
import java.util.List;
import java.util.Set;
import openrsc.gamedata.geometry.Point;
import openrsc.gamedata.geometry.Rect;
import openrsc.gamedata.world.CollisionMap;
import openrsc.nav.Planner;
import openrsc.nav.RealDefs;
import org.junit.jupiter.api.Test;

class ExposureTieTest {

    // From FORK, two equally short ways lead round the trees to WEB.
    private static final Point FORK = Point.of(137, 139);
    private static final Rect WEB = Rect.of(Point.of(176, 106), Point.of(176, 106));

    @Test
    void ofTwoEqualWaysTheOneOntoFewerExposedTilesWinsOverMomentum() {
        CollisionMap map = RealDefs.serverData().collisionMap();
        WindowSearch search = new WindowSearch(map);
        StepView plain = StepView.ofMap(map, Planner.DangerCharge.NONE);
        WindowSearch.Momentum headingEast = new WindowSearch.Momentum(1, 0);

        List<Point> east = search.run(plain, FORK, WEB, null, null, true, headingEast);
        assertNotNull(east);
        assertTrue(east.get(1).x() > FORK.x(), "the premise: heading east, the tie goes east");
        List<Point> west = search.run(plain, FORK, WEB, null, null, true, new WindowSearch.Momentum(-1, 0));
        assertNotNull(west);
        // Aggressors reach two tiles either side of the east way, and nowhere on the west one.
        Set<Point> westTiles = new HashSet<>(west);
        Set<Point> reached = new HashSet<>();
        for (Point p : east.subList(1, east.size() - 1)) {
            for (int dy = -2; dy <= 2; dy++) {
                for (int dx = -2; dx <= 2; dx++) {
                    Point q = Point.of(p.x() + dx, p.y() + dy);
                    if (!westTiles.contains(q)) {
                        reached.add(q);
                    }
                }
            }
        }
        Planner.Exposure aggressorsEast = new Planner.Exposure() {
            @Override
            public boolean at(int x, int y) {
                return reached.contains(Point.of(x, y));
            }

            @Override
            public boolean anyIn(Rect box) {
                return true;
            }
        };

        List<Point> away =
                search.run(StepView.exposedTo(plain, aggressorsEast), FORK, WEB, null, null, true, headingEast);
        assertNotNull(away);
        assertEquals(east.size(), away.size(), "no step dearer for the exposure");
        assertTrue(away.get(1).x() < FORK.x(), "the walk turns from the exposed way: " + away.subList(0, 4));
        assertTrue(away.stream().noneMatch(p -> aggressorsEast.at(p.x(), p.y())), "and steps onto none of it");
    }

    @Test
    void aViewExposedNowhereIsTheViewItself() {
        StepView plain = StepView.ofMap(RealDefs.serverData().collisionMap(), Planner.DangerCharge.NONE);
        assertSame(plain, StepView.exposedTo(plain, Planner.Exposure.NONE));
    }
}
