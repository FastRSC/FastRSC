package fastrsc.server.protocol.rev177;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.protocol.Reference;
import fastrsc.server.protocol.ReferenceGenerator;
import fastrsc.server.protocol.rev203.ViewGenerator;
import java.util.AbstractMap;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.MethodSource;

/**
 * The shared {@link ViewGenerator}'s mob, scenery, boundary, ground item and location-clear packets under the layouts of
 * 69, 115, 140 and 177 against the reference: each random run of entries, framed, is byte for byte what the reference's
 * {@code Payload<version>Generator} makes of the struct {@code GameStateUpdater} fills for the same entries
 * (GameStateUpdater.java:144-287, :289-457, :1048-1273), the viewer's position and an added NPC's index and id in the
 * family's widths (:266-276, :386-393), 69's handlers without the ids past its own (Payload69Generator.java:327-369), an
 * added player's known-player bit from the viewer's list (GameStateUpdater.java:441-443), offsets by its own
 * {@code DataConversions.getMobPositionOffsets}, through its {@code RSCProtocolEncoder}.
 * The player and NPC update packets read the world's players and NPCs, and are left to the recordings.
 */
@Tag("differential")
class ViewGeneratorDifferentialTest {

    private static final int[] KEYS = {0x0bad_cafe, 7, -11, 0x7fff_ffff};
    private static final String OUT = "com.openrsc.server.net.rsc.struct.outgoing.";

    private static Reference ref;

    @BeforeAll
    static void load() throws Exception {
        Assumptions.assumeTrue(Reference.jar() != null, "no server.referenceJar");
        ref = new Reference(Reference.jar());
    }

    @AfterAll
    static void close() throws Exception {
        if (ref != null) {
            ref.close();
        }
    }

    private final Random r = new Random(1235);
    private Fam revision;
    private ViewGenerator mine;
    private ReferenceGenerator theirs;

    /** A family's layout and the widths of its viewer's x, an added NPC's index and its id. */
    record Fam(String name, int version, ViewGenerator.Layout layout, int xBits, int indexBits, int idBits) {
        @Override
        public String toString() {
            return name;
        }
    }

    static List<Fam> families() {
        List<Fam> out = new ArrayList<>();
        out.add(new Fam("69", 69, fastrsc.server.protocol.rev69.Revision.layout(), 10, 12, 10));
        for (Revision r : Revision.values()) {
            out.add(new Fam(r.name(), r.version(), r.layout(), r == Revision.R177 ? 11 : 10, r == Revision.R177 ? 12 : 11,
                    r == Revision.R115 ? 8 : r == Revision.R140 ? 9 : 10));
        }
        return out;
    }

    private void family(Fam rev) {
        revision = rev;
        mine = new ViewGenerator(null, rev.layout());
        theirs = new ReferenceGenerator(ref, rev.version(), KEYS);
    }

    /** A (value, bits) pair of a {@code MobsUpdateStruct}. */
    private static AbstractMap.SimpleEntry<Integer, Integer> bits(int value, int n) {
        return new AbstractMap.SimpleEntry<>(value, n);
    }

    /** The reference's offset of {@code d} tiles. */
    private int offset(int d) {
        Object a = ref.make("com.openrsc.server.model.Point", 1000 + d, 2000 - d);
        Object b = ref.make("com.openrsc.server.model.Point", 1000, 2000);
        byte[] o = (byte[]) ref.callStatic("com.openrsc.server.util.rsc.DataConversions", "getMobPositionOffsets", a, b);
        return o[0];
    }

