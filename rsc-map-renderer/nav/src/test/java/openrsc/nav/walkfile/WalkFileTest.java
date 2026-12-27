package openrsc.nav.walkfile;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.TimeUnit;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.data.ItemId;
import openrsc.gamedata.geometry.Point;
import openrsc.gamedata.landscape.LandscapeSource;
import openrsc.gamedata.landscape.RawSector;
import openrsc.gamedata.world.CollisionMap;
import openrsc.nav.Pathfinder;
import openrsc.nav.RealDefs;
import openrsc.nav.engine.Engine;
import openrsc.nav.transports.Banks;
import openrsc.nav.transports.DeclarativeTransport;
import openrsc.nav.transports.EngageSpec;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.Timeout;

class WalkFileTest {

    @Test
    void aSmallWorldWritesTheBytesTheWalkerReads() throws IOException {
        byte[] steps = new byte[16 * 16];
        Arrays.fill(steps, (byte) 0xFF);
        byte[] reach = new byte[3 * 16 * 16];
        Arrays.fill(reach, (byte) 0x5A);
        byte[] mask = new byte[16 * 16];
        Arrays.fill(mask, (byte) 0x41);
        byte[] locMask = new byte[16 * 16];
        locMask[17] = 0x40;
        WalkFile file = new WalkFile(
                16,
                16,
                8,
                WalkFile.TRAIT_BATCHING,
                steps,
                reach,
                mask,
                locMask,
                List.of(new WalkFile.SceneryDef(1, 2, 1), new WalkFile.SceneryDef(0, 6, 3)),
                new byte[] {0, 1, 1},
                List.of(new WalkFile.Fact(2, "WEAR", 5, -1, 1, "", false, true, true)),
                List.of(),
                List.of(new WalkFile.Consumable(-1, 597, "charged_ds_amulet", 4), new WalkFile.Consumable(5, 5, "", 0)),
                List.of(new WalkFile.Transport(
                        "d",
                        "Door",
                        30,
                        0,
                        new int[] {2, 0},
                        false,
                        true,
                        List.of(
                                new WalkFile.FareClause(new int[] {0}, -1, 1),
                                new WalkFile.FareClause(new int[0], 5, 3)),
                        null,
                        null,
                        -1,
                        null,
                        List.of(new WalkFile.Entry(Point.of(1, 2), Point.of(1, 3))),
                        EngageSpec.sequence(
                                new EngageSpec.Action.UseItem(new EngageSpec.ItemSelector.BestCutter()),
                                new EngageSpec.Target.Scenery(40, 1, 2, List.of(41)),
                                List.of(new String[] {"yes", "ok"}, new String[] {"go"})),
                        new int[] {5, 6})),
                List.of(
                        new WalkFile.Bank(Point.of(3, 4), Point.of(5, 6), List.of(new WalkFile.Banker(70, 95))),
                        new WalkFile.Bank(Point.of(7, 8), null, List.of())),
                List.of(new WalkFile.Refusal("WEAR", new int[] {10, 11}, new int[] {12})),
                new WalkFile.Items(13, new int[] {14}, new int[] {15, 16}),
                new int[] {21},
                List.of(new Engine.DangerPlane(0, 0, plane(7), plane(21), exposureAt(66))));

        // The documented layout, field by field.
        ByteArrayOutputStream want = new ByteArrayOutputStream();
        DataOutputStream b = new DataOutputStream(want);
        b.writeBytes("RSCWALKA");
        ints(b, 16, 16, 8, 1);
        b.write(steps);
        b.write(reach);
        b.write(mask);
        b.write(locMask);
        ints(b, 2);
        b.write(new byte[] {1, 2, 1, 0, 6, 3});
        ints(b, 3);
        b.write(new byte[] {0, 1, 1});
        ints(b, 1);
        b.writeByte(2);
        str(b, "WEAR");
        ints(b, 5, -1, 1);
        str(b, "");
        b.write(new byte[] {0, 1, 1});
        ints(b, 0);
        // A charge: its holder, the cache int counting its uses, the charges an item holds; then an item.
        ints(b, 2, -1, 597);
        str(b, "charged_ds_amulet");
        ints(b, 4, 5);
        ints(b, 1);
        str(b, "d");
        str(b, "Door");
        ints(b, 30, 0, 2, 2, 0);
        b.write(new byte[] {0, 1});
        // One charge while fact 0 holds, and three of item 5 always.
        b.writeByte(2);
        ints(b, 1, 0, -1, 1, 0, 5, 3);
        ints(b, -1, -1, -1, -1, -1, -1, -1, -1, -1, 1, 1, 2, 1, 3);
        // Declared, at scenery 40 or 41 on (1, 2), the best cutter used on it from the entry, two menus in order.
        b.write(new byte[] {2, 0});
        ints(b, 40, 1, 2);
        b.writeByte(1);
        ints(b, 41);
        b.writeByte(2);
        ints(b, -1);
        b.write(new byte[] {0, 1, 1, 2, 2});
        str(b, "yes");
        str(b, "ok");
        b.writeByte(1);
        str(b, "go");
        // Items 5 and 6 worn apart.
        b.writeByte(1);
        ints(b, 5, 6);
        ints(b, 2, 3, 4, 5, 6);
        b.writeByte(1);
        ints(b, 70, 95, 7, 8, -1, -1);
        b.writeByte(0);
        ints(b, 1);
        str(b, "WEAR");
        ints(b, 2, 10, 11, 1, 12);
        ints(b, 13, 1, 14, 2, 15, 16);
        ints(b, 1, 21, 1, 0, 0);
        for (int i = 0; i < 64 * 64; i++) {
            b.writeByte(i == 65 ? 7 : 0);
            b.writeShort(i == 65 ? 21 : 0);
            b.writeShort(i == 66 ? 0xFFFF : 0);
        }

        assertArrayEquals(want.toByteArray(), bytes(file));
    }

