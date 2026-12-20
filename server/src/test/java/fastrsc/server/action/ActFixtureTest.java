package fastrsc.server.action;

import static org.junit.jupiter.api.Assertions.fail;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.WorldObject;
import fastrsc.testing.TestInputs;
import fastrsc.world.defs.SceneryDef;
import fastrsc.world.map.WorldArea;
import fastrsc.world.spawn.SceneryLoc;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.TreeMap;
import java.util.TreeSet;
import org.junit.jupiter.api.Test;

/**
 * The walker's reach fixture ({@code bot-lang-rs/walk/tests/act-fixture.json}, the input {@code server.actFixture}): for
 * scenery, boundaries and ground items sampled from each realm's world at spawn, the window of tiles around each, their
 * traversal masks, and which tiles {@link Reach} lets a player act from. The walker's reach rules are tested against it,
 * so a change here that moves reach fails until the fixture is made again: {@code -Pfastrsc.actFixture=<path>} writes it.
 *
 * <p>The format, one case a line: {@code window} is {@code [x0, y0, w, h]}; {@code mask} one byte a tile in hex, row by row
 * from {@code y0}, each row from {@code x0}; {@code at}, {@code atFinished} and {@code canReach} bitsets in hex, tile
 * {@code i = (y - y0) * w + (x - x0)} at bit {@code i % 8} of byte {@code i / 8}. A tile outside the world has mask 0 and
 * bit 0, with no reach test made for a player there.
 */
class ActFixtureTest {

    private static final long SEED = 0x5EED_AC7L;
    private static final int WALLS = 1 | 2 | 4 | 8;
    private static final int DIAGONALS = 16 | 32;
    private static final int FULL_BLOCK_C = 64;
    /** Tiles around a scenery's or a boundary's footprint, and around a ground item. */
    private static final int OBJECT_MARGIN = 3;
    private static final int ITEM_MARGIN = 4;

    /** A realm's name in the fixture and the base conf its world is booted from. */
    private record Realm(String name, String conf) {}

    private static final List<Realm> REALMS =
            List.of(new Realm("radium", "uranium.conf"), new Realm("kimchi", "rsccoleslaw.conf"));

    @Test
    void reachMatchesTheWalkersFixture() throws IOException {
        StringBuilder json = new StringBuilder("{\"version\":1,\n\"cases\":[\n");
        boolean first = true;
        for (Realm realm : REALMS) {
            GameWorld world = TestWorld.of(realm.conf());
            for (String line : cases(realm.name(), world)) {
                json.append(first ? "" : ",\n").append(line);
                first = false;
            }
        }
        json.append("\n]}\n");
        String made = json.toString();
        String out = System.getProperty("fastrsc.actFixture", "");
        if (!out.isEmpty()) {
            Files.writeString(Path.of(out), made);
            return;
        }
        Path committed = TestInputs.file("server.actFixture");
        String kept = Files.readString(committed);
        if (!kept.equals(made)) {
            fail(difference(committed, kept, made));
        }
    }

    private static String difference(Path committed, String kept, String made) {
        String[] a = kept.split("\n", -1);
        String[] b = made.split("\n", -1);
        int differ = Math.abs(a.length - b.length);
        int firstAt = -1;
        for (int i = 0; i < Math.min(a.length, b.length); i++) {
            if (!a[i].equals(b[i])) {
                differ++;
                if (firstAt < 0) {
                    firstAt = i;
                }
            }
        }
        if (firstAt < 0) {
            firstAt = Math.min(a.length, b.length);
        }
        return committed + " is not what Reach gives now: " + differ + " lines differ (" + a.length + " kept, " + b.length
                + " made), the first line " + (firstAt + 1) + ":\n  kept " + (firstAt < a.length ? a[firstAt] : "(none)")
                + "\n  made " + (firstAt < b.length ? b[firstAt] : "(none)")
                + "\nIf the move is meant, write it again with -Pfastrsc.actFixture=<path> and commit it in the walker.";
    }

    /** The realm's cases: its sampled scenery and boundaries in spawn order, then its ground items by tile. */
    private static List<String> cases(String realm, GameWorld world) {
        Reach reach = new Reach(world);
        Random rnd = new Random(SEED ^ realm.hashCode());
        List<SceneryLoc> spawns = world.image.spawns().scenery();
        List<String> out = new ArrayList<>();
        At player = new At();
        for (int i : objects(world, reach, spawns, rnd)) {
            out.add(objectCase(realm, world, reach, player, new WorldObject(spawns.get(i))));
        }
        for (int tile : items(world, rnd)) {
            out.add(itemCase(realm, world, reach, player, tile / WorldArea.HEIGHT, tile % WorldArea.HEIGHT));
        }
        return out;
    }

