package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Player;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.Test;

/**
 * The lookups of one object in view against the first match in {@link ViewUpdater#objectsInView}'s list, on Uranium's
 * populated world, from viewers scattered over its busy middle: by id and tile, and on a tile not a boundary. Runs only
 * with {@code -Dfastrsc.dataRoot}.
 */
class ObjectInViewTest {

    @Test
    void each_lookup_is_the_first_match_in_the_list() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        Player p = TestWorld.player(world, "Viewer", 0, 120, 648);
        Random r = new Random(9);
        int found = 0;
        for (int step = 0; step < 400; step++) {
            p.x = 50 + r.nextInt(400);
            p.y = 420 + r.nextInt(400);
            List<WorldObject> all = ViewUpdater.objectsInView(world, p);
            for (int q = 0; q < 60; q++) {
                int id;
                int x;
                int y;
                if (!all.isEmpty() && r.nextBoolean()) {
                    WorldObject o = all.get(r.nextInt(all.size()));
                    id = r.nextInt(4) == 0 ? o.id() + 1 : o.id();
                    x = o.x();
                    y = o.y();
                } else {
                    id = r.nextInt(1200);
                    x = p.x - 40 + r.nextInt(80);
                    y = p.y - 40 + r.nextInt(80);
                }
                WorldObject byId = null;
                WorldObject notBoundary = null;
                for (WorldObject o : all) {
                    if (byId == null && o.id() == id && o.x() == x && o.y() == y) {
                        byId = o;
                    }
                    if (notBoundary == null && o.x() == x && o.y() == y && o.type() != 1) {
                        notBoundary = o;
                    }
                }
                assertSame(byId, ViewUpdater.objectOfIdInView(world, p, id, x, y), id + " at " + x + "," + y + " from " + p.x + "," + p.y);
                assertSame(notBoundary, ViewUpdater.objectInView(world, p, x, y, false, 0), x + "," + y + " from " + p.x + "," + p.y);
                if (byId != null) {
                    found++;
                }
            }
        }
        assertTrue(found > 1_000, "lookups that found an object: " + found);
    }
}
