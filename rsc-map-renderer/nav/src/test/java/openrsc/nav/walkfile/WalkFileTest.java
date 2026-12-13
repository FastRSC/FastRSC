package openrsc.nav.walkfile;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.List;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.geometry.Point;
import openrsc.gamedata.world.CollisionMap;
import openrsc.nav.Pathfinder;
import openrsc.nav.RealDefs;
import openrsc.nav.transports.EngageSpec;
import org.junit.jupiter.api.Test;

class WalkFileTest {

    @Test
    void aSmallWorldWritesTheBytesTheWalkerReads() throws IOException {
        byte[] steps = new byte[16 * 16];
        Arrays.fill(steps, (byte) 0xFF);
        WalkFile file = new WalkFile(
                16,
                16,
                8,
                steps,
                List.of(new WalkFile.Fact(2, "WEAR", 5, -1, 1, "", false, true)),
                List.of(),
                List.of(new WalkFile.Transport(
                        "d",
                        "Door",
                        30,
                        0,
                        new int[] {2, 0},
                        false,
                        true,
                        false,
                        null,
                        null,
                        -1,
                        null,
                        List.of(new WalkFile.Entry(Point.of(1, 2), Point.of(1, 3))))),
                List.of());

        // The documented layout, field by field.
        ByteArrayOutputStream want = new ByteArrayOutputStream();
        DataOutputStream b = new DataOutputStream(want);
        b.writeBytes("RSCWALK1");
        ints(b, 16, 16, 8);
        b.write(steps);
        ints(b, 1);
        b.writeByte(2);
        str(b, "WEAR");
        ints(b, 5, -1, 1);
        str(b, "");
        b.write(new byte[] {0, 1});
        ints(b, 0, 1);
        str(b, "d");
        str(b, "Door");
        ints(b, 30, 0, 2, 2, 0);
        b.write(new byte[] {0, 1, 0});
        ints(b, -1, -1, -1, -1, -1, -1, -1, -1, -1, 1, 1, 2, 1, 3);
        ints(b, 0);

        assertArrayEquals(want.toByteArray(), bytes(file));
    }

    @Test
    void aRegionTransportWritesItsLandingAndBoundaryAndAnchor() throws IOException {
        WalkFile file = new WalkFile(
                8,
                8,
                8,
                new byte[64],
                List.of(),
                List.of(new byte[8]),
                List.of(new WalkFile.Transport(
                        "t",
                        "Teleport",
                        50,
                        7,
                        new int[] {0},
                        true,
                        true,
                        true,
                        new EngageSpec.Target.Boundary(9, 1, 2, 3),
                        Point.of(4, 5),
                        0,
                        Point.of(6, 7),
                        List.of())),
                List.of(Point.of(2, 3)));
        ByteBuffer in = ByteBuffer.wrap(bytes(file));
        in.position(8 + 12 + 64 + 4 + 4 + 8 + 4);
        assertEquals("t", str(in));
        assertEquals("Teleport", str(in));
        assertEquals(List.of(50, 7, 1, 0), ints(in, 4));
        assertEquals(List.of(1, 1, 1), List.of((int) in.get(), (int) in.get(), (int) in.get()));
        assertEquals(List.of(9, 1, 2, 3, 4, 5, 0, 6, 7, 0, 1, 2, 3), ints(in, 13));
        assertEquals(0, in.remaining());
    }

    @Test
    void theRealWorldWritesEveryTransportAndAStepPerTile() throws IOException {
        ServerData data = RealDefs.serverData();
        Pathfinder pf = RealDefs.pathfinder();
        WalkFile file = WalkFile.of(data, pf);
        assertEquals(CollisionMap.WIDTH * CollisionMap.HEIGHT, file.steps().length);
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
        assertEquals(List.of(CollisionMap.WIDTH, CollisionMap.HEIGHT, CollisionMap.FLOOR_HEIGHT), ints(in, 3));
        ByteBuffer tail =
                ByteBuffer.wrap(written, written.length - 4 - 8 * file.banks().size(), 4);
        assertEquals(file.banks().size(), tail.getInt());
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
}
