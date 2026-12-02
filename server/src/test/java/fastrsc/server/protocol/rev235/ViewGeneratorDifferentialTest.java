package fastrsc.server.protocol.rev235;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.protocol.Isaac;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.protocol.Reference;
import java.lang.reflect.Array;
import java.util.AbstractMap;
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
 * {@link ViewGenerator}'s mob, scenery, boundary, ground item and location-clear packets against the reference: each
 * random run of entries, framed and ISAAC-encoded, is byte for byte what the reference's {@code Payload235Generator}
 * makes of the struct {@code GameStateUpdater} fills for the same entries (GameStateUpdater.java:144-287, :289-457,
 * :1048-1273), offsets by its own {@code DataConversions.getMobPositionOffsets}, through its {@code RSCProtocolEncoder}.
 * The player and NPC update packets read the world's players and NPCs, and are left to the recordings.
 */
@Tag("differential")
class ViewGeneratorDifferentialTest {

    private static final int[] KEYS = {0x0bad_cafe, 7, -11, 0x7fff_ffff};
    private static final String OUT = "com.openrsc.server.net.rsc.struct.outgoing.";

    private static Reference ref;
    private static Object generator;
    private static Object player;

    @BeforeAll
    static void load() throws Exception {
        Assumptions.assumeTrue(Reference.jar() != null, "no server.referenceJar");
        ref = new Reference(Reference.jar());
        generator = ref.make("com.openrsc.server.net.rsc.generators.impl.Payload235Generator");
        player = ref.player(true, false, false, false);
    }

    @AfterAll
    static void close() throws Exception {
        if (ref != null) {
            ref.close();
        }
    }

    private final Random r = new Random(1235);
    private final ViewGenerator mine = new ViewGenerator(null);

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

    @Test
    void mobPacketsAreTheReferences() {
        for (int round = 0; round < 400; round++) {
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
                mine.playersBegin(o, x, y, sprite, known);
                want.add(bits(x, 11));
                want.add(bits(y, 13));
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
                    int index = r.nextInt(5000);
                    int id = r.nextInt(794);
                    mine.npcAdded(o, index, dx, dy, sprite, id);
                    want.add(bits(index, 12));
                    want.add(bits(offset(dx), 5));
                    want.add(bits(offset(dy), 5));
                    want.add(bits(sprite, 4));
                    want.add(bits(id, 10));
                } else {
                    int index = r.nextInt(2048);
                    mine.playerAdded(o, null, index, dx, dy, sprite);
                    want.add(bits(index, 11));
                    want.add(bits(offset(dx), 5));
                    want.add(bits(offset(dy), 5));
                    want.add(bits(sprite, 4));
                }
            }
            mine.mobsEnd(o);
            Object s = ref.make(OUT + "MobsUpdateStruct");
            Reference.set(s, "mobs", want);
            assertSame(npcs ? "SEND_NPC_COORDS" : "SEND_PLAYER_COORDS", s, o, "round " + round);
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
    @Test
    void anUnchangedHandlerAndABoundaryRemovalSendNothing() {
        Outbox o = outbox();
        mine.boundariesBegin(o);
        assertEquals(false, mine.boundaryRemoved(o, 1, 2, 3));
        mine.handlerEnd(o, false);
        assertEquals("nothing", hex(o.take()));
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
        Outbox o = outbox();
        mine.appearanceKeepalive(o);
        assertSame("SEND_APPEARANCE_KEEPALIVE", ref.make(OUT + "NoPayloadStruct"), o, "the keepalive");
    }

    private static Outbox outbox() {
        Outbox o = new Outbox();
        o.authentic(new Isaac(KEYS), fastrsc.server.protocol.ClientProfile.Family.R235);
        return o;
    }

    private static void assertSame(String opcode, Object struct, Outbox o, String what) {
        Reference.call(struct, "setOpcode", ref.enumValue("com.openrsc.server.net.rsc.enums.OpcodeOut", opcode));
        Object packet = Reference.call(generator, "generate", struct, player);
        assertEquals(hex(encode(channel(), packet)), hex(o.take()), what);
    }

    /** An embedded channel of the reference's encoder, its attachment a 235 client's with a fresh cipher pair. */
    private static Object channel() {
        Object handlers = Array.newInstance(ref.type("io.netty.channel.ChannelHandler"), 1);
        Array.set(handlers, 0, ref.make("com.openrsc.server.net.RSCProtocolEncoder"));
        Object channel = ref.make("io.netty.channel.embedded.EmbeddedChannel", handlers);
        Object att = ref.make("com.openrsc.server.net.ConnectionAttachment");
        Reference.call(Reference.get(att, "authenticClient"), "set", (short) 235);
        Object in = ref.make("com.openrsc.server.login.ISAACCipher");
        Reference.call(in, "setKeys", (Object) KEYS.clone());
        Object out = ref.make("com.openrsc.server.login.ISAACCipher");
        Reference.call(out, "setKeys", (Object) KEYS.clone());
        Reference.call(Reference.get(att, "ISAAC"), "set", ref.make("com.openrsc.server.net.rsc.ISAACContainer", in, out));
        Object key = Reference.get(ref.bare("com.openrsc.server.net.RSCProtocolEncoderMain"), "attachment");
        Reference.call(Reference.call(channel, "attr", key), "set", att);
        return channel;
    }

    private static byte[] encode(Object channel, Object packet) {
        if (packet == null) {
            return new byte[0];
        }
        Reference.call(channel, "writeOutbound", (Object) new Object[] {packet});
        Object buf = Reference.call(channel, "readOutbound");
        return buf == null ? new byte[0] : Reference.readable(buf);
    }

    private static String hex(byte[] b) {
        return b.length == 0 ? "nothing" : HexFormat.of().formatHex(b);
    }
}
