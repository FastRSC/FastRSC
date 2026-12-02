package fastrsc.server.protocol.rev38;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.protocol.Reference;
import fastrsc.server.protocol.ReferenceGenerator;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * 38's {@link ViewGenerator} against the reference: each random run of mob entries, framed, is byte for byte what
 * {@code Payload38Generator} makes of the bytes and shorts {@code GameStateUpdater} lists for the same entries
 * (GameStateUpdater.java:148-198, :306-382), offsets by its own {@code DataConversions.getMobPositionOffsets}; the clears
 * by index (:283-285, :454-456); the scenery, boundary, ground item and location-clear packets; and
 * {@code AppearanceRetroConverter} for every id. The player and NPC update packets read the world's players and NPCs, and
 * are left to the recordings.
 */
@Tag("differential")
class ViewGeneratorDifferentialTest {

    private static final int[] KEYS = {0, 0, 0, 0};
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

    private final Random r = new Random(38);
    private final ViewGenerator mine = new ViewGenerator(null);
    private ReferenceGenerator theirs;

    private ReferenceGenerator theirs() {
        if (theirs == null) {
            theirs = new ReferenceGenerator(ref, Revision.VERSION, KEYS);
        }
        return theirs;
    }

    /** The reference's offsets of {@code (dx, dy)} tiles. */
    private byte[] offsets(int dx, int dy) {
        Object a = ref.make("com.openrsc.server.model.Point", 1000 + dx, 2000 + dy);
        Object b = ref.make("com.openrsc.server.model.Point", 1000, 2000);
        return (byte[]) ref.callStatic("com.openrsc.server.util.rsc.DataConversions", "getMobPositionOffsets", a, b);
    }

    /** A mob's two entries as upstream lists them (GameStateUpdater.java:163-170, :341-344). */
    private void position(List<Object> want, int index, int dx, int dy, int sprite) {
        byte[] o = offsets(dx, dy);
        int x = o[0];
        int y = o[1];
        want.add((short) (index << 6 | (x & 0x1F) << 1 | (y & 0x1F) >> 4));
        want.add((byte) ((y & 0xF) << 4 | sprite & 0xF));
    }

    @Test
    void mobPacketsAreTheReferences() {
        for (int round = 0; round < 600; round++) {
            boolean npcs = round % 2 == 1;
            Outbox o = outbox();
            List<Object> want = new ArrayList<>();
            if (npcs) {
                mine.npcsBegin(o, r.nextInt(40));
            } else {
                int index = r.nextInt(2048);
                int x = r.nextInt(1 << 16);
                int y = r.nextInt(1 << 16);
                int sprite = r.nextInt(10);
                mine.retroPlayersBegin(o, index, x, y, sprite);
                want.add((short) index);
                want.add((short) x);
                want.add((short) y);
                want.add((byte) sprite);
            }
            for (int i = r.nextInt(60); i > 0; i--) {
                int dx = r.nextInt(31) - 15;
                int dy = r.nextInt(31) - 15;
                int sprite = r.nextInt(10);
                // Past 1023 the index runs out of the short (GameStateUpdater.java:167).
                int index = r.nextInt(r.nextBoolean() ? 1024 : 5000);
                if (npcs) {
                    int id = r.nextInt(800);
                    mine.npcAdded(o, index, dx, dy, sprite, id);
                    position(want, index, dx, dy, sprite);
                    want.add((byte) id);
                } else {
                    mine.playerAdded(o, (Player) null, index, dx, dy, sprite);
                    position(want, index, dx, dy, sprite);
                }
            }
            mine.mobsEnd(o);
            Object s = ref.make(OUT + "MobsUpdateStruct");
            Reference.set(s, "mobsUpdate", want);
            assertSame(npcs ? "SEND_NPC_COORDS" : "SEND_PLAYER_COORDS", s, o, "round " + round);
        }
    }

    @Test
    void clearsAreTheReferences() {
        for (int round = 0; round < 200; round++) {
            boolean npcs = round % 2 == 1;
            int n = 1 + r.nextInt(255);
            int[] indices = new int[256];
            List<Integer> want = new ArrayList<>();
            for (int i = 0; i < n; i++) {
                // An unregistered mob's index is -1 (EntityList.java:116-120).
                indices[i] = r.nextInt(10) == 0 ? -1 : r.nextInt(5000);
                want.add(indices[i]);
            }
            Outbox o = outbox();
            mine.mobsCleared(o, npcs, indices, n);
            Object s = ref.make(OUT + "ClearMobsStruct");
            Reference.set(s, "indices", want);
            assertSame(npcs ? "SEND_REMOVE_WORLD_NPC" : "SEND_REMOVE_WORLD_PLAYER", s, o, "round " + round);
        }
    }

    @Test
    void handlerPacketsAreTheReferences() {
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
                int id = r.nextInt(400);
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
        Outbox o = outbox();
        mine.boundariesBegin(o);
        assertEquals(false, mine.boundaryRemoved(o, 1, 2, 3));
        mine.handlerEnd(o, false);
        assertEquals("nothing", hex(o.take()), "an unchanged handler");
    }

    @Test
    void locationClearsAreTheReferences() {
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
    }

    /** {@code AppearanceRetroConverter.convert} for every id an appearance can hold and some past them. */
    @Test
    void retroAppearanceIdsAreTheConverters() {
        List<String> failures = new ArrayList<>();
        for (int id = -3; id < 600; id++) {
            int theirs = (Integer) ref.callStatic("com.openrsc.server.util.rsc.AppearanceRetroConverter", "convert", id);
            if (theirs != ViewGenerator.retroAppearance(id)) {
                failures.add(id + ": " + theirs + " vs " + ViewGenerator.retroAppearance(id));
            }
        }
        assertTrue(failures.isEmpty(), failures.toString());
    }

    private Outbox outbox() {
        return ReferenceGenerator.outbox(Revision.VERSION, KEYS);
    }

    private void assertSame(String opcode, Object struct, Outbox o, String what) {
        Reference.call(struct, "setOpcode", ref.enumValue("com.openrsc.server.net.rsc.enums.OpcodeOut", opcode));
        Object packet = Reference.call(theirs().generator(), "generate", struct, theirs().player());
        assertEquals(hex(ReferenceGenerator.encode(theirs().channel(), packet)), hex(o.take()), what);
    }

    private static String hex(byte[] b) {
        return b.length == 0 ? "nothing" : HexFormat.of().formatHex(b);
    }
}
