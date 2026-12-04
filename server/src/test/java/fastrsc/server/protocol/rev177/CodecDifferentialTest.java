package fastrsc.server.protocol.rev177;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.net.FrameDecoder;
import fastrsc.server.protocol.Codecs;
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
 * The inbound codec of 115, 140 and 177 against the reference's: {@link FrameDecoder} and {@code RSCProtocolDecoder} on a
 * Netty channel fed the same bytes in the same chunks, a client's login, then its join and its packets with their opcodes
 * in the clear, either length counting the opcode (RSCProtocolDecoder.java:239-306).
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

    // ---- the decoder ----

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

    /** {@code loadingComplete}'s version, and no cipher (LoginPacketHandler.java:381). */
    private void join(Theirs t, int version) {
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

    /** A client's frame of a packet. */
    private static byte[] frame(int opcode, byte[] payload) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        int length = payload.length + 1;
        int wire = opcode;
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
     * The game packets of a client of the family after its join: every opcode it maps and some it does not, empty frames,
     * two-byte lengths, and bytes cut anywhere.
     */
    private static byte[] gameStream(Random r, Revision family) {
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
            out.writeBytes(frame(op, p));
        }
        return out.toByteArray();
    }

    /** A login and a frame in the gap before the join, then the joined client's packets (LoginPacketHandler.java:316-402). */
    @ParameterizedTest
    @EnumSource(Revision.class)
    void aJoinedClientsFramesDecodeAsTheReferencesDo(Revision family) {
        Random r = new Random(177);
        for (int run = 0; run < 30; run++) {
            ByteArrayOutputStream pre = new ByteArrayOutputStream();
            byte[] block = new byte[r.nextInt(2) == 0 ? 70 : 200];
            r.nextBytes(block);
            block[0] = 0;
            block[1] = (byte) family.version();
            pre.writeBytes(frame(run % 2 == 0 ? 0 : 19, block));
            pre.writeBytes(frame(5, new byte[0]));
            byte[] login = pre.toByteArray();
            ByteArrayOutputStream s = new ByteArrayOutputStream();
            s.writeBytes(login);
            s.writeBytes(gameStream(r, family));
            byte[] bytes = s.toByteArray();
            FrameDecoder mine = new FrameDecoder();
            Theirs theirs = theirs();
            List<Seen> a = new ArrayList<>(feed(theirs, login));
            List<Seen> b = new ArrayList<>(feed(mine, login));
            assertEquals(a, b, "the login");
            mine.plain(fastrsc.server.net.FrameReader.Framing.valueOf(Codecs.framing(family.family).name()));
            join(theirs, family.version());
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
