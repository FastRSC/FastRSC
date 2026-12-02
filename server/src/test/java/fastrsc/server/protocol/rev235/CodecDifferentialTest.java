package fastrsc.server.protocol.rev235;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.RsaKeys;
import fastrsc.server.net.Frame;
import fastrsc.server.net.FrameDecoder;
import fastrsc.server.protocol.Isaac;
import fastrsc.server.protocol.Reference;
import java.io.ByteArrayOutputStream;
import java.io.OutputStream;
import java.io.PrintStream;
import java.lang.reflect.Array;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.interfaces.RSAPrivateKey;
import java.security.interfaces.RSAPublicKey;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * The 235 inbound codec and the ciphers against the reference's: {@link FrameDecoder} and {@code RSCProtocolDecoder}
 * on a Netty channel fed the same bytes in the same chunks, from a connection not known yet through a 235 client's
 * join; {@link Isaac} against {@code ISAACCipher}; the login block's XTEA and the login pair's RSA against
 * {@code Crypto}.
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

    private static int[][] seeds() {
        Random r = new Random(235);
        List<int[]> out = new ArrayList<>();
        out.add(new int[] {0, 0, 0, 0});
        out.add(new int[] {-1, -1, -1, -1});
        out.add(new int[] {Integer.MIN_VALUE, Integer.MAX_VALUE, 0, 1});
        for (int i = 0; i < 40; i++) {
            out.add(new int[] {r.nextInt(), r.nextInt(), r.nextInt(), r.nextInt()});
        }
        return out.toArray(new int[0][]);
    }

    private Object cipher(int[] keys) {
        Object c = ref.make("com.openrsc.server.login.ISAACCipher");
        Reference.call(c, "setKeys", (Object) keys.clone());
        return c;
    }

    @Test
    void isaacIsTheReferencesStream() {
        for (int[] keys : seeds()) {
            Isaac mine = new Isaac(keys);
            Object theirs = cipher(keys);
            for (int i = 0; i < 3000; i++) {
                assertEquals((int) Reference.call(theirs, "getNextValue"), mine.next(), "value " + i + " of " + Arrays.toString(keys));
            }
        }
    }

    @Test
    void xteaIsTheReferences() {
        Random r = new Random(235);
        for (int n = 0; n <= 80; n++) {
            for (int k = 0; k < 4; k++) {
                byte[] data = new byte[n];
                r.nextBytes(data);
                int[] keys = {r.nextInt(), r.nextInt(), r.nextInt(), r.nextInt()};
                byte[] theirs = (byte[]) ref.callStatic("com.openrsc.server.net.rsc.Crypto", "decryptXTEA", data, 0, n, keys);
                assertArrayEquals(theirs, LoginBlock.decryptXtea(data, keys), n + " bytes");
            }
        }
    }

    @Test
    void rsaIsTheReferences() throws Exception {
        KeyPairGenerator g = KeyPairGenerator.getInstance("RSA");
        g.initialize(512);
        KeyPair pair = g.generateKeyPair();
        RsaKeys keys = new RsaKeys((RSAPublicKey) pair.getPublic(), (RSAPrivateKey) pair.getPrivate());
        Class<?> crypto = ref.type("com.openrsc.server.net.rsc.Crypto");
        Reference.setStatic(crypto, "privateKey", keys.privateKey());
        Random r = new Random(235);
        for (int n = 0; n <= 70; n++) {
            for (int k = 0; k < 6; k++) {
                byte[] block = new byte[n];
                r.nextBytes(block);
                if (k == 0 && n > 0) {
                    block[0] = 0;
                }
                byte[] theirs;
                try {
                    theirs = (byte[]) ref.callStatic("com.openrsc.server.net.rsc.Crypto", "decryptRSA", block, 0, n);
                } catch (Reference.Thrown e) {
                    theirs = null;
                }
                byte[] mine;
                try {
                    mine = keys.decrypt(block);
                } catch (RuntimeException e) {
                    mine = null;
                }
                assertArrayEquals(theirs, mine, n + " bytes");
            }
        }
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

    /** {@code loadingComplete}'s cipher pair and version (LoginPacketHandler.java:209-217). */
    private void join(Theirs t) {
        Reference.call(Reference.get(t.attachment(), "ISAAC"), "set", ref.make("com.openrsc.server.net.rsc.ISAACContainer", cipher(KEYS), cipher(KEYS)));
        Reference.call(Reference.get(t.attachment(), "authenticClient"), "set", (short) 235);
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

    /** A 235 client's frame of a packet, its opcode ISAAC-encoded when {@code isaac} is given. */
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
     * The game packets of a 235 client after its join, framed under the cipher: valid ones, ones whose length makes
     * the decoder retry with later values, empty frames, two-byte lengths, and bytes cut anywhere.
     */
    private static byte[] gameStream(Random r, Isaac client) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        int[] opcodes = {67, 187, 16, 59, 29, 235, 216, 38, 195, 218, 22, 236, 53, 91, 161, 115, 247, 90, 246, 136, 14, 190, 229, 180,
            99, 249, 8, 197, 33, 111, 64, 25, 208, 253, 206, 45, 0, 2, 1, 255, 120};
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

    /** {@code bytes} fed to both in chunks of random sizes, up to the end or where the reference's decoder threw. */
    private void compareStreams(byte[] bytes, Random r) {
        FrameDecoder mine = new FrameDecoder();
        Theirs theirs = theirs();
        int at = 0;
        List<Seen> a = new ArrayList<>();
        List<Seen> b = new ArrayList<>();
        while (at < bytes.length) {
            int n = Math.min(bytes.length - at, 1 + r.nextInt(r.nextBoolean() ? 8 : 700));
            byte[] chunk = Arrays.copyOfRange(bytes, at, at + n);
            at += n;
            a.addAll(feed(theirs, chunk));
            b.addAll(feed(mine, chunk));
            if (!a.equals(b) || a.contains(BROKE)) {
                break;
            }
        }
        assertEquals(a, b, "after " + at + " of " + bytes.length + " bytes");
    }

    @Test
    void aJoinedClientsFramesDecodeAsTheReferencesDo() {
        Random r = new Random(235);
        for (int run = 0; run < 30; run++) {
            Isaac client = new Isaac(KEYS);
            byte[] login = frame(null, run % 2 == 0 ? 0 : 19, new byte[r.nextInt(2) == 0 ? 120 : 200]);
            ByteArrayOutputStream s = new ByteArrayOutputStream();
            s.writeBytes(login);
            s.writeBytes(gameStream(r, client));
            byte[] bytes = s.toByteArray();
            FrameDecoder mine = new FrameDecoder();
            Theirs theirs = theirs();
            List<Seen> a = new ArrayList<>(feed(theirs, login));
            List<Seen> b = new ArrayList<>(feed(mine, login));
            assertEquals(a, b, "the login");
            mine.authentic(new Isaac(KEYS), fastrsc.server.protocol.Codecs.opcodeCheck(fastrsc.server.protocol.ClientProfile.Family.R235));
            join(theirs);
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

    @Test
    void aConnectionNotKnownYetDecodesAsTheReferencesDoes() {
        Random r = new Random(235);
        List<byte[]> streams = new ArrayList<>();
        // A custom client: its config request, then a login and frames of a u16 length.
        ByteArrayOutputStream custom = new ByteArrayOutputStream();
        custom.writeBytes(new byte[] {0, 1, 19});
        for (int i = 0; i < 50; i++) {
            int n = r.nextInt(i == 0 ? 80 : 300);
            int op = i == 0 ? 0 : r.nextInt(256);
            custom.write((n + 1) >> 8);
            custom.write(n + 1);
            custom.write(op);
            byte[] p = new byte[n];
            r.nextBytes(p);
            custom.writeBytes(p);
        }
        streams.add(custom.toByteArray());
        // A custom login with no config request first, and a register.
        for (int op : new int[] {0, 2, 19, 5}) {
            for (int n : new int[] {10, 37, 38, 40, 79, 80, 120}) {
                ByteArrayOutputStream c = new ByteArrayOutputStream();
                c.write((n + 1) >> 8);
                c.write(n + 1);
                c.write(op);
                c.writeBytes(new byte[n]);
                c.writeBytes(new byte[] {0, 3, 67, 1, 2});
                streams.add(c.toByteArray());
            }
        }
        // A 235 client's login, in one or two length bytes, and garbage.
        for (int n : new int[] {0, 1, 2, 100, 158, 159, 300}) {
            streams.add(frame(null, 0, new byte[n]));
            streams.add(frame(null, 19, new byte[n]));
        }
        for (int i = 0; i < 60; i++) {
            byte[] g = new byte[1 + r.nextInt(i < 30 ? 6 : 400)];
            r.nextBytes(g);
            if (i % 3 == 0) {
                g[0] = 0;
            }
            if (i % 5 == 0 && g.length > 1) {
                g[1] = 1;
            }
            streams.add(g);
        }
        for (byte[] s : streams) {
            compareStreams(s, r);
        }
    }
}
