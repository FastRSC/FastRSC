package fastrsc.server.protocol;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.RsaKeys;
import fastrsc.server.net.Frame;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.interfaces.RSAPrivateKey;
import java.security.interfaces.RSAPublicKey;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.TreeMap;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.EnumSource;

/**
 * Every family's decoder ({@link Codecs#decoder}, the path a player's packet takes) against the reference's parser of the
 * same family on malformed packets: seeded mutations (truncated, extended, bytes set to their edges, random flips) of
 * shapes every opcode's cases read (newline and zero-terminated strings, counted offers, shorts at their edges, walks),
 * each through both, under the frame length the decoder hands upstream's parser ({@code Packet.getLength}).
 *
 * <p>Each packet must come out the same on both sides: null on both, a record holding the struct's fields, or a throw on
 * both. A throw skips the rest of the player's tick on both (Server.java:673-685, {@code PlayerTick.guard}) whatever its
 * class, so long as it is an {@code Exception}: upstream's guard catches no {@code Error}, which would end the whole tick
 * for every player (Server.java:758-759). So the reference's throws are tallied by class, and an {@code Error} from either
 * side fails the test.
 */
@Tag("differential")
class MalformedDifferentialTest {

    private static final int SESSION = 0x1357_9bdf;
    private static final int PER_OPCODE = 160;

    private static Reference ref;
    private static BothParsers both;
    private static RsaKeys keys;
    private static JagWords words;

    @BeforeAll
    static void load() throws Exception {
        Assumptions.assumeTrue(Reference.jar() != null, "no server.referenceJar");
        ref = new Reference(Reference.jar());
        both = new BothParsers(ref);
        KeyPairGenerator g = KeyPairGenerator.getInstance("RSA");
        g.initialize(512);
        KeyPair pair = g.generateKeyPair();
        keys = new RsaKeys((RSAPublicKey) pair.getPublic(), (RSAPrivateKey) pair.getPrivate());
        both.keys(keys);
        String dir = System.getProperty("server.jagWords",
                System.getProperty("user.home") + "/projects/openrsc/openrsc-upstream/server/conf/server");
        Path conf = Path.of(dir);
        if (Files.exists(conf.resolve("wordsJag.txt"))) {
            words = JagWords.load(conf.getParent().getParent());
            Class<?> util = ref.type("com.openrsc.server.util.rsc.StringUtil");
            Reference.setStatic(util, "goodwordsJag", words.good());
            Reference.setStatic(util, "badwordsJag", words.bad());
        } else {
            words = JagWords.NONE;
        }
    }

    @AfterAll
    static void close() throws Exception {
        if (ref != null) {
            ref.close();
        }
    }

    private record Context(boolean flags) implements ParseContext {
        public boolean loggedIn() {
            return true;
        }

        public boolean duelDeclinable() {
            return false;
        }

        public boolean wantBankNotes() {
            return flags;
        }

        public boolean wantDropX() {
            return flags;
        }

        public boolean wantEquipmentTab() {
            return flags;
        }

        public byte[] decryptRsa(byte[] block) {
            return keys.decrypt(block);
        }

        public int sessionId() {
            return SESSION;
        }

        public JagWords jagWords() {
            return words;
        }
    }

    private static String parserClass(ClientProfile.Family f) {
        String version = switch (f) {
            case CUSTOM -> "Custom";
            default -> f.name().substring(1);
        };
        return "com.openrsc.server.net.rsc.parsers.impl.Payload" + version + "Parser";
    }

    /** A custom or u16 frame's buffer holds the payload alone; an authentic one-byte length's holds the opcode too. */
    private static boolean payloadOnly(ClientProfile.Family f) {
        return f == ClientProfile.Family.CUSTOM || Codecs.framing(f) == Codecs.Framing.U16;
    }