    @ParameterizedTest
    @MethodSource("families")
    void mobPacketsAreTheReferences(Fam rev) {
        family(rev);
        Player viewer = new Player("viewer", 1L, 18, 14);
        for (int round = 0; round < 400; round++) {
            viewer.knownPlayersCount = r.nextInt(60);
            viewer.knownPlayerPids = new int[500];
            for (int i = 0; i < viewer.knownPlayersCount; i++) {
                viewer.knownPlayerPids[i] = r.nextInt(2048);
            }
            boolean npcs = round % 2 == 1;
            Outbox o = outbox();
            List<AbstractMap.SimpleEntry<Integer, Integer>> want = new ArrayList<>();
            int known = r.nextInt(npcs ? 40 : 256);
            if (npcs) {
                mine.npcsBegin(o, known);
                want.add(bits(known, 8));
            } else {
                int x = r.nextInt(2048);
                int y = r.nextInt(8192);
                int sprite = r.nextInt(10);
                int xBits = rev.xBits();
                x &= (1 << xBits) - 1;
                y &= (1 << (xBits + 2)) - 1;
                mine.playersBegin(o, x, y, sprite, known);
                want.add(bits(x, xBits));
                want.add(bits(y, xBits + 2));
                want.add(bits(sprite, 4));
                want.add(bits(known, 8));
            }
            for (int i = 0; i < known; i++) {
                switch (r.nextInt(npcs ? 4 : 3)) {
                    case 0 -> {
                        mine.kept(o);
                        want.add(bits(0, 1));
                    }
                    case 1 -> {
                        int sprite = r.nextInt(10);
                        mine.turned(o, sprite);
                        want.add(bits(1, 1));
                        want.add(bits(1, 1));
                        want.add(bits(sprite, 4));
                    }
                    case 2 -> {
                        mine.removed(o);
                        want.add(bits(1, 1));
                        want.add(bits(1, 1));
                        want.add(bits(3, 2));
                    }
                    default -> {
                        int sprite = r.nextInt(8);
                        mine.moved(o, sprite);
                        want.add(bits(1, 1));
                        want.add(bits(0, 1));
                        want.add(bits(sprite, 3));
                    }
                }
            }
            for (int i = r.nextInt(30); i > 0; i--) {
                int dx = r.nextInt(31) - 15;
                int dy = r.nextInt(31) - 15;
                int sprite = r.nextInt(10);
                if (npcs) {
                    int indexBits = rev.indexBits();
                    int idBits = rev.idBits();
                    int index = r.nextInt(1 << indexBits);
                    int id = r.nextInt(1 << idBits);
                    mine.npcAdded(o, index, dx, dy, sprite, id);
                    want.add(bits(index, indexBits));
                    want.add(bits(offset(dx), 5));
                    want.add(bits(offset(dy), 5));
                    want.add(bits(sprite, 4));
                    want.add(bits(id, idBits));
                } else {
                    int index = r.nextBoolean() && viewer.knownPlayersCount > 0
                            ? viewer.knownPlayerPids[r.nextInt(viewer.knownPlayersCount)] : r.nextInt(2048);
                    mine.playerAdded(o, viewer, index, dx, dy, sprite);
                    want.add(bits(index, 11));
                    want.add(bits(offset(dx), 5));
                    want.add(bits(offset(dy), 5));
                    want.add(bits(sprite, 4));
                    want.add(bits(viewer.knownPlayer(index) ? 1 : 0, 1));
                }
            }
            mine.mobsEnd(o);
            Object s = ref.make(OUT + "MobsUpdateStruct");
            Reference.set(s, "mobs", want);
            assertSame(npcs ? "SEND_NPC_COORDS" : "SEND_PLAYER_COORDS", s, o, "round " + round);
        }
    }