    /**
     * Spawn indices: for each def type and direction of scenery, each scenery size and direction, each direction of a
     * gate and of a boundary, a few at random; every altar {@code closeSpecObject} reads; scenery whose footprint has a
     * wall on it, which {@code canReach} reads; and some of each kind at random.
     */
    private static TreeSet<Integer> objects(GameWorld world, Reach reach, List<SceneryLoc> spawns, Random rnd) {
        TreeMap<String, List<Integer>> groups = new TreeMap<>();
        TreeSet<Integer> chosen = new TreeSet<>();
        for (int i = 0; i < spawns.size(); i++) {
            SceneryLoc o = spawns.get(i);
            int dir = o.direction();
            if (o.type() == 1) {
                group(groups, "boundary " + dir, i);
                group(groups, "boundary any", i);
                continue;
            }
            SceneryDef def = world.image.definitions().scenery(o.id());
            group(groups, "scenery " + def.type() + " " + dir, i);
            group(groups, "scenery any", i);
            if (def.width() > 1 || def.height() > 1) {
                group(groups, "size " + def.width() + "x" + def.height() + " " + dir, i);
            }
            if (def.name().toLowerCase(java.util.Locale.ROOT).contains("gate")) {
                group(groups, "gate " + dir, i);
            }
            if (o.id() >= 1190 && o.id() <= 1225 || o.id() == 1227) {
                chosen.add(i);
            }
            if (def.type() != 2 && def.type() != 3 && wallOnFootprint(world, reach, new WorldObject(o))) {
                group(groups, "walled", i);
            }
        }
        for (Map.Entry<String, List<Integer>> g : groups.entrySet()) {
            String k = g.getKey();
            int take = k.endsWith(" any") ? 60 : k.startsWith("size ") ? 4 : k.startsWith("gate ") ? 6
                    : k.startsWith("boundary ") ? 40 : k.equals("walled") ? 80 : 12;
            chosen.addAll(sample(g.getValue(), take, rnd));
        }
        return chosen;
    }

    private static void group(Map<String, List<Integer>> groups, String key, int i) {
        groups.computeIfAbsent(key, k -> new ArrayList<>()).add(i);
    }

    private static boolean wallOnFootprint(GameWorld world, Reach reach, WorldObject o) {
        int[] b = reach.boundary(o);
        for (int x = b[0]; x <= b[2]; x++) {
            for (int y = b[1]; y <= b[3]; y++) {
                if ((mask(world, x, y) & WALLS) != 0) {
                    return true;
                }
            }
        }
        return false;
    }

    /** {@code take} of {@code from} at random, or all of it. */
    private static List<Integer> sample(List<Integer> from, int take, Random rnd) {
        List<Integer> pool = new ArrayList<>(from);
        int n = Math.min(take, pool.size());
        for (int i = 0; i < n; i++) {
            java.util.Collections.swap(pool, i, i + rnd.nextInt(pool.size() - i));
        }
        return pool.subList(0, n);
    }

    /**
     * Ground item tiles, packed {@code x * HEIGHT + y}: on a tile under a {@code FULL_BLOCK_C} scenery, beside one, beside
     * a diagonal wall, beside a wall, and anywhere with something walled within the window.
     */
    private static TreeSet<Integer> items(GameWorld world, Random rnd) {
        int w = WorldArea.WIDTH;
        int h = WorldArea.HEIGHT;
        byte[] masks = new byte[w * h];
        for (int x = 0; x < w; x++) {
            for (int y = 0; y < h; y++) {
                masks[x * h + y] = (byte) world.traversalMask(x, y);
            }
        }
        IntList onC = new IntList();
        IntList besideC = new IntList();
        IntList besideDiagonal = new IntList();
        IntList besideWall = new IntList();
        for (int x = 1; x < w - 1; x++) {
            for (int y = 1; y < h - 1; y++) {
                int own = masks[x * h + y] & 0xff;
                int around = 0;
                for (int dx = -1; dx <= 1; dx++) {
                    for (int dy = -1; dy <= 1; dy++) {
                        around |= masks[(x + dx) * h + y + dy] & 0xff;
                    }
                }
                int tile = x * h + y;
                if ((own & FULL_BLOCK_C) != 0) {
                    onC.add(tile);
                } else if ((around & FULL_BLOCK_C) != 0) {
                    besideC.add(tile);
                }
                if ((around & DIAGONALS) != 0) {
                    besideDiagonal.add(tile);
                }
                if ((around & WALLS) != 0) {
                    besideWall.add(tile);
                }
            }
        }
        TreeSet<Integer> chosen = new TreeSet<>();
        chosen.addAll(onC.sample(100, rnd));
        chosen.addAll(besideC.sample(80, rnd));
        chosen.addAll(besideDiagonal.sample(120, rnd));
        chosen.addAll(besideWall.sample(150, rnd));
        for (int found = 0; found < 50; ) {
            int x = rnd.nextInt(w);
            int y = rnd.nextInt(h);
            if (anyWithin(masks, x, y, ITEM_MARGIN) && chosen.add(x * h + y)) {
                found++;
            }
        }
        return chosen;
    }

