package fastrsc.server.protocol.rev235;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.RsaKeys;
import fastrsc.server.protocol.BothParsers;
import fastrsc.server.protocol.ChatCipher;
import fastrsc.server.protocol.Reference;
import java.io.ByteArrayOutputStream;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.interfaces.RSAPrivateKey;
import java.security.interfaces.RSAPublicKey;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * Both of fastrsc's parsers against the reference's: {@link Parser} against {@code Payload235Parser} and
 * {@link fastrsc.server.protocol.custom.Parser} against {@code PayloadCustomParser}, every opcode 0 to 255 under every
 * combination of the three world flags the parsers read, and the opcodes state resolves (4, 8, 197) logged in and
 * not, with a duel to decline and without. Each packet parses to null on both sides, throws on both, or reads into a
 * record holding the struct's op and every one of its fields.
 *
 * <p>The payloads are each opcode's own shapes in each family (newline and zero-padded strings, walks, offers, the
 * interface options and their sub-options, the RSA-enciphered security blocks under a key pair both sides decrypt
 * with), with their edge values, and for every opcode lengths 0 to 16 of zeros, 0xFF, counting and random bytes, and
 * long ones either side of the two-byte frame length.
 */
@Tag("differential")
class ParserDifferentialTest {

    private static Reference ref;
    private static BothParsers both;
    private static RsaKeys keys;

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
    }

    @AfterAll
    static void close() throws Exception {
        if (ref != null) {
            ref.close();
        }
    }

    @Test
    void everyCustomOpcodeReadsAsTheReferenceReadsIt() {
        run(BothParsers.Family.CUSTOM);
    }

    @Test
    void every235OpcodeReadsAsTheReferenceReadsIt() {
        run(BothParsers.Family.REV235);
    }

    private static void run(BothParsers.Family family) {
        Random r = new Random(235);
        List<String> failures = new ArrayList<>();
        int compared = 0;
        int threw = 0;
        for (int op = 0; op < 256; op++) {
            List<byte[]> shapes = payloads(op, r);
            if (family == BothParsers.Family.CUSTOM) {
                shapes.addAll(customPayloads(op, r));
            }
            boolean stateful = op == 4 || op == 8 || op == 197;
            for (int flags = 0; flags < (stateful ? 32 : 8); flags++) {
                boolean notes = (flags & 1) != 0;
                boolean dropX = (flags & 2) != 0;
                boolean tab = (flags & 4) != 0;
                boolean loggedIn = (flags & 8) == 0;
                boolean declinable = (flags & 16) != 0;
                BothParsers.Context c = new BothParsers.Context(loggedIn, declinable, notes, dropX, tab, keys);
                Object player = both.player(c);
                for (byte[] p : shapes) {
                    BothParsers.Outcome o = both.compare(family, op, p, player, c);
                    compared++;
                    if (o.kind() == BothParsers.Kind.EQUAL) {
                        continue;
                    }
                    if (o.kind() == BothParsers.Kind.BOTH_THREW) {
                        threw++;
                    } else if (failures.size() < 60) {
                        failures.add(family + " opcode " + op + " flags " + flags + " payload " + hex(p) + ": " + o.detailed());
                    } else {
                        failures.add("...");
                        break;
                    }
                }
            }
        }
        System.out.printf("%s: %d payloads compared, %d unreadable by both%n", family, compared, threw);
        failures.forEach(System.out::println);
        assertTrue(failures.isEmpty(), failures.size() + " differences, the first above");
    }

    /** The custom client's own shapes: newline-terminated strings, and every interface option with each sub-option. */
    private static List<byte[]> customPayloads(int op, Random r) {
        List<byte[]> out = new ArrayList<>();
        String[] names = {"", "a", "Zezima", "name with space", "x".repeat(20)};
        switch (op) {
            case 38, 195, 167, 132, 241, 194, 45 -> {
                for (String s : names) {
                    out.add(line(s));
                    out.add(s.getBytes(StandardCharsets.ISO_8859_1));
                    out.add(concat(line(s), new byte[] {9, 9}));
                }
            }
            case 218 -> {
                for (String s : names) {
                    for (String m : new String[] {"", "hi", "Hello there, how are you?", "y".repeat(200)}) {
                        out.add(concat(line(s), ChatCipher.encode(m)));
                    }
                }
            }
            case 206 -> {
                for (String s : names) {
                    out.add(concat(line(s), new byte[] {3, 1}));
                    out.add(concat(line(s), new byte[] {-1}));
                }
            }
            case 25 -> {
                out.add(concat(line(" old "), line("new ")));
                out.add(line("old"));
                out.add(concat(line("old"), "new".getBytes(StandardCharsets.ISO_8859_1)));
            }
            case 208 -> {
                ByteArrayOutputStream b = new ByteArrayOutputStream();
                for (int i = 0; i < 5; i++) {
                    b.writeBytes(line(" question " + i + " "));
                    b.writeBytes(line("An Answer, " + i + "!"));
                }
                out.add(b.toByteArray());
                out.add(Arrays.copyOf(b.toByteArray(), 20));
            }
            case 253 -> {
                out.add(concat(line("full name"), line("UK"), line("a@b.c"), line("x")));
                out.add(concat(line("full name"), line("UK")));
            }
            case 199 -> {
                for (int option = -1; option <= 14; option++) {
                    for (int value = -1; value <= 11; value++) {
                        for (int tail = 0; tail <= 13; tail++) {
                            byte[] b = random(r, 2 + tail);
                            b[0] = (byte) option;
                            b[1] = (byte) value;
                            out.add(b);
                        }
                        out.add(concat(new byte[] {(byte) option, (byte) value}, line("ab"), line("cd"), new byte[] {2, 1}));
                        out.add(concat(new byte[] {(byte) option, (byte) value, 0, 3}, line("ab"), line("cd"), line("ef")));
                        out.add(concat(new byte[] {(byte) option, (byte) value, 1, 2}, line("1234")));
                    }
                }
            }
            default -> {}
        }
        return out;
    }

    private static byte[] line(String s) {
        return concat(s.getBytes(StandardCharsets.ISO_8859_1), new byte[] {10});
    }

    private static List<byte[]> payloads(int op, Random r) {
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
        // Shorts at their edges in every two-byte field.
        for (int edge : new int[] {0x7FFF, 0x8000, 0xFFFF, 0x0001}) {
            byte[] e = new byte[12];
            for (int i = 0; i + 1 < e.length; i += 2) {
                e[i] = (byte) (edge >> 8);
                e[i + 1] = (byte) edge;
            }
            out.add(e);
        }
        String[] names = {"", "a", "Zezima", "name with space", "x".repeat(20), "x".repeat(170)};
        switch (op) {
            case 38, 195, 167, 132, 241 -> {
                for (String s : names) {
                    out.add(quoted(s));
                    out.add(concat(new byte[] {0}, s.getBytes(StandardCharsets.ISO_8859_1)));
                    out.add(concat(new byte[] {1}, s.getBytes(StandardCharsets.ISO_8859_1), new byte[] {0}));
                    out.add(concat(quoted(s), new byte[] {9, 9}));
                }
                out.add(concat(new byte[] {0}, new byte[] {(byte) 0xE9, (byte) 0x80, 'a', 0}));
            }
            case 218 -> {
                for (String s : names) {
                    for (String m : new String[] {"", "hi", "Hello there, how are you?", "y".repeat(200)}) {
                        out.add(concat(quoted(s), ChatCipher.encode(m)));
                    }
                    out.add(quoted(s));
                }
            }
            case 216 -> {
                for (String m : new String[] {"", "a", "hello world", "@red@coloured", "z".repeat(80), "w".repeat(300)}) {
                    out.add(ChatCipher.encode(m));
                }
            }
            case 45 -> {
                for (String s : new String[] {"", "asleep", "word"}) {
                    out.add(concat(new byte[] {0}, quoted(s)));
                    out.add(concat(new byte[] {(byte) 0xFF}, quoted(s)));
                }
            }
            case 206 -> {
                for (String s : names) {
                    out.add(concat(quoted(s), new byte[] {3, 1}));
                    out.add(concat(quoted(s), new byte[] {-1}));
                }
            }
            case 187, 16 -> {
                for (int steps = 0; steps <= 25; steps++) {
                    out.add(random(r, 4 + steps * 2));
                    out.add(random(r, 5 + steps * 2));
                }
            }
            case 33, 46 -> {
                for (int count : new int[] {0, 1, 2, 3, 12, 127, -1, -128}) {
                    int n = Math.max(count, 0);
                    for (int extra : new int[] {0, -1, 1}) {
                        int len = 1 + n * 6 + extra;
                        if (len < 1) {
                            continue;
                        }
                        byte[] b = random(r, len);
                        b[0] = (byte) count;
                        out.add(b);
                    }
                }
            }
            case 25 -> {
                int session = r.nextInt();
                out.add(passwordBlocks(r, session, -1, -1, "oldpassword", "newpassword"));
                out.add(passwordBlocks(r, session, 3, -1, "oldpassword", "newpassword"));
                out.add(passwordBlocks(r, session, -1, 0, "oldpassword", "newpassword"));
                out.add(passwordBlocks(r, session, -1, 5, "a", "b"));
                byte[] whole = passwordBlocks(r, session, -1, -1, "", "x".repeat(20));
                out.add(whole);
                out.add(Arrays.copyOf(whole, whole.length - 3));
            }
            case 208 -> {
                int session = r.nextInt();
                out.add(recovery(r, session, -1, new int[] {5, 7, 8, 14, 0}));
                out.add(recovery(r, session, 2, new int[] {5, 7, 8, 14, 3}));
                out.add(recovery(r, session, -1, new int[] {1, 1, 1, 1, 1}));
                byte[] whole = recovery(r, session, -1, new int[] {20, 20, 20, 20, 20});
                out.add(whole);
                out.add(Arrays.copyOf(whole, whole.length - 10));
            }
            case 253 -> {
                out.add(details("full name", "UK", "a@b.c", "x"));
                out.add(details("", "", "", ""));
                out.add(details("naïve", "UK", "", "x"));
                byte[] cut = details("full name", "UK", "a@b.c", "x");
                out.add(Arrays.copyOf(cut, cut.length - 2));
            }
            case 235 -> {
                for (int n = 7; n <= 10; n++) {
                    out.add(random(r, n));
                }
            }
            default -> {}
        }
        return out;
    }

    /**
     * CHANGE_PASS's six blocks of the old and new password space-padded to 20 and 22, seven characters each: the
     * session in every block, but {@code otherSessionAt}'s; every block 15 bytes once decrypted, but
     * {@code shortAt}'s.
     */
    private static byte[] passwordBlocks(Random r, int session, int otherSessionAt, int shortAt, String old, String next) {
        byte[] text = (pad(old, 20) + pad(next, 22)).getBytes(StandardCharsets.UTF_8);
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        for (int i = 0; i < 6; i++) {
            byte[] block = rsaBlock(r, i == otherSessionAt ? session + 1 : session, Arrays.copyOfRange(text, i * 7, i * 7 + 7), i == shortAt);
            out.write(block.length);
            out.writeBytes(block);
        }
        return out.toByteArray();
    }

    private static byte[] recovery(Random r, int session, int otherSessionAt, int[] answerLengths) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        int block = 0;
        for (int i = 0; i < 5; i++) {
            byte[] q = ("question " + i).getBytes(StandardCharsets.UTF_8);
            out.write(q.length);
            out.writeBytes(q);
            out.write(answerLengths[i]);
            byte[] answer = pad("answer" + i, ((answerLengths[i] + 6) / 7) * 7).getBytes(StandardCharsets.UTF_8);
            for (int j = 0; j < (answerLengths[i] + 6) / 7; j++) {
                byte[] b = rsaBlock(r, block++ == otherSessionAt ? session ^ 1 : session, Arrays.copyOfRange(answer, j * 7, j * 7 + 7), false);
                out.write(b.length);
                out.writeBytes(b);
            }
        }
        return out.toByteArray();
    }

    /** Four nonce bytes, the session, seven characters: 15 bytes, the first kept positive so they decrypt to 15. */
    private static byte[] rsaBlock(Random r, int session, byte[] seven, boolean shortened) {
        byte[] plain = new byte[shortened ? 14 : 15];
        plain[0] = (byte) (1 + r.nextInt(0x7E));
        plain[1] = (byte) r.nextInt();
        plain[2] = (byte) r.nextInt();
        plain[3] = (byte) r.nextInt();
        plain[4] = (byte) (session >> 24);
        plain[5] = (byte) (session >> 16);
        plain[6] = (byte) (session >> 8);
        plain[7] = (byte) session;
        System.arraycopy(seven, 0, plain, 8, Math.min(seven.length, plain.length - 8));
        return new BigInteger(plain).modPow(keys.exponent(), keys.modulus()).toByteArray();
    }

    private static byte[] details(String... four) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        for (String s : four) {
            byte[] b = s.getBytes(StandardCharsets.UTF_8);
            out.write(b.length);
            out.writeBytes(b);
        }
        return out.toByteArray();
    }

    private static String pad(String s, int n) {
        return s.length() >= n ? s.substring(0, n) : s + " ".repeat(n - s.length());
    }

    private static byte[] quoted(String s) {
        return concat(new byte[] {0}, s.getBytes(StandardCharsets.ISO_8859_1), new byte[] {0});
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