    @ParameterizedTest
    @EnumSource(ClientProfile.Family.class)
    void malformed_packets_come_out_as_the_reference_has_them(ClientProfile.Family family) {
        Object parser = ref.make(parserClass(family));
        Decoder decoder = Codecs.decoder(family);
        Random random = new Random(0x5eed ^ family.ordinal());
        Map<String, Integer> theirThrows = new TreeMap<>();
        Map<String, Integer> myThrows = new TreeMap<>();
        List<String> failures = new ArrayList<>();
        int compared = 0;
        int threw = 0;
        int read = 0;
        for (boolean flags : new boolean[] {false, true}) {
            Context c = new Context(flags);
            Object player = ref.player(true, flags, flags, flags);
            Reference.set(player, "sessionId", SESSION);
            for (int op = 0; op < 256; op++) {
                for (byte[] p : mutations(shapes(random), random)) {
                    int length = payloadOnly(family) || p.length + 1 >= 160 ? p.length : p.length + 1;
                    Object packet = payloadOnly(family) ? ref.packetCustom(op, p) : ref.packet235(op, p);
                    Object theirs = null;
                    Throwable theirError = null;
                    try {
                        theirs = Reference.call(parser, "parse", packet, player);
                    } catch (Reference.Thrown e) {
                        theirError = e.getCause();
                    }
                    Inbound mine = null;
                    Throwable myError = null;
                    try {
                        mine = decoder.decode(new Frame(op, p.clone(), 0, true, length), c);
                    } catch (Throwable e) {
                        myError = e;
                    }
                    if ((family == ClientProfile.Family.R38 || family == ClientProfile.Family.R69) && mine instanceof Inbound.Friend f
                            && f.op() == Inbound.Op.SOCIAL_SEND_PRIVATE_MESSAGE && p.length > 8 && p[8] < 0) {
                        // A length of 128 or more, read unsigned: a deliberate deviation (design §2, U50), rev69.PrivateMessageTest.
                        continue;
                    }
                    compared++;
                    String failure = null;
                    if (theirError instanceof Error || myError instanceof Error) {
                        failure = "an Error, which upstream's guard does not catch: reference " + theirError + ", fastrsc " + myError;
                    } else if (theirError != null || myError != null) {
                        if (theirError != null && myError != null) {
                            threw++;
                            theirThrows.merge(theirError.getClass().getSimpleName(), 1, Integer::sum);
                            myThrows.merge(myError.getClass().getSimpleName(), 1, Integer::sum);
                        } else {
                            failure = theirError != null ? "the reference threw " + theirError + ", fastrsc read " + mine
                                    : "fastrsc threw " + myError + ", the reference read " + (theirs == null ? "null" : theirs.getClass().getSimpleName());
                        }
                    } else if (theirs == null || mine == null) {
                        if (theirs != null || mine != null) {
                            failure = "the reference read " + (theirs == null ? "null" : theirs.getClass().getSimpleName()) + ", fastrsc " + mine;
                        }
                    } else {
                        List<BothParsers.Difference> d = both.differences(theirs, mine);
                        if (!d.isEmpty()) {
                            failure = d.toString();
                        } else {
                            read++;
                        }
                    }
                    if (failure != null) {
                        if (failures.size() < 40) {
                            failures.add(family + " opcode " + op + " flags " + flags + " payload " + hex(p) + ": " + failure);
                        } else if (failures.size() == 40) {
                            failures.add("...");
                        }
                    }
                }
            }
        }
        System.out.printf("%s: %d malformed packets compared, %d read into a record, %d thrown on both; the reference threw %s, "
                + "fastrsc %s%n", family, compared, read, threw, theirThrows, myThrows);
        failures.forEach(System.out::println);
        assertTrue(failures.isEmpty(), failures.size() + " differences, the first above");
    }

    /**
     * The custom client's interface options (199), every index and sub-option byte with tails of each shape the cases
     * read, so the sub-options random mutation does not reach (OpenPK's presets, 14 to 18, read no amount) are covered.
     */
    @org.junit.jupiter.api.Test
    void every_interface_option_and_sub_option_reads_as_the_reference_reads_it() {
        ClientProfile.Family family = ClientProfile.Family.CUSTOM;
        Object parser = ref.make(parserClass(family));
        Decoder decoder = Codecs.decoder(family);
        Context c = new Context(true);
        Object player = ref.player(true, true, true, true);
        Reference.set(player, "sessionId", SESSION);
        byte[][] tails = {
            {},
            {0, 0, 0, 5},
            {(byte) 0x80, 0, 0, 0},
            {0, 0, 0, 5, 0, 0, 0, 7, 0, 0, 0, 9},
            concat("Zezima".getBytes(StandardCharsets.ISO_8859_1), new byte[] {10}, "Tag".getBytes(StandardCharsets.ISO_8859_1),
                    new byte[] {10, 0, 0, 0, 3}),
        };
        List<String> failures = new ArrayList<>();
        int read = 0;
        for (int index = -1; index <= 15; index++) {
            for (int value = -2; value <= 20; value++) {
                for (byte[] tail : tails) {
                    byte[] p = concat(new byte[] {(byte) index, (byte) value}, tail);
                    Object theirs = null;
                    Throwable theirError = null;
                    try {
                        theirs = Reference.call(parser, "parse", ref.packetCustom(199, p), player);
                    } catch (Reference.Thrown e) {
                        theirError = e.getCause();
                    }
                    Inbound mine = null;
                    Throwable myError = null;
                    try {
                        mine = decoder.decode(new Frame(199, p.clone(), 0, true, p.length), c);
                    } catch (Throwable e) {
                        myError = e;
                    }
                    String failure = null;
                    if (theirError instanceof Error || myError instanceof Error) {
                        failure = "an Error: reference " + theirError + ", fastrsc " + myError;
                    } else if ((theirError == null) != (myError == null)) {
                        failure = theirError != null ? "the reference threw " + theirError + ", fastrsc read " + mine
                                : "fastrsc threw " + myError + ", the reference read " + theirs;
                    } else if (theirError == null) {
                        List<BothParsers.Difference> d = both.differences(theirs, mine);
                        if (!d.isEmpty()) {
                            failure = d.toString();
                        } else {
                            read++;
                        }
                    }
                    if (failure != null && failures.size() < 40) {
                        failures.add("199 payload " + hex(p) + ": " + failure);
                    }
                }
            }
        }
        failures.forEach(System.out::println);
        assertTrue(read > 0, "some options read");
        assertTrue(failures.isEmpty(), failures.size() + " differences, the first above");
    }

