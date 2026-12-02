package fastrsc.server.protocol.rev203;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.net.FrameDecoder;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Isaac;
import fastrsc.server.protocol.Reference;
import java.io.ByteArrayOutputStream;
import java.io.OutputStream;
import java.io.PrintStream;
import java.lang.reflect.Array;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.EnumSource;

/**
 * The inbound codec of each family from 196 to 203 against the reference's: {@link FrameDecoder} and
 * {@code RSCProtocolDecoder} on a Netty channel fed the same bytes in the same chunks, a client's session id request and
 * login, then its join and its packets under the family's validity check (RSCProtocolDecoder.java:180-214).
 */
@Tag("differential")
class CodecDifferentialTest {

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

    private Object cipher(int[] keys) {
        Object c = ref.make("com.openrsc.server.login.ISAACCipher");
        Reference.call(c, "setKeys", (Object) keys.clone());
        return c;
    }

    // ---- the decoder ----

    private static final int[] KEYS = {0x0102_0304, 0x0506_0708, -0x0a0b_0c0d, 0x7fff_ffff};

    /** The reference's decoder on an embedded channel, and its connection's attachment. */
    private record Theirs(Object channel, Object attachment) {}

    private Theirs theirs() {
        Object handlers = Array.newInstance(ref.type("io.netty.channel.ChannelHandler"), 1);
        Array.set(handlers, 0, ref.make("com.openrsc.server.net.RSCProtocolDecoder"));
        Object channel = ref.make("io.netty.channel.embedded.EmbeddedChannel", handlers);
        Object att = ref.make("com.openrsc.server.net.ConnectionAttachment");
        Object key = Reference.get(ref.bare("com.openrsc.server.net.RSCProtocolDecoder"), "attachment");
        Reference.call(Reference.call(channel, "attr", key), "set", att);
        return new Theirs(channel, att);
    }

    /** {@code loadingComplete}'s cipher pair and version (LoginPacketHandler.java:295-299). */
    private void join(Theirs t, int version) {
        Reference.call(Reference.get(t.attachment(), "ISAAC"), "set", ref.make("com.openrsc.server.net.rsc.ISAACContainer", cipher(KEYS), cipher(KEYS)));
        Reference.call(Reference.get(t.attachment(), "authenticClient"), "set", (short) version);
    }

    /** One decoded packet, as both sides see it: opcode, payload, {@code getLength}, wire bytes. */
    private record Seen(int opcode, String payload, int length, int wire) {}

    private static final Seen BROKE = new Seen(-1, "broke", 0, 0);

    /** Feeds a chunk to the reference; "broke" when its decoder threw. */
    private List<Seen> feed(Theirs t, byte[] chunk) {
        PrintStream out = System.out;
        System.setOut(new PrintStream(OutputStream.nullOutputStream()));
        List<Seen> seen = new ArrayList<>();
        try {
            Reference.call(t.channel(), "writeInbound", (Object) new Object[] {ref.buffer(chunk)});
            for (Object p; (p = Reference.call(t.channel(), "readInbound")) != null; ) {
                seen.add(new Seen((int) Reference.call(p, "getID"), HexFormat.of().formatHex(Reference.readable(Reference.call(p, "getBuffer"))),
                        (int) Reference.call(p, "getLength"), (int) Reference.call(p, "getWireBytes")));
            }
        } catch (Reference.Thrown e) {
            seen.add(BROKE);
        } finally {
            System.setOut(out);
        }
        return seen;
    }

    private static List<Seen> feed(FrameDecoder d, byte[] chunk) {
        List<Seen> seen = new ArrayList<>();
        d.feed(chunk, chunk.length, false, f -> seen.add(new Seen(f.opcode(), HexFormat.of().formatHex(f.payload()), f.length(), f.wireBytes())));
        if (d.broken()) {
            seen.add(BROKE);
        }
        return seen;
    }

    /** A client's frame of a packet, its opcode ISAAC-encoded when {@code isaac} is given. */
    private static byte[] frame(Isaac isaac, int opcode, byte[] payload) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        int length = payload.length + 1;
        int wire = isaac == null ? opcode : isaac.encode(opcode);
        if (length >= 160) {
            out.write(length / 256 + 160);
            out.write(length & 0xFF);
            out.write(wire);
            out.writeBytes(payload);
        } else {
            out.write(length);
            if (payload.length > 0) {
                out.write(payload[payload.length - 1]);
                out.write(wire);
                out.write(payload, 0, payload.length - 1);
            } else {
                out.write(wire);
            }
        }
        return out.toByteArray();
    }

    /**
     * The game packets of a client of the family after its join, framed under the cipher: every opcode it maps and some
     * it does not, valid ones, ones whose length makes the decoder retry with later values, empty frames, two-byte
     * lengths, and bytes cut anywhere.
     */
    private static byte[] gameStream(Random r, Isaac client, Revision family) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        List<Integer> mapped = new ArrayList<>(List.of(2, 5, 255, 120));
        for (int op = 0; op < 256; op++) {
            if (family.op(op) != null) {
                mapped.add(op);
            }
        }
        int[] opcodes = mapped.stream().mapToInt(Integer::intValue).toArray();
        for (int i = 0; i < 400; i++) {
            int op = opcodes[r.nextInt(opcodes.length)];
            int n = switch (r.nextInt(6)) {
                case 0 -> 0;
                case 1 -> 1 + r.nextInt(4);
                case 2 -> 4 + r.nextInt(8);
                case 3 -> 158 + r.nextInt(4);
                case 4 -> 200 + r.nextInt(400);
                default -> r.nextInt(30);
            };
            byte[] p = new byte[n];
            r.nextBytes(p);
            out.writeBytes(frame(client, op, p));
        }
        return out.toByteArray();
    }

    /** The session id request, a login, then the joined client's packets (RSCConnectionHandler.java:76-93). */
    @ParameterizedTest
    @EnumSource(Revision.class)
    void aJoinedClientsFramesDecodeAsTheReferencesDo(Revision family) {
        Random r = new Random(203);
        for (int run = 0; run < 30; run++) {
            Isaac client = new Isaac(KEYS);
            ByteArrayOutputStream pre = new ByteArrayOutputStream();
            pre.writeBytes(frame(null, 32, new byte[] {(byte) r.nextInt(32)}));
            pre.writeBytes(frame(null, run % 2 == 0 ? 0 : 19, new byte[r.nextInt(2) == 0 ? 70 : 200]));
            byte[] login = pre.toByteArray();
            ByteArrayOutputStream s = new ByteArrayOutputStream();
            s.writeBytes(login);
            s.writeBytes(gameStream(r, client, family));
            byte[] bytes = s.toByteArray();
            FrameDecoder mine = new FrameDecoder();
            Theirs theirs = theirs();
            List<Seen> a = new ArrayList<>(feed(theirs, login));
            List<Seen> b = new ArrayList<>(feed(mine, login));
            assertEquals(a, b, "the login");
            mine.authentic(new Isaac(KEYS), Codecs.opcodeCheck(family.family));
            join(theirs, GeneratorDifferentialTest.version(family));
            int at = login.length;
            while (at < bytes.length) {
                int n = Math.min(bytes.length - at, 1 + r.nextInt(r.nextBoolean() ? 6 : 900));
                byte[] chunk = Arrays.copyOfRange(bytes, at, at + n);
                at += n;
                a.addAll(feed(theirs, chunk));
                b.addAll(feed(mine, chunk));
                assertEquals(a, b, family + " run " + run + " after " + at + " bytes");
            }
            assertTrue(a.size() > 100, a.size() + " packets");
        }
    }
}