    @Test
    void aRegionTransportWritesItsLandingAndBoundaryAndAnchor() throws IOException {
        WalkFile file = new WalkFile(
                8,
                8,
                8,
                0,
                new byte[64],
                new byte[3 * 64],
                new byte[64],
                new byte[64],
                List.of(),
                new byte[0],
                List.of(),
                List.of(new byte[8]),
                List.of(),
                List.of(new WalkFile.Transport(
                        "t",
                        "Teleport",
                        50,
                        7,
                        new int[] {0},
                        true,
                        true,
                        List.of(),
                        new EngageSpec.Target.Boundary(9, 1, 2, 3),
                        Point.of(4, 5),
                        0,
                        Point.of(6, 7),
                        List.of(),
                        null,
                        new int[0])),
                List.of(new WalkFile.Bank(Point.of(2, 3), null, List.of())),
                List.of(),
                new WalkFile.Items(1, new int[0], new int[0]),
                new int[0],
                List.of());
        ByteBuffer in = ByteBuffer.wrap(bytes(file));
        in.position(8 + 16 + 64 + 3 * 64 + 2 * 64 + 4 + 4 + 4 + 4 + 8 + 4 + 4);
        assertEquals("t", str(in));
        assertEquals("Teleport", str(in));
        assertEquals(List.of(50, 7, 1, 0), ints(in, 4));
        assertEquals(List.of(1, 1, 0), List.of((int) in.get(), (int) in.get(), (int) in.get()), "usable, no fare");
        assertEquals(List.of(9, 1, 2, 3, 4, 5, 0, 6, 7, 0), ints(in, 10));
        assertEquals(0, in.get(), "taken by its own code");
        assertEquals(0, in.get(), "no items worn apart");
        assertEquals(List.of(1, 2, 3, -1, -1), ints(in, 5));
        assertEquals(0, in.get(), "no bankers");
        assertEquals(List.of(0, 1, 0, 0, 0, 0), ints(in, 6));
        assertEquals(0, in.remaining());
    }