    private static boolean anyWithin(byte[] masks, int x, int y, int r) {
        for (int tx = x - r; tx <= x + r; tx++) {
            for (int ty = y - r; ty <= y + r; ty++) {
                if (WorldArea.withinWorld(tx, ty) && masks[tx * WorldArea.HEIGHT + ty] != 0) {
                    return true;
                }
            }
        }
        return false;
    }

    private static String objectCase(String realm, GameWorld world, Reach reach, At player, WorldObject o) {
        int[] b = reach.boundary(o);
        int x0 = b[0] - OBJECT_MARGIN;
        int y0 = b[1] - OBJECT_MARGIN;
        int w = b[2] - b[0] + 1 + 2 * OBJECT_MARGIN;
        int h = b[3] - b[1] + 1 + 2 * OBJECT_MARGIN;
        byte[] at = new byte[(w * h + 7) / 8];
        byte[] atFinished = new byte[at.length];
        for (int i = 0; i < w * h; i++) {
            player.x = x0 + i % w;
            player.y = y0 + i / w;
            if (!WorldArea.withinWorld(player.x, player.y)) {
                continue;
            }
            if (reach.atObject(player, o, false)) {
                at[i / 8] |= (byte) (1 << (i % 8));
            }
            if (reach.atObject(player, o, true)) {
                atFinished[i / 8] |= (byte) (1 << (i % 8));
            }
        }
        StringBuilder s = new StringBuilder("{\"realm\":\"").append(realm).append("\",\"kind\":\"")
                .append(o.type() == 0 ? "scenery" : "boundary").append("\",\"id\":").append(o.id())
                .append(",\"x\":").append(o.x()).append(",\"y\":").append(o.y()).append(",\"dir\":").append(o.direction());
        if (o.type() == 0) {
            SceneryDef def = world.image.definitions().scenery(o.id());
            s.append(",\"def\":{\"w\":").append(def.width()).append(",\"h\":").append(def.height()).append(",\"type\":")
                    .append(def.type()).append('}');
        }
        return window(s, world, x0, y0, w, h).append(",\"at\":\"").append(hex(at)).append("\",\"atFinished\":\"")
                .append(hex(atFinished)).append("\"}").toString();
    }

    private static String itemCase(String realm, GameWorld world, Reach reach, At player, int x, int y) {
        GroundItem item = new GroundItem(10, 1, false, 0, 0, x, y, null);
        int x0 = x - ITEM_MARGIN;
        int y0 = y - ITEM_MARGIN;
        int side = 2 * ITEM_MARGIN + 1;
        byte[] canReach = new byte[(side * side + 7) / 8];
        for (int i = 0; i < side * side; i++) {
            player.x = x0 + i % side;
            player.y = y0 + i / side;
            if (WorldArea.withinWorld(player.x, player.y) && reach.canReach(player, item)) {
                canReach[i / 8] |= (byte) (1 << (i % 8));
            }
        }
        StringBuilder s = new StringBuilder("{\"realm\":\"").append(realm).append("\",\"kind\":\"ground\",\"x\":").append(x)
                .append(",\"y\":").append(y);
        return window(s, world, x0, y0, side, side).append(",\"canReach\":\"").append(hex(canReach)).append("\"}").toString();
    }

    private static StringBuilder window(StringBuilder s, GameWorld world, int x0, int y0, int w, int h) {
        byte[] masks = new byte[w * h];
        for (int i = 0; i < w * h; i++) {
            masks[i] = (byte) mask(world, x0 + i % w, y0 + i / w);
        }
        return s.append(",\"window\":[").append(x0).append(',').append(y0).append(',').append(w).append(',').append(h)
                .append("],\"mask\":\"").append(hex(masks)).append('"');
    }

    /** The tile's traversal mask, 0 outside the world. */
    private static int mask(GameWorld world, int x, int y) {
        return WorldArea.withinWorld(x, y) ? world.traversalMask(x, y) : 0;
    }

    private static String hex(byte[] bytes) {
        return java.util.HexFormat.of().formatHex(bytes);
    }

    /** A mob at a tile: all {@link Reach} reads of one. */
    private static final class At extends Mob {

        @Override
        public int index() {
            return 0;
        }

        @Override
        public boolean isPlayer() {
            return true;
        }

        @Override
        public void resetRange() {}
    }

    private static final class IntList {

        private int[] values = new int[1024];
        private int size;

        void add(int v) {
            if (size == values.length) {
                values = Arrays.copyOf(values, size * 2);
            }
            values[size++] = v;
        }

        /** {@code take} of the values at random, or all of them. */
        List<Integer> sample(int take, Random rnd) {
            int[] pool = Arrays.copyOf(values, size);
            int n = Math.min(take, size);
            List<Integer> out = new ArrayList<>(n);
            for (int i = 0; i < n; i++) {
                int j = i + rnd.nextInt(size - i);
                int t = pool[i];
                pool[i] = pool[j];
                pool[j] = t;
                out.add(pool[i]);
            }
            return out;
        }
    }
}