    @ParameterizedTest
    @MethodSource("families")
    void handlerPacketsAreTheReferences(Fam rev) {
        family(rev);
        for (int round = 0; round < 600; round++) {
            Outbox o = outbox();
            List<Object> want = new ArrayList<>();
            int kind = round % 3;
            String opcode = kind == 0 ? "SEND_SCENERY_HANDLER" : kind == 1 ? "SEND_BOUNDARY_HANDLER" : "SEND_GROUND_ITEM_HANDLER";
            if (kind == 0) {
                mine.sceneryBegin(o);
            } else if (kind == 1) {
                mine.boundariesBegin(o);
            } else {
                mine.itemsBegin(o);
            }
            for (int i = r.nextInt(70); i > 0; i--) {
                int id = r.nextInt(1300);
                int dx = r.nextInt(255) - 127;
                int dy = r.nextInt(255) - 127;
                int direction = r.nextInt(8);
                boolean removal = r.nextInt(3) == 0;
                switch (kind) {
                    case 0 -> {
                        if (removal) {
                            mine.sceneryRemoved(o, dx, dy, direction);
                            id = 60000;
                        } else {
                            mine.sceneryAdded(o, id, dx, dy, direction);
                        }
                        want.add(ref.make("com.openrsc.server.external.GameObjectLoc", id, dx, dy, direction, 0));
                    }
                    case 1 -> {
                        mine.boundaryAdded(o, id, dx, dy, direction);
                        want.add(ref.make("com.openrsc.server.external.GameObjectLoc", id, dx, dy, direction, 1));
                    }
                    default -> {
                        int way = r.nextInt(3);
                        boolean noted = r.nextBoolean();
                        if (way == 0) {
                            mine.itemAdded(o, id, dx, dy, noted);
                            want.add(ref.make("com.openrsc.server.external.ItemLoc", id, dx, dy, 0, 0));
                        } else if (way == 1) {
                            mine.itemRemoved(o, id, dx, dy, noted);
                            want.add(ref.make("com.openrsc.server.external.ItemLoc", id + 32768, dx, dy, 0, 0));
                        } else {
                            mine.itemOutOfRange(o, id, dx, dy, noted);
                            want.add(ref.make("com.openrsc.server.external.ItemLoc", id, dx, dy, 0, -1));
                        }
                    }
                }
            }
            mine.handlerEnd(o, true);
            Object s = ref.make(OUT + (kind == 2 ? "GroundItemsUpdateStruct" : "GameObjectsUpdateStruct"));
            Reference.set(s, "objects", want);
            assertSame(opcode, s, o, "round " + round);
        }
    }

    /** A boundary removal, and a handler with no change, send nothing (GameStateUpdater.java:1186-1221, :1250-1252). */
    @ParameterizedTest
    @MethodSource("families")
    void anUnchangedHandlerAndABoundaryRemovalSendNothing(Fam rev) {
        family(rev);
        Outbox o = outbox();
        mine.boundariesBegin(o);
        assertEquals(false, mine.boundaryRemoved(o, 1, 2, 3));
        mine.handlerEnd(o, false);
        assertEquals("nothing", hex(o.take()));
    }

    @ParameterizedTest
    @MethodSource("families")
    void locationClearsAreTheReferences(Fam rev) {
        family(rev);
        for (int round = 0; round < 100; round++) {
            Outbox o = outbox();
            List<Object> want = new ArrayList<>();
            mine.clearsBegin(o);
            for (int i = r.nextInt(20) + 1; i > 0; i--) {
                int dx = r.nextInt(4000) - 2000;
                int dy = r.nextInt(8000) - 4000;
                mine.clear(o, dx, dy);
                want.add(ref.make("com.openrsc.server.model.Point", dx, dy));
            }
            mine.clearsEnd(o);
            Object s = ref.make(OUT + "ClearLocationsStruct");
            Reference.set(s, "points", want);
            assertSame("SEND_REMOVE_WORLD_ENTITY", s, o, "round " + round);
        }
        Outbox o = outbox();
        mine.appearanceKeepalive(o);
        assertSame("SEND_APPEARANCE_KEEPALIVE", ref.make(OUT + "NoPayloadStruct"), o, "the keepalive");
    }

    /** The family's outbox; for 69 one whose generator, which no view packet goes through, has no item definitions. */
    private Outbox outbox() {
        if (revision.version() == 69) {
            return ReferenceGenerator.plainOutbox(69, new fastrsc.server.protocol.rev69.Generator(id -> false, id -> false));
        }
        return ReferenceGenerator.outbox(revision.version(), KEYS);
    }

    private void assertSame(String opcode, Object struct, Outbox o, String what) {
        Reference.call(struct, "setOpcode", ref.enumValue("com.openrsc.server.net.rsc.enums.OpcodeOut", opcode));
        Object packet = Reference.call(theirs.generator(), "generate", struct, theirs.player());
        assertEquals(hex(ReferenceGenerator.encode(theirs.channel(), packet)), hex(o.take()), revision + " " + what);
    }

    private static String hex(byte[] b) {
        return b.length == 0 ? "nothing" : HexFormat.of().formatHex(b);
    }
}