    @Test
    void theRealWorldWritesEveryTransportAStepPerTileAndItsDefs() throws IOException {
        ServerData data = RealDefs.serverData();
        Pathfinder pf = RealDefs.pathfinder();
        WalkFile file = WalkFile.of(data, pf);
        assertEquals(CollisionMap.WIDTH * CollisionMap.HEIGHT, file.steps().length);
        assertEquals(3 * CollisionMap.WIDTH * CollisionMap.HEIGHT, file.reach().length);
        assertArrayEquals(WalkFile.mask(data, false), file.mask());
        assertArrayEquals(WalkFile.mask(data, true), file.locMask());
        assertDefsAndTraits(data, file);
        assertEquals(pf.transports().size(), file.transports().size());
        assertTrue(file.regions().size() > 0, "teleports are cast from a region");
        for (WalkFile.Transport t : file.transports()) {
            assertTrue(t.region() >= 0 ? t.landing() != null && t.entries().isEmpty() : t.landing() == null, t.name());
            assertTrue(t.cost() >= 0, t.name());
            if (t.landing() != null) {
                assertTrue(onMap(t.landing()), t.name());
            }
            for (WalkFile.Entry e : t.entries()) {
                assertTrue(onMap(e.entry()) && onMap(e.landing()), t.name() + " " + e);
            }
            for (int op : t.gate()) {
                assertTrue(op >= 0, t.name());
            }
        }
        byte[] written = bytes(file);
        ByteBuffer in = ByteBuffer.wrap(written);
        in.position(8);
        assertEquals(List.of(CollisionMap.WIDTH, CollisionMap.HEIGHT, CollisionMap.FLOOR_HEIGHT, 0), ints(in, 4));
        assertTrue(file.dangerLadder().length > 0 && !file.danger().isEmpty(), "aggressive NPCs make danger");
        int danger = 4 + 4 * file.dangerLadder().length + 4 + file.danger().size() * (8 + 64 * 64 * 5);
        WalkFile.Items items = file.items();
        int itemBytes = 4 + 4 + 4 * items.meleeWeapons().length + 4 + 4 * items.meals().length;
        ByteBuffer tail = ByteBuffer.wrap(written, written.length - danger - itemBytes, itemBytes);
        assertEquals(ItemId.KNIFE.id(), tail.getInt());
        assertEquals(items.meleeWeapons().length, tail.getInt());
        assertTrue(items.meleeWeapons().length > 0 && items.meals().length > 0, "melee weapons and meals");
        assertEquals(Banks.tiles(data).size(), file.banks().size());
        assertTrue(
                file.banks().stream()
                        .allMatch(b ->
                                b.chest() != null || !b.staff().isEmpty()),
                "every bank stop opens");
        assertFalse(file.refusals().isEmpty(), "a gate refuses carried gear");
        for (int i = 0; i < pf.transports().size(); i++) {
            openrsc.nav.Transport t = pf.transports().get(i);
            assertEquals(
                    t instanceof DeclarativeTransport d ? d.engageSpec() : null,
                    file.transports().get(i).engage(),
                    t.name());
        }
    }

    /**
     * Each transport carries the pairs of items its gate wants worn that displace each other, in both worlds: the guard's
     * door in the Black Knights' Fortress takes either iron chain mail, both worn on the body.
     */
    @Test
    // A hang guard: both realms' pathfinders and walk files, 15 s to 3 minutes on a runner beside its other test JVMs.
    @Timeout(value = 10, unit = TimeUnit.MINUTES)
    void theItemsAGateWantsWornThatDisplaceEachOtherAreWrittenInPairs() {
        int apart = 0;
        int guard = 0;
        for (String world : List.of("", RealDefs.COLESLAW)) {
            Pathfinder pf = world.isEmpty() ? RealDefs.pathfinder() : RealDefs.pathfinder(world);
            ServerData data = pf.serverData();
            WalkFile file = WalkFile.of(data, pf);
            for (int i = 0; i < pf.transports().size(); i++) {
                openrsc.nav.Transport t = pf.transports().get(i);
                int[] pairs = file.transports().get(i).wornApart();
                List<Integer> worn = List.copyOf(t.wornGate());
                for (int k = 0; k < pairs.length; k += 2) {
                    assertTrue(worn.contains(pairs[k]) && worn.contains(pairs[k + 1]), t.name());
                    assertTrue(
                            data.displaces(pairs[k], pairs[k + 1]) || data.displaces(pairs[k + 1], pairs[k]), t.name());
                }
                if (t.name().startsWith("DOOR_BLACK_KNIGHT_GUARD") && worn.contains(ItemId.IRON_CHAIN_MAIL_BODY.id())) {
                    int[] sorted = pairs.clone();
                    Arrays.sort(sorted);
                    assertArrayEquals(
                            new int[] {ItemId.IRON_CHAIN_MAIL_BODY.id(), ItemId.IRON_CHAIN_MAIL_TOP.id()},
                            sorted,
                            t.name());
                    guard++;
                }
                apart += pairs.length / 2;
            }
        }
        assertTrue(apart > 0, "a gate wants items worn apart");
        assertTrue(guard > 0, "the Black Knights' Fortress guard door wants either chain mail worn");
    }