    /** What the cases read, as raw shapes: strings, counted offers, shorts and ints at their edges, walks, plain bytes. */
    private static List<byte[]> shapes(Random r) {
        List<byte[]> out = new ArrayList<>();
        for (int n : new int[] {0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 14, 16, 20, 24}) {
            out.add(random(r, n));
        }
        for (int n : new int[] {40, 100, 158, 159, 160, 161, 300}) {
            out.add(random(r, n));
        }
        for (String s : new String[] {"", "a", "Zezima", "x".repeat(20), "y".repeat(120)}) {
            out.add(concat(s.getBytes(StandardCharsets.ISO_8859_1), new byte[] {10}));
            out.add(concat(new byte[] {0}, s.getBytes(StandardCharsets.ISO_8859_1), new byte[] {0}));
            out.add(concat(new byte[] {(byte) s.length()}, s.getBytes(StandardCharsets.ISO_8859_1)));
        }
        for (int count : new int[] {0, 1, 2, 12, 127, -1, -128}) {
            int n = Math.max(0, Math.min(count, 14));
            byte[] b = random(r, 1 + n * 8);
            b[0] = (byte) count;
            out.add(b);
            byte[] six = random(r, 1 + n * 6);
            six[0] = (byte) count;
            out.add(six);
        }
        for (int edge : new int[] {0x0000, 0x7FFF, 0x8000, 0xFFFF}) {
            byte[] e = new byte[12];
            for (int i = 0; i + 1 < e.length; i += 2) {
                e[i] = (byte) (edge >> 8);
                e[i + 1] = (byte) edge;
            }
            out.add(e);
        }
        for (int steps : new int[] {0, 1, 2, 25, 60}) {
            out.add(random(r, 4 + steps * 2));
        }
        return out;
    }

    /** Each shape and a seeded sample of its mutations: cut, extended, bytes set to an edge, a few flips. */
    private static List<byte[]> mutations(List<byte[]> shapes, Random r) {
        List<byte[]> out = new ArrayList<>();
        int[] edges = {0x00, 0x01, 0x0A, 0x7F, 0x80, 0xFF};
        while (out.size() < PER_OPCODE) {
            byte[] s = shapes.get(r.nextInt(shapes.size()));
            byte[] m;
            switch (r.nextInt(5)) {
                case 0 -> m = s.length == 0 ? s : Arrays.copyOf(s, r.nextInt(s.length));
                case 1 -> m = concat(s, random(r, 1 + r.nextInt(8)));
                case 2 -> {
                    m = s.clone();
                    if (m.length > 0) {
                        m[r.nextInt(m.length)] = (byte) edges[r.nextInt(edges.length)];
                    }
                }
                case 3 -> {
                    m = s.clone();
                    for (int i = 0; i < 3 && m.length > 0; i++) {
                        m[r.nextInt(m.length)] ^= (byte) (1 << r.nextInt(8));
                    }
                }
                default -> m = s;
            }
            out.add(m);
        }
        return out;
    }

    private static byte[] concat(byte[]... parts) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        for (byte[] p : parts) {
            out.writeBytes(p);
        }
        return out.toByteArray();
    }

    private static byte[] random(Random r, int n) {
        byte[] b = new byte[n];
        r.nextBytes(b);
        return b;
    }

    private static String hex(byte[] b) {
        return b.length > 24 ? java.util.HexFormat.of().formatHex(b, 0, 24) + "... (" + b.length + " B)" : java.util.HexFormat.of().formatHex(b);
    }
}
