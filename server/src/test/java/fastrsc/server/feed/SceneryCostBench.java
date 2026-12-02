package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.WorldObject;
import fastrsc.world.spawn.SceneryLoc;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * What the world feed's scenery costs the game thread on the Uranium world: each tick a number of places changed (a
 * booted scenery replaced by a stump, or a stump grown back into its scenery), measured as the changes' own time with
 * the journal on against off, and the sample's time (its begin and end, no players or NPCs) against a sample with no
 * change; and the feed thread's diff and frame. Loads of 0, 20, 200 and 2,000 places a tick. Prints a table; tagged
 * {@code soak}, so it runs only in {@code soakTest}. Needs {@code -Dfastrsc.dataRoot}.
 */
@Tag("soak")
class SceneryCostBench {

    private static final int WARM = 500;
    private static final int TICKS = 1_000;
    private static final int STUMP = 4;

    @Test
    void costPerTick() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        List<SceneryLoc> places = new ArrayList<>();
        for (SceneryLoc o : world.image.spawns().scenery()) {
            WorldObject w = o.type() == 0 ? world.sceneryChanges.sceneryAt(o.x(), o.y()) : null;
            if (w != null && w.loc == o && o.id() != STUMP) {
                places.add(o);
            }
        }
        // The changes timed with the journal off are made at places of their own, which the feed then never reads.
        List<SceneryLoc> unwatched = places.subList(0, places.size() / 2);
        List<SceneryLoc> watched = places.subList(places.size() / 2, places.size());
        StringBuilder out = new StringBuilder(String.format("scenery cost: %d booted scenery places to change; %d ticks after %d%n",
                places.size(), TICKS, WARM));
        out.append(String.format("%-12s %14s %14s %14s %14s %12s %10s%n", "places/tick", "changes µs", "+journal µs", "sample µs",
                "feed thr µs", "frame B", "differ"));
        for (int load : new int[] {0, 20, 200, 2_000}) {
            WorldFeed feed = new WorldFeed(new WorldFeed.Identity(1, "authentic", "1", 1), line -> {});
            FeedRecorder recorder = feed.recorder(world);
            WorldFeed.Reader reader = feed.subscribe(4, true, FeedWire.FORMAT);
            List<WorldObject> journal = world.sceneryChanges.journal;
            Random r = new Random(load);
            long[] sum = new long[5];
            int differ = 0;
            for (int t = 0; t < WARM + TICKS; t++) {
                boolean measured = t >= WARM;
                world.sceneryChanges.journal = null;
                long c0 = System.nanoTime();
                change(world, unwatched, r, load);
                long c1 = System.nanoTime();
                world.sceneryChanges.journal = journal;
                long j0 = System.nanoTime();
                change(world, watched, r, load);
                long j1 = System.nanoTime();
                long s0 = System.nanoTime();
                assertTrue(recorder.begin(t));
                recorder.end();
                long s1 = System.nanoTime();
                long f0 = System.nanoTime();
                assertTrue(feed.step());
                long f1 = System.nanoTime();
                long bytes = 0;
                for (byte[] f; (f = reader.frames.poll()) != null; ) {
                    bytes += f.length;
                }
                if (measured) {
                    sum[0] += c1 - c0;
                    sum[1] += j1 - j0;
                    sum[2] += s1 - s0;
                    sum[3] += f1 - f0;
                    sum[4] += bytes;
                }
            }
            differ = feed.heldForTest().get(3).length;
            out.append(String.format("%-12d %14.1f %14.1f %14.1f %14.1f %12d %10d%n", load, sum[0] / 1e3 / TICKS, sum[1] / 1e3 / TICKS,
                    sum[2] / 1e3 / TICKS, sum[3] / 1e3 / TICKS, sum[4] / TICKS, differ));
            feed.unsubscribe(reader);
            feed.close();
            restore(world, places);
        }
        System.out.print(out);
    }

    /** {@code n} places, each to a stump when it stands as booted, else back to what it booted with. */
    private static void change(GameWorld world, List<SceneryLoc> places, Random r, int n) {
        for (int i = 0; i < n; i++) {
            SceneryLoc o = places.get(r.nextInt(places.size()));
            WorldObject now = world.sceneryChanges.sceneryAt(o.x(), o.y());
            if (now != null && now.id() == o.id()) {
                world.sceneryChanges.register(new SceneryLoc(STUMP, o.x(), o.y(), o.direction(), 0));
            } else {
                world.sceneryChanges.register(o);
            }
        }
    }

    private static void restore(GameWorld world, List<SceneryLoc> places) {
        for (SceneryLoc o : places) {
            WorldObject now = world.sceneryChanges.sceneryAt(o.x(), o.y());
            if (now == null || now.id() != o.id()) {
                world.sceneryChanges.register(o);
            }
        }
    }
}