    /**
     * The loc mask is a part of the mask: the static locs stamp many tiles, and the landscape's walls and terrain the
     * mask alone. A generic free door the map reads open stands closed in both, as the server spawns it.
     */
    @Test
    void theLocMaskIsAPartOfTheMaskWithTheFreeDoorsClosed() {
        ServerData data = RealDefs.serverData();
        CollisionMap map = data.collisionMap();
        byte[] mask = WalkFile.mask(data, false);
        byte[] locMask = WalkFile.mask(data, true);
        // Boundary 2, a door any player opens, on the east edge of (114, 523).
        int door = 523 * CollisionMap.WIDTH + 114;
        assertEquals(0, map.flags(114, 523) & CollisionMap.WALL_EAST);
        assertEquals(CollisionMap.WALL_EAST, mask[door] & CollisionMap.WALL_EAST);
        assertEquals(CollisionMap.WALL_EAST, locMask[door] & CollisionMap.WALL_EAST);
        assertEquals(CollisionMap.WALL_WEST, mask[door - 1] & CollisionMap.WALL_WEST);
        int locs = 0;
        int landscape = 0;
        for (int i = 0; i < mask.length; i++) {
            assertEquals(0, locMask[i] & ~mask[i], i % CollisionMap.WIDTH + "," + i / CollisionMap.WIDTH);
            locs += locMask[i] != 0 ? 1 : 0;
            landscape += (mask[i] & ~locMask[i]) != 0 ? 1 : 0;
        }
        assertTrue(locs > 10_000, "static locs stamp the map: " + locs);
        assertTrue(landscape > 10_000, "the landscape blocks without locs: " + landscape);
    }

    /**
     * What {@link WalkFile#mask} reads the server's mask by holds in both worlds' landscapes: a tile is {@link
     * CollisionMap#inSector} exactly when a loaded sector holds it, and no wall of a sector lies on a floor's seam, so
     * the seam's walls are the map's own seal. One of the worlds leaves some tiles in no sector.
     */
    @Test
    void inSectorIsExactAndNoLandscapeWallLiesOnASeam() throws Exception {
        int unloaded = 0;
        for (ServerData data : List.of(RealDefs.serverData(), RealDefs.serverData(RealDefs.COLESLAW))) {
            CollisionMap map = data.collisionMap();
            boolean[] loaded = new boolean[CollisionMap.WIDTH * CollisionMap.HEIGHT];
            int seamWalls = 0;
            try (LandscapeSource landscape = data.world().openLandscape(ServerConf.resolve())) {
                for (int floor = 0; floor < CollisionMap.FLOOR_COUNT; floor++) {
                    for (int rx = CollisionMap.LOAD_REGION_X_FROM; rx <= CollisionMap.LOAD_REGION_X_TO; rx++) {
                        for (int ry = CollisionMap.LOAD_REGION_Y_FROM; ry <= CollisionMap.LOAD_REGION_Y_TO; ry++) {
                            RawSector s = landscape.sector(floor, rx, ry);
                            if (s == null) {
                                continue;
                            }
                            for (int i = 0; i < RawSector.SIZE; i++) {
                                int bx = (rx - CollisionMap.LOAD_REGION_X_FROM) * RawSector.REGION_SIZE
                                        + i / RawSector.REGION_SIZE;
                                int by = (ry - CollisionMap.LOAD_REGION_Y_FROM) * RawSector.REGION_SIZE
                                        + floor * CollisionMap.FLOOR_HEIGHT
                                        + i % RawSector.REGION_SIZE;
                                if (!map.inBounds(bx, by)) {
                                    continue;
                                }
                                loaded[by * CollisionMap.WIDTH + bx] = true;
                                int wall = s.verticalWall[i] & 0xFF;
                                if (by > 0
                                        && by % CollisionMap.FLOOR_HEIGHT == 0
                                        && wall > 0
                                        && data.doorDefs().collides(wall - 1)) {
                                    seamWalls++;
                                }
                            }
                        }
                    }
                }
            }
            assertEquals(0, seamWalls, data.world() + ": landscape walls on a seam");
            for (int i = 0; i < loaded.length; i++) {
                int x = i % CollisionMap.WIDTH;
                int y = i / CollisionMap.WIDTH;
                assertEquals(loaded[i], map.inSector(x, y), data.world() + " " + x + "," + y);
                unloaded += loaded[i] ? 0 : 1;
            }
        }
        assertTrue(unloaded > 0, "some tiles lie in no sector");
    }

