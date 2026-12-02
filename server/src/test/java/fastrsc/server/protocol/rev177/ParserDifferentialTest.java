package fastrsc.server.protocol.rev177;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.Logins;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.protocol.BothParsers;
import fastrsc.server.protocol.ChatCompression;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.JagWords;
import fastrsc.server.protocol.ParseContext;
import fastrsc.server.protocol.Reference;
import java.io.ByteArrayOutputStream;
import java.math.BigInteger;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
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
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.EnumSource;

/**
 * {@link Parser} against the reference's {@code Payload<version>Parser} for 115, 140 and 177: every opcode 0 to 255 under
 * the family's map, each parsing to null on both sides, throwing on both, or into a record holding the struct's op and
 * every one of its fields; and 115's chat code ({@link Chat115}) against the parser's {@code read115RSCString} and the
 * generator's {@code make115ChatMessage}.
 *
 * <p>The payloads are each op's own shapes (username hashes; chat in the family's code, among it lines that decode past a
 * hundred characters; newline strings; walks; offers; known players; security blocks under the reference's RSA pair,
 * held to the player's session id or not), and for every opcode lengths 0 to 16 of zeros, 0xFF, counting and random
 * bytes, and long ones either side of the two-byte frame length. The jag words are the data root's
 * ({@code server.jagWords}, upstream's {@code conf/server} by default), set on both sides.
 */
@Tag("differential")
class ParserDifferentialTest {

    private static final int SESSION = 0x2468_ace0;

    private static Reference ref;
    private static BothParsers both;
    private static Object player;
    private static RsaKeys rsa;
    private static JagWords words;

    @BeforeAll
    static void load() throws Exception {
        Assumptions.assumeTrue(Reference.jar() != null, "no server.referenceJar");
        ref = new Reference(Reference.jar());
        both = new BothParsers(ref);
        KeyPairGenerator g = KeyPairGenerator.getInstance("RSA");
        g.initialize(512);
        KeyPair pair = g.generateKeyPair();
        rsa = new RsaKeys((RSAPublicKey) pair.getPublic(), (RSAPrivateKey) pair.getPrivate());
        both.keys(rsa);
        player = ref.player(true, false, false, false);
        Reference.set(player, "sessionId", SESSION);
        words = jagWords();
        Class<?> util = ref.type("com.openrsc.server.util.rsc.StringUtil");
        Reference.setStatic(util, "goodwordsJag", words.good());
        Reference.setStatic(util, "badwordsJag", words.bad());
    }

    /** The data root's word lists, upstream's checkout's when no {@code server.jagWords} names a directory. */
    static JagWords jagWords() {
        String dir = System.getProperty("server.jagWords",
                System.getProperty("user.home") + "/projects/openrsc/openrsc-upstream/server/conf/server");
        Path conf = Path.of(dir);
        Assumptions.assumeTrue(Files.exists(conf.resolve("wordsJag.txt")), "no jag words at " + dir);
        return JagWords.load(conf.getParent().getParent());
    }

    @AfterAll
    static void close() throws Exception {
        if (ref != null) {
            ref.close();
        }
    }

    private record Context(int sessionId, JagWords jagWords) implements ParseContext {
        public boolean loggedIn() {
            return true;
        }

        public boolean duelDeclinable() {
            return false;
        }

        public boolean wantBankNotes() {
            return false;
        }

        public boolean wantDropX() {
            return false;
        }

        public boolean wantEquipmentTab() {
            return false;
        }

        public byte[] decryptRsa(byte[] block) {
            return rsa.decrypt(block);
        }
    }

    @ParameterizedTest
    @EnumSource(Revision.class)
    void everyOpcodeReadsAsTheReferenceReadsIt(Revision r) {
        Random random = new Random(177);
        Object parser = ref.make("com.openrsc.server.net.rsc.parsers.impl.Payload" + r.version() + "Parser");
        Context c = new Context(SESSION, words);
        List<String> failures = new ArrayList<>();
        int compared = 0;
        int read = 0;
        int threw = 0;
        for (int op = 0; op < 256; op++) {
            for (byte[] p : payloads(r, r.op(op) == null ? null : r.op(op).name(), random)) {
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
                    mine = Parser.parse(r, op, p, c);
                } catch (RuntimeException e) {
                    mine = null;
                    myError = e;
                }
                compared++;
                String failure = null;
                if (theirError != null || myError != null) {
                    if (theirError == null || myError == null) {
                        failure = theirError != null ? "the reference threw " + theirError + ", fastrsc read " + mine
                                : "fastrsc threw " + myError + ", the reference read " + describe(theirs);
                    } else {
                        threw++;
                    }
                } else if (theirs == null || mine == null) {
                    if (theirs != mine) {
                        failure = "the reference read " + describe(theirs) + ", fastrsc " + mine;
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
                    failures.add(r + " opcode " + op + " (" + r.op(op) + ") payload " + hex(p) + ": " + failure);
                }
            }
        }
        System.out.printf("%s: %d payloads compared, %d read into a record, %d thrown on both sides%n", r, compared, read, threw);
        failures.forEach(System.out::println);
        assertTrue(failures.isEmpty(), failures.size() + " differences, the first above");
    }

