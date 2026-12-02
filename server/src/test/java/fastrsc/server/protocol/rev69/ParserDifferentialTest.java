package fastrsc.server.protocol.rev69;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.Logins;
import fastrsc.server.protocol.BothParsers;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.Reference;
import java.io.ByteArrayOutputStream;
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
import org.junit.jupiter.params.provider.ValueSource;

/**
 * {@link Parser} against the reference's {@code Payload69Parser}, and {@code Payload38Parser}, which repeats it and which
 * 38's family is read with: every opcode 0 to 255 under each one's map, each parsing to null on both
 * sides, throwing on both, or into a record holding the struct's op and every one of its fields. The payloads are each
 * op's own shapes (username hashes, chat and commands to a newline, private messages by their length byte, both books'
 * spells and indices past them, offers, known players, the class indices) and for every opcode lengths 0 to 16 of zeros,
 * 0xFF, counting and random bytes, and long ones.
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
    @ValueSource(ints = {69, 38})
    void everyOpcodeReadsAsTheReferenceReadsIt(int version) {
        Random random = new Random(69);
        Object parser = ref.make("com.openrsc.server.net.rsc.parsers.impl.Payload" + version + "Parser");
        List<String> failures = new ArrayList<>();
        int compared = 0;
        int read = 0;
        int threw = 0;
        for (int op = 0; op < 256; op++) {
            Inbound.Op named = Revision.op(op);
            for (byte[] p : payloads(named == null ? null : named.name(), random)) {
                if (named == Inbound.Op.SOCIAL_SEND_PRIVATE_MESSAGE && p.length > 8 && p[8] < 0) {
                    // A length of 128 or more, read unsigned: a deliberate deviation (design §2, U50), PrivateMessageTest.
                    continue;
                }
                Object theirs;
                Throwable theirError = null;
                try {
                    theirs = Reference.call(parser, "parse", ref.packet235(op, p), player);
                } catch (Reference.Thrown e) {
                    theirs = null;
                    theirError = e.getCause();
                }
                Inbound mine;
                RuntimeException myError = null;
                try {
                    mine = Parser.parse(op, p);
                } catch (RuntimeException e) {
                    mine = null;
                    myError = e;
                }
                compared++;
                String failure = null;
                if (theirError != null || myError != null) {
                    if (theirError == null || myError == null) {
                        failure = theirError != null ? "the reference threw " + theirError + ", fastrsc read " + mine
                                : "fastrsc threw " + myError + ", the reference read " + (theirs == null ? "null" : theirs.getClass().getSimpleName());
                    } else {
                        threw++;
                    }
                } else if (theirs == null || mine == null) {
                    if (theirs != mine) {
                        failure = "the reference read " + theirs + ", fastrsc " + mine;
                    }
                } else {
                    List<BothParsers.Difference> d = both.differences(theirs, mine);
                    if (!d.isEmpty()) {
                        failure = d.toString();
                    } else {
                        read++;
                    }
                }
                if (failure != null && failures.size() < 60) {
                    failures.add("opcode " + op + " (" + named + ") payload " + hex(p) + ": " + failure);
                }
            }
        }
        System.out.printf("%d: %d payloads compared, %d read into a record, %d thrown on both sides%n", version, compared, read, threw);
        failures.forEach(System.out::println);
        assertTrue(failures.isEmpty(), failures.size() + " differences, the first above");
    }

    private static final String[] NAMES = {"", "a", "Zezima", "name with space", "x".repeat(12), "9tails"};
    private static final String[] LINES = {"", "a", "hello world", "/command arg", "::tele 1 2", ":single", "//two", "naïve €",
        "z".repeat(80), "w".repeat(150)};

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
        for (int n : new int[] {100, 158, 159, 160, 300}) {
            out.add(random(r, n));
        }
        if (op == null) {
            return out;
        }
        List<Long> hashes = new ArrayList<>();
        for (String name : NAMES) {
            hashes.add(Logins.usernameToHash(name));
        }
        hashes.addAll(List.of(0L, -1L, Long.MIN_VALUE, r.nextLong()));
        switch (op) {
            case "SOCIAL_ADD_FRIEND", "SOCIAL_REMOVE_FRIEND", "SOCIAL_ADD_IGNORE", "SOCIAL_REMOVE_IGNORE" -> {
                for (long h : hashes) {
                    out.add(longBytes(h));
                }
            }
            case "SOCIAL_SEND_PRIVATE_MESSAGE" -> {
                for (long h : hashes) {
                    for (String m : LINES) {
                        byte[] text = m.getBytes(StandardCharsets.ISO_8859_1);
                        for (int length : new int[] {text.length, text.length - 1, text.length + 3, -1, 127, -128}) {
                            out.add(concat(longBytes(h), new byte[] {(byte) length}, text));
                        }
                    }
                    out.add(longBytes(h));
                }
            }
            case "CHAT_MESSAGE", "SEND_DEBUG_INFO" -> {
                for (String m : LINES) {
                    byte[] text = m.getBytes(StandardCharsets.ISO_8859_1);
                    out.add(text);
                    out.add(concat(text, new byte[] {10}));
                    out.add(concat(text, new byte[] {10, 'x', 10}));
                }
            }
            case "CAST_ON_SELF", "PLAYER_CAST_PVP", "CAST_ON_NPC", "CAST_ON_INVENTORY_ITEM", "CAST_ON_BOUNDARY", "CAST_ON_SCENERY",
                    "CAST_ON_LAND", "CAST_ON_GROUND_ITEM" -> {
                for (int target : new int[] {0, 2, 4, 5, 6, 7}) {
                    for (int book : new int[] {0, 1, 2, -1}) {
                        for (int index = -1; index <= 6; index++) {
                            byte[] b = random(r, target + 2);
                            b[target] = (byte) book;
                            b[target + 1] = (byte) index;
                            out.add(b);
                        }
                    }
                }
            }
            case "WALK_TO_POINT", "WALK_TO_ENTITY" -> {
                for (int steps = 0; steps <= 25; steps++) {
                    out.add(random(r, 4 + steps * 2));
                    out.add(random(r, 5 + steps * 2));
                }
            }
            case "PLAYER_ADDED_ITEMS_TO_TRADE_OFFER" -> {
                for (int count : new int[] {0, 1, 2, 3, 12, 127, -1, -128}) {
                    int n = Math.max(count, 0);
                    for (int extra : new int[] {0, -1, 1}) {
                        int len = 1 + n * 4 + extra;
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
            case "PLAYER_APPEARANCE_CHANGE" -> {
                for (int index = -2; index <= 6; index++) {
                    for (int pk : new int[] {0, 1, -1}) {
                        byte[] b = random(r, 10);
                        b[8] = (byte) index;
                        b[9] = (byte) pk;
                        out.add(b);
                    }
                }
            }
            case "GAME_SETTINGS_CHANGED" -> {
                for (int index = -1; index <= 4; index++) {
                    out.add(new byte[] {(byte) index, 1});
                }
            }
            case "CHANGE_PASS" -> {
                out.add("new password        ".getBytes(StandardCharsets.ISO_8859_1));
                out.add("short".getBytes(StandardCharsets.ISO_8859_1));
                out.add("x".repeat(30).getBytes(StandardCharsets.ISO_8859_1));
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
