package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.WorldObject;
import fastrsc.server.npc.NpcAi;
import fastrsc.world.spawn.SceneryLoc;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.Predicate;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * The world feed's scenery: the {@code objects} and {@code walls} classes, each a place whose object differs from the
 * world's boot, keyed by {@link WorldFeed#objectKey}: a fire lit and burnt out, a door opened and closed, a tree cut to
 * a stump or a rock mined and grown back, each in and out of the wilderness, the flags column marking the wilderness's for the map
 * service's public view to leave out; a full snapshot of the places that differ; a reader of format 6 sent none of it.
 * Each sample is read back from the JSON lines and from the binary frames of format 7, which must agree. Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class WorldFeedSceneryTest {

    private static final int FIRE = 97;
    private static final int STUMP = 4;
    /** A rock mined out (MiningDef's respawn object, Rock 98). */
    private static final int EMPTY_ROCK = 98;
    private static final int DOOR = 2;
    private static final int DOORFRAME = 1;

    private GameWorld world;
    private WorldFeed feed;
    private FeedRecorder recorder;
    private WorldFeed.Reader json;
    private WorldFeed.Reader binary;
    private WorldFeed.Reader six;
    private final FeedJson.Model jsonModel = new FeedJson.Model();
    private final FeedBinary binaryModel = new FeedBinary();
    private final FeedBinary sixModel = new FeedBinary();
    private long tick;

    @BeforeEach
    void boot() throws Exception {
        world = TestWorld.of("uranium.conf");
        world.populate();
        feed = new WorldFeed(new WorldFeed.Identity(1, "authentic", "1", 1), line -> {});
        recorder = feed.recorder(world);
        json = feed.subscribe(64);
        binary = feed.subscribe(64, true, FeedWire.FORMAT);
        six = feed.subscribe(64, true, FeedWire.FORMAT_CHAT);
        sample();
    }

    /** One sampled tick's cleanup, its frames read back by each reader; the JSON and the binary must agree. */
    private void sample() {
        assertTrue(recorder.begin(tick));
        recorder.end();
        tick++;
        world.advanceTick();
        assertTrue(feed.step(), "a sample handed over");
        for (byte[] f; (f = json.frames.poll()) != null; ) {
            jsonModel.apply(FeedJson.frame(f));
        }
        for (byte[] f; (f = binary.frames.poll()) != null; ) {
            binaryModel.apply(f);
            frames++;
        }
        for (byte[] f; (f = six.frames.poll()) != null; ) {
            sixModel.apply(f);
        }
        assertEquals(jsonModel.classes, binaryModel.classes, "the binary frames leave the world the JSON ones do, tick " + tick);
        assertEquals(0, sixModel.sceneryFrames, "a reader of format 6 is sent no scenery");
        assertEquals(frames, binaryModel.sceneryFrames, "every tick frame of format 7 carries it");
        List<int[]> held = feed.heldForTest();
        assertEquals(binaryModel.classes.get("objects").keySet().stream().sorted().toList(),
                java.util.Arrays.stream(held.get(3)).mapToObj(k -> (long) k).toList());
        assertEquals(binaryModel.classes.get("walls").keySet().stream().sorted().toList(),
                java.util.Arrays.stream(held.get(4)).mapToObj(k -> (long) k).toList());
    }

    /** The frames the reader of format 7 was sent. */
    private int frames;

    private Map<Long, List<Object>> objects() {
        return jsonModel.rows("objects");
    }

    private Map<Long, List<Object>> walls() {
        return jsonModel.rows("walls");
    }

    /** A row as the feed sends it: key, id, x, z, name, dir, then the flags column, trailing nulls cut. */
    private static List<Object> row(int id, int x, int y, String name, int dir) {
        List<Object> r = new ArrayList<>(java.util.Arrays.asList(new Object[WorldFeed.WIDTH]));
        r.set(WorldFeed.KEY, (long) WorldFeed.objectKey(x, y, dir));
        r.set(WorldFeed.ID, (long) id);
        r.set(WorldFeed.X, (long) x);
        r.set(WorldFeed.Z, (long) y);
        r.set(WorldFeed.NAME, name);
        r.set(WorldFeed.DIR, (long) dir);
        r.set(WorldFeed.FLAGS, NpcAi.inWilderness(x, y) ? (long) WorldFeed.WILDERNESS : null);
        while (r.getLast() == null) {
            r.removeLast();
        }
        return r;
    }

    /** The first spawn of {@code type} and one of {@code ids} in the wilderness or out of it, standing at its place. */
    private SceneryLoc spawn(int type, int[] ids, boolean wild) {
        for (int id : ids) {
            java.util.Optional<SceneryLoc> o = spawn(type, id, wild);
            if (o.isPresent()) {
                return o.get();
            }
        }
        throw new AssertionError("no spawn of " + java.util.Arrays.toString(ids) + ", wild " + wild);
    }

    private java.util.Optional<SceneryLoc> spawn(int type, int id, boolean wild) {
        Predicate<SceneryLoc> fits = o -> o.type() == type && o.id() == id && NpcAi.inWilderness(o.x(), o.y()) == wild
                && o.y() < 944 && (type == 0 ? world.sceneryChanges.sceneryAt(o.x(), o.y())
                        : world.sceneryChanges.boundaryAt(o.x(), o.y(), o.direction())).id() == id;
        return world.image.spawns().scenery().stream().filter(fits).findFirst();
    }

    /** The scenery whose first command is {@code command}, by id: the trees chopped, the rocks mined. */
    private int[] withCommand(String command) {
        return java.util.stream.IntStream.range(0, 4000).filter(id -> {
            var d = world.image.definitions().scenery(id);
            return d != null && command.equalsIgnoreCase(d.command1());
        }).toArray();
    }

    /** A tile on the ground floor with no object, in the wilderness or out of it. */
    private int[] emptyTile(boolean wild) {
        int y = wild ? 300 : 650;
        for (int x = wild ? 220 : 120; ; x++) {
            if (world.sceneryChanges.at(x, y) == null && NpcAi.inWilderness(x, y) == wild) {
                return new int[] {x, y};
            }
        }
    }

    private String sceneryName(int id) {
        return world.image.definitions().scenery(id).name();
    }

    private String boundaryName(int id) {
        return world.image.definitions().boundary(id).name();
    }

    @Test
    void aFireLitShowsAndBurntOutGoes() {
        for (boolean wild : new boolean[] {false, true}) {
            int[] at = emptyTile(wild);
            WorldObject fire = world.sceneryChanges.register(new SceneryLoc(FIRE, at[0], at[1], 0, 0));
            sample();
            List<Object> lit = row(FIRE, at[0], at[1], sceneryName(FIRE), 0);
            assertEquals(Map.of(lit.getFirst(), lit), objects(), "the fire, wild " + wild);
            assertEquals(wild, lit.size() > WorldFeed.FLAGS, "marked in the wilderness for the public view to leave out");
            world.sceneryChanges.unregister(fire);
            sample();
            assertTrue(objects().isEmpty(), "burnt out, the place is as it booted");
        }
    }

    @Test
    void aDoorOpenedShowsItsFrameAndClosedGoesBack() {
        for (boolean wild : new boolean[] {false, true}) {
            SceneryLoc door = spawn(1, new int[] {DOOR}, wild);
            WorldObject closed = world.sceneryChanges.boundaryAt(door.x(), door.y(), door.direction());
            world.sceneryChanges.unregister(closed);
            WorldObject open = world.sceneryChanges.register(new SceneryLoc(DOORFRAME, door.x(), door.y(), door.direction(), 1));
            sample();
            List<Object> frame = row(DOORFRAME, door.x(), door.y(), boundaryName(DOORFRAME), door.direction());
            assertEquals(Map.of(frame.getFirst(), frame), walls(), "the open door, wild " + wild);
            assertTrue(objects().isEmpty());
            world.sceneryChanges.unregister(open);
            world.sceneryChanges.register(new SceneryLoc(DOOR, door.x(), door.y(), door.direction(), 1));
            sample();
            assertTrue(walls().isEmpty(), "closed again, as it booted");
        }
    }

    /**
     * Out of the wilderness a tree cut to a stump and grown back; in it, where no tree is chopped, a rock mined to the
     * empty rock and grown back.
     */
    @Test
    void aTreeCutOrARockMinedShowsWhatIsLeftAndGrownBackGoes() {
        for (boolean wild : new boolean[] {false, true}) {
            SceneryLoc full = spawn(0, wild ? withCommand("mine") : withCommand("chop"), wild);
            int left = wild ? EMPTY_ROCK : STUMP;
            world.sceneryChanges.unregister(world.sceneryChanges.sceneryAt(full.x(), full.y()));
            world.sceneryChanges.register(new SceneryLoc(left, full.x(), full.y(), full.direction(), 0));
            sample();
            List<Object> row = row(left, full.x(), full.y(), sceneryName(left), full.direction());
            assertEquals(Map.of(row.getFirst(), row), objects(), "what is left, wild " + wild);
            world.sceneryChanges.register(new SceneryLoc(full.id(), full.x(), full.y(), full.direction(), 0));
            sample();
            assertTrue(objects().isEmpty(), "grown back, as it booted");
        }
    }

    @Test
    void anObjectGoneOrFacingAnotherWayLeavesTheBootedOneGoneAtItsKey() {
        SceneryLoc tree = spawn(0, withCommand("chop"), false);
        WorldObject t = world.sceneryChanges.sceneryAt(tree.x(), tree.y());
        world.sceneryChanges.unregister(t);
        sample();
        List<Object> gone = row(-1, tree.x(), tree.y(), null, tree.direction());
        assertEquals(Map.of(gone.getFirst(), gone), objects(), "the booted tree gone");
        int other = (tree.direction() + 2) & 7;
        world.sceneryChanges.register(new SceneryLoc(STUMP, tree.x(), tree.y(), other, 0));
        sample();
        List<Object> stump = row(STUMP, tree.x(), tree.y(), sceneryName(STUMP), other);
        assertEquals(Map.of(gone.getFirst(), gone, stump.getFirst(), stump), objects(), "the stump, and the tree gone from its key");
        world.sceneryChanges.register(new SceneryLoc(tree.id(), tree.x(), tree.y(), tree.direction(), 0));
        sample();
        assertTrue(objects().isEmpty());
    }

    @Test
    void changesBetweenSamplesAreTheLastStateOnceAndAFullSnapshotHoldsWhatDiffers() {
        int[] a = emptyTile(false);
        WorldObject fire = world.sceneryChanges.register(new SceneryLoc(FIRE, a[0], a[1], 0, 0));
        world.sceneryChanges.unregister(fire);
        int[] b = emptyTile(true);
        world.sceneryChanges.register(new SceneryLoc(FIRE, b[0], b[1], 0, 0));
        sample();
        List<Object> wildFire = row(FIRE, b[0], b[1], sceneryName(FIRE), 0);
        assertEquals(Map.of(wildFire.getFirst(), wildFire), objects(), "the fire lit and out between samples is never sent");

        WorldFeed.Reader late = feed.subscribe(64, true, FeedWire.FORMAT);
        FeedBinary lateModel = new FeedBinary();
        sample();
        for (byte[] f; (f = late.frames.poll()) != null; ) {
            lateModel.apply(f);
        }
        assertEquals(1, lateModel.fulls);
        assertEquals(binaryModel.classes, lateModel.classes, "a full snapshot holds the places that differ");
    }

    @Test
    void aSampleDroppedLeavesTheNextFullWithTheChangesMadeMeanwhile() {
        int[] a = emptyTile(false);
        world.sceneryChanges.register(new SceneryLoc(FIRE, a[0], a[1], 0, 0));
        // Every sample held by the game thread's side: the feed's thread is behind.
        List<FeedTick> held = new ArrayList<>();
        for (FeedTick t; (t = feed.take()) != null; ) {
            held.add(t);
        }
        assertFalse(recorder.begin(tick++));
        SceneryLoc door = spawn(1, new int[] {DOOR}, false);
        world.sceneryChanges.unregister(world.sceneryChanges.boundaryAt(door.x(), door.y(), door.direction()));
        assertFalse(recorder.begin(tick++));
        assertTrue(world.sceneryChanges.journal.isEmpty(), "a dropped sample notes the journal at once");
        held.forEach(feed::back);
        sample();
        assertEquals(1, objects().size());
        List<Object> gone = row(-1, door.x(), door.y(), null, door.direction());
        assertEquals(Map.of(gone.getFirst(), gone), walls(), "the door taken away while no sample was free");
    }

    @Test
    void aTreeRemovedThenAStumpFacingTheSameWayIsANewRowAtTheKey() {
        SceneryLoc tree = spawn(0, withCommand("chop"), false);
        world.sceneryChanges.unregister(world.sceneryChanges.sceneryAt(tree.x(), tree.y()));
        sample();
        long key = WorldFeed.objectKey(tree.x(), tree.y(), tree.direction());
        assertEquals(-1L, objects().get(key).get(WorldFeed.ID));
        world.sceneryChanges.register(new SceneryLoc(STUMP, tree.x(), tree.y(), tree.direction(), 0));
        sample();
        List<Object> stump = row(STUMP, tree.x(), tree.y(), sceneryName(STUMP), tree.direction());
        assertEquals(Map.of(key, stump), objects(), "the removal replaced at its key by the stump");
    }

    @Test
    void aPlaceBackAsItBootedWhileNoSampleWasFreeIsGoneFromTheFullOne() {
        int[] a = emptyTile(false);
        WorldObject fire = world.sceneryChanges.register(new SceneryLoc(FIRE, a[0], a[1], 0, 0));
        sample();
        assertEquals(1, objects().size());
        List<FeedTick> held = new ArrayList<>();
        for (FeedTick t; (t = feed.take()) != null; ) {
            held.add(t);
        }
        world.sceneryChanges.unregister(fire);
        assertFalse(recorder.begin(tick++));
        held.forEach(feed::back);
        sample();
        assertTrue(objects().isEmpty(), "the fire burnt out while the feed was behind");
    }

    /**
     * A change made before the recorder is, as content's registrations as the world starts: counted against the boot's
     * spawns, not the world the recorder found, so the first sample holds it.
     */
    @Test
    void aChangeBeforeTheRecorderIsMadeIsInItsFirstSample() throws Exception {
        GameWorld early = TestWorld.of("uranium.conf");
        early.populate();
        world = early;
        int[] a = emptyTile(false);
        SceneryLoc tree = spawn(0, withCommand("chop"), false);
        early.sceneryChanges.register(new SceneryLoc(FIRE, a[0], a[1], 0, 0));
        early.sceneryChanges.unregister(early.sceneryChanges.sceneryAt(tree.x(), tree.y()));
        WorldFeed late = new WorldFeed(new WorldFeed.Identity(1, "authentic", "1", 1), line -> {});
        FeedRecorder r = late.recorder(early);
        WorldFeed.Reader reader = late.subscribe(64);
        assertTrue(r.begin(0));
        r.end();
        early.advanceTick();
        assertTrue(late.step());
        FeedJson.Model model = new FeedJson.Model();
        for (byte[] f; (f = reader.frames.poll()) != null; ) {
            model.apply(FeedJson.frame(f));
        }
        List<Object> fire = row(FIRE, a[0], a[1], sceneryName(FIRE), 0);
        long gone = WorldFeed.objectKey(tree.x(), tree.y(), tree.direction());
        assertEquals(Set.of(fire.getFirst(), gone), model.rows("objects").keySet());
        assertEquals(fire, model.rows("objects").get(fire.getFirst()));
        assertEquals(-1L, model.rows("objects").get(gone).get(WorldFeed.ID), "the tree gone");
        r.close();
        late.close();
    }
}