    /** {@link Chat115#encode} against {@code make115ChatMessage} (Payload115Generator.java:550-673). */
    @Test
    void the115ChatCodeIsTheGenerators() {
        Object generator = ref.make("com.openrsc.server.net.rsc.generators.impl.Payload115Generator");
        Random random = new Random(115);
        List<String> lines = new ArrayList<>(Arrays.asList(LINES));
        for (int i = 0; i < 300; i++) {
            StringBuilder b = new StringBuilder();
            for (int n = random.nextInt(120); n > 0; n--) {
                b.append(random.nextInt(4) == 0 ? " " : WORDY.charAt(random.nextInt(WORDY.length())));
            }
            lines.add(b.toString());
        }
        for (String line : lines) {
            byte[] theirs = (byte[]) Reference.call(generator, "make115ChatMessage", line);
            assertEquals(HexFormat.of().formatHex(theirs), HexFormat.of().formatHex(Chat115.encode(line, Chat115.GENERATOR_WORDS)), line);
        }
    }

    private static final String WORDY = "abcdefghijklmnopqrstuvwxyzABCDEF0123456789!?.,:;()-&*\\'@%£$#";

    private static final String[] NAMES = {"", "a", "Zezima", "name with space", "x".repeat(12), "y".repeat(20), "9tails", "A_B-C"};
    private static final String[] LINES = {"", "a", "hello world", "Hello there, how are you?", "@red@coloured", "@gre@@red@two", "%percent%",
        "z".repeat(80), "w".repeat(150), "naïve €", "1234567890!?.,:;", "i you to me a for the what", "selling iron ore cheap",
        "buy rune armor now plz", "can't won't don't", "shit fuck", "Sh1t F U C K", "cl4ss", "a b c d e f g h i j k l m n o p"};

    /** A message in the family's chat code. */
    private static byte[] chat(Revision r, String m) {
        return r == Revision.R115 ? Chat115.encode(m, Chat115.GENERATOR_WORDS) : ChatCompression.compress(m);
    }

    private static List<byte[]> payloads(Revision rev, String op, Random r) {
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
                        out.add(concat(longBytes(h), chat(rev, m)));
                    }
                    out.add(longBytes(h));
                    out.add(concat(longBytes(h), random(r, 60)));
                }
            }
            case "CHAT_MESSAGE" -> {
                for (String m : LINES) {
                    out.add(chat(rev, m));
                }
                for (int n : new int[] {1, 2, 3, 40, 50, 51, 99, 120}) {
                    out.add(random(r, n));
                }
                for (int code : new int[] {0, 9, 10, 255}) {
                    out.add(new byte[] {(byte) 255, (byte) code, 7, 4, 11, 11, 14});
                }
                out.add(new byte[] {(byte) 255});
                out.add(new byte[] {60});
                out.add(new byte[] {(byte) 254, 89, (byte) 200, 69, (byte) 255});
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
                        out.add(concat(longBytes(h), new byte[] {(byte) reason}));
                    }
                    out.add(longBytes(h));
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
            case "PLAYER_APPEARANCE_CHANGE" -> {
                for (int index = -2; index <= 6; index++) {
                    byte[] b = random(r, 9);
                    b[8] = (byte) index;
                    out.add(b);
                }
            }
            case "GAME_SETTINGS_CHANGED" -> {
                for (int index = -1; index <= 4; index++) {
                    out.add(new byte[] {(byte) index, 1});
                }
            }
            case "CHANGE_PASS" -> {
                for (int bad = -1; bad < 6; bad++) {
                    out.add(blocks(r, 6, "old password20bytes new password22bytes!!".getBytes(StandardCharsets.UTF_8), bad));
                }
            }
            case "SET_RECOVERY" -> {
                for (int bad = -1; bad < 3; bad++) {
                    ByteArrayOutputStream b = new ByteArrayOutputStream();
                    for (int i = 0; i < 5; i++) {
                        byte[] q = ("question " + i).getBytes(StandardCharsets.UTF_8);
                        b.write(q.length);
                        b.writeBytes(q);
                        byte[] answer = ("answer number " + i).getBytes(StandardCharsets.UTF_8);
                        b.write(answer.length);
                        b.writeBytes(blocks(r, (answer.length + 6) / 7, answer, i == 2 ? bad : -1));
                    }
                    out.add(b.toByteArray());
                }
            }
            case "SET_DETAILS" -> {
                ByteArrayOutputStream b = new ByteArrayOutputStream();
                for (String d : new String[] {"name", "Zezima", "e@mail", "x"}) {
                    b.write(d.length());
                    b.writeBytes(d.getBytes(StandardCharsets.UTF_8));
                }
                out.add(b.toByteArray());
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

    /**
     * {@code n} RSA blocks of seven characters of {@code text} each, each 15 bytes: four random, the session id, the seven;
     * block {@code bad} carries another session id.
     */
    private static byte[] blocks(Random r, int n, byte[] text, int bad) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        for (int i = 0; i < n; i++) {
            ByteBuffer plain = ByteBuffer.allocate(15);
            plain.put((byte) (1 + r.nextInt(126)));
            plain.put((byte) r.nextInt()).put((byte) r.nextInt()).put((byte) r.nextInt());
            plain.putInt(i == bad ? SESSION + 1 : SESSION);
            for (int k = 0; k < 7; k++) {
                int at = i * 7 + k;
                plain.put(at < text.length ? text[at] : (byte) ' ');
            }
            byte[] block = new BigInteger(plain.array()).modPow(rsa.exponent(), rsa.modulus()).toByteArray();
            out.write(block.length);
            out.writeBytes(block);
        }
        return out.toByteArray();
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

    private static String describe(Object o) {
        return o == null ? "null" : o.getClass().getSimpleName();
    }

    private static String hex(byte[] b) {
        return b.length > 24 ? HexFormat.of().formatHex(b, 0, 24) + "... (" + b.length + " B)" : HexFormat.of().formatHex(b);
    }
}
