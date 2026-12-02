package fastrsc.server.protocol.rev203;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.Logins;
import fastrsc.server.protocol.BothParsers;
import fastrsc.server.protocol.ChatCompression;
import fastrsc.server.protocol.Reference;
import java.io.ByteArrayOutputStream;
import java.io.OutputStream;
import java.io.PrintStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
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
 * {@link Parser} against the reference's {@code Payload<version>Parser} for each family from 196 to 203: every opcode 0
 * to 255 under the family's map, each parsing to null on both sides or into a record holding the struct's op and every
 * one of its fields; and {@link Parser#possiblyValid} against the parser's {@code isPossiblyValid} for every opcode and
 * length the decoder asks about.
 *
 * <p>The payloads are each op's own shapes (username hashes, among them 0, negative ones and ones past twelve
 * characters; compressed chat, among it lines that decode past a hundred characters; newline strings; walks; offers;
 * known players), and for every opcode lengths 0 to 16 of zeros, 0xFF, counting and random bytes, and long ones either
 * side of the two-byte frame length.
 */
@Tag("differential")
class ParserDifferentialTest {

    private static Reference ref;
    private static BothParsers both;
    private static Object player;

    @BeforeAll
    static void load() throws Exception {
        Assumptions.assumeTrue(Reference.jar() != null, "no server.referenceJar");
        ref = new Reference(Reference.jar());
        both = new BothParsers(ref);
        player = ref.player(true, false, false, false);
    }

    @AfterAll
    static void close() throws Exception {
        if (ref != null) {
            ref.close();
        }
    }

    @ParameterizedTest
    @EnumSource(Revision.class)
    void everyOpcodeReadsAsTheReferenceReadsIt(Revision r) {
        Random random = new Random(203);
        List<String> failures = new ArrayList<>();
        int compared = 0;
        int read = 0;
        for (int op = 0; op < 256; op++) {
            for (byte[] p : payloads(r.op(op) == null ? null : r.op(op).name(), random)) {
                BothParsers.Outcome o = both.compareLegacy(r, op, p, player);
                compared++;
                if (o.kind() == BothParsers.Kind.EQUAL) {
                    read += Parser.parse(r, op, p) != null ? 1 : 0;
                } else if (failures.size() < 60) {
                    failures.add(r + " opcode " + op + " (" + r.op(op) + ") payload " + hex(p) + ": " + o.detailed());
                }
            }
        }
        System.out.printf("%s: %d payloads compared, %d read into a record%n", r, compared, read);
        failures.forEach(System.out::println);
        assertTrue(failures.isEmpty(), failures.size() + " differences, the first above");
    }

    /** The decoder's question of a one-byte-length frame (RSCProtocolDecoder.java:189-204). */
    @ParameterizedTest
    @EnumSource(Revision.class)
    void theValidityCheckIsTheReferences(Revision r) {
        String cls = "com.openrsc.server.net.rsc.parsers.impl.Payload" + r.name().substring(1) + "Parser";
        PrintStream out = System.out;
        // The reference prints each unknown opcode it is asked about (Payload201Parser.java:78-79).
        System.setOut(new PrintStream(OutputStream.nullOutputStream()));
        try {
            for (int op = 0; op < 256; op++) {
                for (int length = 0; length <= 161; length++) {
                    boolean theirs = (boolean) ref.callStatic(cls, "isPossiblyValid", op, length);
                    assertEquals(theirs, Parser.possiblyValid(r, op, length), r + " opcode " + op + " (" + r.op(op) + ") length " + length);
                }
            }
        } finally {
            System.setOut(out);
        }
    }

    private static final String[] NAMES = {"", "a", "Zezima", "name with space", "x".repeat(12), "y".repeat(20), "9tails", "A_B-C"};
    private static final String[] LINES = {"", "a", "hello world", "Hello there, how are you?", "@red@coloured", "%percent%", "z".repeat(80),
        "w".repeat(150), "naïve €", "1234567890!?.,:;"};