    /**
     * Every fare is written as its clauses, each spending one of the file's consumables: a rub of the
     * dragonstone amulet one of its charges, an Al Kharid toll ten coins until Prince Ali is far enough on.
     */
    @Test
    void faresAreWrittenAsClausesOverTheFileConsumables() {
        Pathfinder pf = RealDefs.pathfinder();
        WalkFile file = WalkFile.of(pf.serverData(), pf);
        List<Integer> ids =
                file.consumables().stream().map(WalkFile.Consumable::id).toList();
        assertEquals(ids.stream().sorted().toList(), ids, "ascending");
        WalkFile.Consumable charge = file.consumables().get(0);
        assertEquals(
                new WalkFile.Consumable(-1, ItemId.CHARGED_DRAGONSTONE_AMULET.id(), "charged_ds_amulet", 4), charge);
        int paying = 0;
        for (int i = 0; i < pf.transports().size(); i++) {
            openrsc.nav.Transport t = pf.transports().get(i);
            WalkFile.Transport w = file.transports().get(i);
            assertEquals(t.fares().size(), w.fares().size(), t.name());
            for (WalkFile.FareClause c : w.fares()) {
                assertTrue(ids.contains(c.id()), t.name() + " spends " + c.id());
                assertTrue(c.count() > 0, t.name());
                for (int op : c.when()) {
                    assertTrue(op >= 0, t.name());
                }
            }
            paying += w.fares().isEmpty() ? 0 : 1;
            if (t.name().startsWith("DRAGONSTONE_AMULET_")) {
                assertEquals(1, w.fares().size(), t.name());
                assertEquals(-1, w.fares().get(0).id(), t.name());
                assertEquals(1, w.fares().get(0).count(), t.name());
            }
        }
        assertTrue(paying > 50, "most consuming transports are fare clauses: " + paying);
    }

    @Test
    void aTransportThatPricesItsFareInCodeIsRefused() {
        openrsc.nav.Transport shantay = RealDefs.pathfinder().transports().stream()
                .filter(t -> t.name().startsWith("SHANTAY_PASS_INTO_DESERT"))
                .findFirst()
                .orElseThrow();
        assertEquals(shantay.fares(), WalkFile.declaredFares(shantay));
        openrsc.nav.Transport coded = new CodedFare(shantay);
        IllegalStateException e = org.junit.jupiter.api.Assertions.assertThrows(
                IllegalStateException.class, () -> WalkFile.declaredFares(coded));
        assertTrue(e.getMessage().contains("computes its fare in code"), e.getMessage());
    }

    private record CodedFare(openrsc.nav.Transport inner) implements openrsc.nav.Transport {
        @Override
        public boolean isEntry(int x, int y) {
            return inner.isEntry(x, y);
        }

        @Override
        public List<Point> entries() {
            return inner.entries();
        }

        @Override
        public Point destinationFrom(Point from) {
            return inner.destinationFrom(from);
        }

        @Override
        public int cost() {
            return inner.cost();
        }

        @Override
        public String name() {
            return "CODED";
        }

        @Override
        public List<Consumed> consumes(openrsc.bot.api.eligibility.AccountFacts account) {
            return List.of(new Consumed(ItemId.COINS, account.inventory().count(ItemId.COINS.id()) / 2));
        }
    }

    /** The defs are the game data's, by id, and only Coleslaw batches. */
    private static void assertDefsAndTraits(ServerData data, WalkFile file) {
        assertEquals(data.objectDefs().size(), file.scenery().size());
        for (int id = 0; id < file.scenery().size(); id++) {
            var d = data.objectDefs().get(id);
            assertEquals(
                    new WalkFile.SceneryDef(d.width(), d.height(), d.typ()),
                    file.scenery().get(id),
                    "scenery " + id);
        }
        assertEquals(data.doorDefs().size(), file.doorTypes().length);
        for (int id = 0; id < file.doorTypes().length; id++) {
            assertEquals(data.doorDefs().doorType(id), file.doorTypes()[id], "boundary " + id);
        }
        assertEquals(1, file.doorTypes()[2], "a door blocks");
        assertEquals(0, file.traits());
        assertEquals(
                WalkFile.TRAIT_BATCHING,
                WalkFile.traits(RealDefs.serverData(RealDefs.COLESLAW).world()));
    }

