package openrsc.nav.walk;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import java.util.List;
import openrsc.gamedata.geometry.Point;
import openrsc.gamedata.geometry.Rect;
import openrsc.gamedata.world.CollisionMap;
import openrsc.nav.Planner;
import openrsc.nav.RealDefs;
import org.junit.jupiter.api.Test;

class WindowSearchReuseTest {

    @Test
    void aSearchRunAfterOthersWalksAsAFreshOne() {
        CollisionMap map = RealDefs.serverData().collisionMap();
        StepView plain = StepView.ofMap(map, Planner.DangerCharge.NONE);
        WindowSearch reused = new WindowSearch(map);
        List<Point[]> walks = List.of(
                new Point[] {Point.of(137, 139), Point.of(176, 106)},
                new Point[] {Point.of(122, 648), Point.of(130, 640)},
                new Point[] {Point.of(122, 648), Point.of(160, 620)},
                new Point[] {Point.of(137, 139), Point.of(140, 141)},
                new Point[] {Point.of(216, 450), Point.of(225, 440)},
                new Point[] {Point.of(122, 648), Point.of(130, 640)});
        for (int round = 0; round < 2; round++) {
            for (Point[] w : walks) {
                Rect target = Rect.of(w[1], w[1]);
                List<Point> fresh =
                        new WindowSearch(map).run(plain, w[0], target, null, null, true, WindowSearch.Momentum.NONE);
                List<Point> again = reused.run(plain, w[0], target, null, null, true, WindowSearch.Momentum.NONE);
                assertNotNull(fresh, w[0] + " to " + w[1]);
                assertEquals(fresh, again, w[0] + " to " + w[1]);
            }
        }
    }
}