    private static List<byte[]> payloads(String op, Random r) {
        List<byte[]> out = new ArrayList<>();
        for (int n = 0; n <= 16; n++) {
            out.add(new byte[n]);
            byte[] ff = new byte[n];
            Arrays.fill(ff, (byte) 0xFF);
            out.add(ff);
            byte[] counting = new byte[n];
            for (int i = 0; i < n; i++) {
                counting[i] = (byte) (i + 1);
            }
            out.add(counting);
            out.add(random(r, n));
        }
        for (int n : new int[] {100, 158, 159, 160, 161, 300}) {
            out.add(random(r, n));
        }
        for (int edge : new int[] {0x7FFF, 0x8000, 0xFFFF, 0x0001}) {
            byte[] e = new byte[12];
            for (int i = 0; i + 1 < e.length; i += 2) {
                e[i] = (byte) (edge >> 8);
                e[i + 1] = (byte) edge;
            }
            out.add(e);
        }
        if (op == null) {
            return out;
        }
        List<Long> hashes = new ArrayList<>();
        for (String name : NAMES) {
            hashes.add(Logins.usernameToHash(name));
        }
        hashes.addAll(List.of(0L, -1L, Long.MIN_VALUE, Long.MAX_VALUE, 6582952005840035281L, r.nextLong()));
        switch (op) {
            case "SOCIAL_ADD_FRIEND", "SOCIAL_REMOVE_FRIEND", "SOCIAL_ADD_IGNORE", "SOCIAL_REMOVE_IGNORE" -> {
                for (long h : hashes) {
                    out.add(longBytes(h));
                    out.add(concat(longBytes(h), new byte[] {9}));
                }
            }
            case "SOCIAL_SEND_PRIVATE_MESSAGE" -> {
                for (long h : hashes) {
                    for (String m : LINES) {
                        out.add(concat(longBytes(h), ChatCompression.compress(m)));
                    }
                    out.add(longBytes(h));
                    out.add(concat(longBytes(h), random(r, 60)));
                }
            }
            case "CHAT_MESSAGE" -> {
                for (String m : LINES) {
                    out.add(ChatCompression.compress(m));
                }
                for (int n : new int[] {40, 50, 51, 99, 120}) {
                    out.add(random(r, n));
                }
            }
            case "COMMAND", "SLEEPWORD_ENTERED" -> {
                for (String s : LINES) {
                    out.add(concat(s.getBytes(StandardCharsets.ISO_8859_1), new byte[] {10}));
                    out.add(s.getBytes(StandardCharsets.ISO_8859_1));
                    out.add(concat(s.getBytes(StandardCharsets.ISO_8859_1), new byte[] {10, 'x', 10}));
                }
            }
            case "REPORT_ABUSE" -> {
                for (long h : hashes) {
                    for (int reason : new int[] {0, 1, 12, 31, 32, 64, -1}) {
                        out.add(concat(longBytes(h), new byte[] {(byte) reason, 1}));
                    }
                }
            }
            case "WALK_TO_POINT", "WALK_TO_ENTITY" -> {
                for (int steps = 0; steps <= 25; steps++) {
                    out.add(random(r, 4 + steps * 2));
                    out.add(random(r, 5 + steps * 2));
                }
            }
            case "DUEL_OFFER_ITEM", "PLAYER_ADDED_ITEMS_TO_TRADE_OFFER" -> {
                for (int count : new int[] {0, 1, 2, 3, 12, 127, -1, -128}) {
                    int n = Math.max(count, 0);
                    for (int extra : new int[] {0, -1, 1}) {
                        int len = 1 + n * 6 + extra;
                        if (len >= 1) {
                            byte[] b = random(r, len);
                            b[0] = (byte) count;
                            out.add(b);
                        }
                    }
                }
            }
            case "KNOWN_PLAYERS" -> {
                for (int count : new int[] {0, 1, 2, 3, 100, -1, 0x7FFF}) {
                    int n = Math.max(0, Math.min(count, 120));
                    for (int extra : new int[] {0, -2, 1}) {
                        int len = 2 + n * 4 + extra;
                        if (len >= 2) {
                            byte[] b = random(r, len);
                            b[0] = (byte) (count >> 8);
                            b[1] = (byte) count;
                            out.add(b);
                        }
                    }
                }
            }
            case "BANK_WITHDRAW", "BANK_DEPOSIT", "SHOP_BUY", "SHOP_SELL" -> {
                for (int n = 3; n <= 11; n++) {
                    out.add(random(r, n));
                }
            }
            default -> {}
        }
        return out;
    }

    private static byte[] longBytes(long v) {
        return ByteBuffer.allocate(8).putLong(v).array();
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
        return b.length > 24 ? HexFormat.of().formatHex(b, 0, 24) + "... (" + b.length + " B)" : HexFormat.of().formatHex(b);
    }
}
