package fastrsc.server.protocol.rev69;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.net.FrameDecoder;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.ClientProfile;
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
import org.junit.jupiter.params.provider.ValueSource;

/**
 * The inbound codec of 69, and of 38 which frames as 69 does, against the reference's: {@link FrameDecoder} and
 * {@code RSCProtocolDecoder} on a Netty channel fed the same bytes in the same chunks, a retro login the custom sniff
 * leaves to the authentic path (RSCProtocolDecoder.java:115-131), 38's by its protocol 5 or 6 (LoginPacketHandler.java:971-1001),
 * then the joined client's u16 frames (:307-324).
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

    private record Seen(int opcode, String payload, int length, int wire) {}

    private static final Seen BROKE = new Seen(-1, "broke", 0, 0);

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

    /** A u16 frame: the length of the opcode and payload, then those. */
    private static byte[] frame(int opcode, byte[] payload) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(payload.length + 1 >> 8);
        out.write(payload.length + 1);
        out.write(opcode);
        out.writeBytes(payload);
        return out.toByteArray();
    }

    /** A client of {@code version} logging in with the protocol short that names it: 5 and 6 for 38 and 39. */
    @ParameterizedTest
    @ValueSource(ints = {69, 38, 39})
    void aJoinedClientsFramesDecodeAsTheReferencesDo(int version) {
        Random r = new Random(version);
        ClientProfile.Family family = ClientProfile.Family.of(version);
        int protocol = version == 38 ? 5 : version == 39 ? 6 : version;
        for (int run = 0; run < 30; run++) {
            byte[] block = new byte[run % 3 == 0 ? 34 : 30];
            r.nextBytes(block);
            block[28] = 0;
            block[29] = (byte) protocol;
            byte[] login = frame(run % 2 == 0 ? 0 : 19, block);
            ByteArrayOutputStream s = new ByteArrayOutputStream();
            s.writeBytes(login);
            int[] mapped = java.util.stream.IntStream.range(0, 256).filter(op -> Revision.op(op) != null || op == 120).toArray();
            for (int i = 0; i < 400; i++) {
                byte[] p = new byte[switch (r.nextInt(5)) {
                    case 0 -> 0;
                    case 1 -> 1 + r.nextInt(4);
                    case 2 -> 158 + r.nextInt(4);
                    case 3 -> 200 + r.nextInt(400);
                    default -> r.nextInt(30);
                }];
                r.nextBytes(p);
                s.writeBytes(frame(mapped[r.nextInt(mapped.length)], p));
            }
            byte[] bytes = s.toByteArray();
            FrameDecoder mine = new FrameDecoder();
            Theirs theirs = theirs();
            List<Seen> a = new ArrayList<>(feed(theirs, login));
            List<Seen> b = new ArrayList<>(feed(mine, login));
            assertEquals(a, b, "the login");
            mine.plain(fastrsc.server.net.FrameReader.Framing.valueOf(Codecs.framing(family).name()));
            Reference.call(Reference.get(theirs.attachment(), "authenticClient"), "set", (short) version);
            int at = login.length;
            while (at < bytes.length) {
                int n = Math.min(bytes.length - at, 1 + r.nextInt(r.nextBoolean() ? 6 : 900));
                byte[] chunk = Arrays.copyOfRange(bytes, at, at + n);
                at += n;
                a.addAll(feed(theirs, chunk));
                b.addAll(feed(mine, chunk));
                assertEquals(a, b, "run " + run + " after " + at + " bytes");
            }
            assertTrue(a.size() > 100, a.size() + " packets");
        }
    }
}