    @Test
    void onlyTilesACharacterCanBeOnKeepTheirSteps() {
        Pathfinder pf = RealDefs.pathfinder();
        CollisionMap map = pf.serverData().collisionMap();
        byte[] all = map.staticSteps();
        byte[] kept = WalkFile.reachableSteps(pf);
        int respawn = 648 * CollisionMap.WIDTH + 120;
        int blockedLanding = 111 * CollisionMap.WIDTH + 301;
        int fisherRealm = 27 * CollisionMap.WIDTH + 398;
        int grandTree = 449 * CollisionMap.WIDTH + 701;
        assertTrue(map.fullyBlocked(301, 111));
        for (int tile : new int[] {respawn, blockedLanding, fisherRealm, grandTree}) {
            assertTrue(all[tile] != 0, tile % CollisionMap.WIDTH + "," + tile / CollisionMap.WIDTH);
        }
        assertEquals(all[respawn], kept[respawn]);
        assertEquals(all[blockedLanding], kept[blockedLanding]);
        assertEquals(
                all[fisherRealm], kept[fisherRealm], "the Holy Grail's Titan puts a player down in the Fisher Realm");
        assertEquals(0, kept[grandTree], "no start, transport or plugin placement leads to (701, 449)");
    }

    /**
     * Each reach plane's bit is the server's checkAdjacentDistance with its flags, from every tile to each neighbour on
     * its floor. Low fences let a projectile through: somewhere the planes disagree.
     */
    @Test
    void theReachPlanesAreTheServersReachFromEachTile() {
        CollisionMap map = RealDefs.serverData().collisionMap();
        byte[] reach = WalkFile.reach(map);
        int tiles = CollisionMap.WIDTH * CollisionMap.HEIGHT;
        java.util.Random r = new java.util.Random(7);
        int checked = 0;
        boolean differ = false;
        while (checked < 20_000) {
            int i = r.nextInt(tiles);
            int x = i % CollisionMap.WIDTH;
            int y = i / CollisionMap.WIDTH;
            for (int bit = 0, d = 0; d < 9; d++) {
                if (d == 4) {
                    continue;
                }
                int nx = x + d % 3 - 1;
                int ny = y + d / 3 - 1;
                for (int k = 0; k < 3; k++) {
                    boolean want = map.inBounds(nx, ny)
                            && ny / CollisionMap.FLOOR_HEIGHT == y / CollisionMap.FLOOR_HEIGHT
                            && map.checkAdjacentDistance(
                                    x,
                                    y,
                                    nx,
                                    ny,
                                    WalkFile.REACH_FLAGS.get(k).ignoreProjectileAllowed(),
                                    WalkFile.REACH_FLAGS.get(k).wantDiagCheck(),
                                    null);
                    assertEquals(want, (reach[k * tiles + i] & 1 << bit) != 0, x + "," + y + " to " + nx + "," + ny);
                }
                differ |= ((reach[i] ^ reach[tiles + i]) & 1 << bit) != 0;
                bit++;
            }
            checked++;
        }
        assertTrue(differ, "a projectile passes somewhere a walk-to-mob reach does not, or the other way");
    }

    private static boolean onMap(Point p) {
        return p.x() >= 0 && p.x() < CollisionMap.WIDTH && p.y() >= 0 && p.y() < CollisionMap.HEIGHT;
    }

    private static byte[] bytes(WalkFile file) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        file.write(out);
        return out.toByteArray();
    }

    private static void ints(DataOutputStream o, int... vs) throws IOException {
        for (int v : vs) {
            o.writeInt(v);
        }
    }

    private static void str(DataOutputStream o, String s) throws IOException {
        o.writeShort(s.length());
        o.writeBytes(s);
    }

    private static List<Integer> ints(ByteBuffer in, int n) {
        Integer[] out = new Integer[n];
        for (int i = 0; i < n; i++) {
            out[i] = in.getInt();
        }
        return List.of(out);
    }

    private static String str(ByteBuffer in) {
        byte[] b = new byte[in.getShort()];
        in.get(b);
        return new String(b, StandardCharsets.UTF_8);
    }

    /** A cluster's exposure with only tile {@code i} exposed, to any level. */
    private static short[] exposureAt(int i) {
        short[] p = new short[64 * 64];
        p[i] = (short) 0xFFFF;
        return p;
    }

    /** A cluster's plane with {@code value} on tile (1, 1) and nothing elsewhere. */
    private static short[] plane(int value) {
        short[] p = new short[64 * 64];
        p[65] = (short) value;
        return p;
    }
}
