package fastrsc.server.protocol;

import fastrsc.server.login.RsaKeys;
import fastrsc.server.net.Frame;
import fastrsc.server.net.FrameReader;
import fastrsc.server.protocol.ClientProfile.Family;
import fastrsc.server.protocol.rev177.Chat115;
import java.io.IOException;
import java.lang.reflect.Array;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.RecordComponent;
import java.lang.reflect.Type;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Random;
import java.util.Set;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.EnumSource;

/**
 * The vectors the Rust protocol layer is held to ({@code rust/server/tests/protocol.rs}), written by the classes of
 * this package ({@link ProtocolVectors}), a file a family and direction, each gzipped:
 *
 * <ul>
 * <li>{@code inbound-<family>.tsv}: a line a frame through the family's {@link Decoder}, its opcode, the context's
 * flags (1 bank notes, 2 drop X, 4 the equipment tab, 8 not logged in, 16 a duel to decline), the frame's length, its
 * payload, and the record's text, {@code null}, or what was thrown. The payloads are the parser tests' own, for every
 * opcode 0 to 255: all of them for an opcode some payload reads into a record, the first two and the last for the
 * others; a quarter of them for a family whose parser is another's under a different map. A context other than the
 * first has a line only where it reads otherwise. The session id is {@link #SESSION}, the jag words upstream's.
 * <li>{@code outbound-<family>.tsv}: a line a record sent through a fresh outbox in the family's framing (ISAAC keys
 * of zeros), its text and the bytes taken, or what was thrown: {@link GeneratorCases}' records, and six of every
 * record of {@link Outbound} made by reflection, their arrays and lists of one length.
 * <li>{@code outbox-<family>.tsv}: a script of one outbox's calls, the ISAAC cipher carried from frame to frame
 * (keys 1, 2, 3, 4), a line a call and what it returned ({@link Script}).
 * <li>{@code chat.tsv}, {@code profiles.tsv}, {@code codecs.tsv}: the chat codes, each version's {@link ClientProfile},
 * and each family's framing, stream layout, opcode check and ops.
 * </ul>
 */
@Tag("differential")
class RecordVectorsTest {

    static final int SESSION = 0x2468_ace0;
    private static final RsaKeys KEYS = ProtocolVectors.keys();

    private static Reference ref;
    private static JagWords words;

    @BeforeAll
    static void load() throws Exception {
        ref = new Reference(Reference.jar());
        words = fastrsc.server.protocol.rev177.ParserDifferentialTest.jagWords();
    }

    @AfterAll
    static void close() throws Exception {
        if (ref != null) {
            ref.close();
        }
    }

    private record Context(int flags, int sessionId, JagWords jagWords) implements ParseContext {
        public boolean wantBankNotes() {
            return (flags & 1) != 0;
        }

        public boolean wantDropX() {
            return (flags & 2) != 0;
        }

        public boolean wantEquipmentTab() {
            return (flags & 4) != 0;
        }

        public boolean loggedIn() {
            return (flags & 8) == 0;
        }

        public boolean duelDeclinable() {
            return (flags & 16) != 0;
        }

        public byte[] decryptRsa(byte[] block) {
            return KEYS.decrypt(block);
        }
    }

    /** The version a family's outbox and cases are made for. */
    static int version(Family f) {
        return f == Family.CUSTOM ? 10010 : Integer.parseInt(f.name().substring(1));
    }

    private static boolean sibling(Family f) {
        return switch (f) {
            case R196, R198, R199, R201, R202, R140, R38 -> true;
            default -> false;
        };
    }

    private static List<byte[]> payloads(Family f, int op, Random r) {
        switch (f) {
            case CUSTOM: {
                List<byte[]> out = fastrsc.server.protocol.rev235.ParserDifferentialTest.payloads(op, r);
                out.addAll(fastrsc.server.protocol.rev235.ParserDifferentialTest.customPayloads(op, r));
                return out;
            }
            case R235:
                return fastrsc.server.protocol.rev235.ParserDifferentialTest.payloads(op, r);
            case R196, R198, R199, R201, R202, R203: {
                Inbound.Op named = fastrsc.server.protocol.rev203.Revision.of(f).op(op);
                return fastrsc.server.protocol.rev203.ParserDifferentialTest.payloads(named == null ? null : named.name(), r);
            }
            case R115, R140, R177: {
                fastrsc.server.protocol.rev177.Revision rev = fastrsc.server.protocol.rev177.Revision.of(f);
                Inbound.Op named = rev.op(op);
                return fastrsc.server.protocol.rev177.ParserDifferentialTest.payloads(rev, named == null ? null : named.name(), r);
            }
            default: {
                Inbound.Op named = fastrsc.server.protocol.rev69.Revision.op(op);
                return fastrsc.server.protocol.rev69.ParserDifferentialTest.payloads(named == null ? null : named.name(), r);
            }
        }
    }

    private static int seed(Family f) {
        return switch (f) {
            case CUSTOM, R235 -> 235;
            case R196, R198, R199, R201, R202, R203 -> 203;
            case R115, R140, R177 -> 177;
            default -> 69;
        };
    }

    private static String read(Decoder d, int op, byte[] p, int length, Context c) {
        try {
            return ProtocolVectors.text(d.decode(new Frame(op, p, 0, false, length, (FrameReader.Head) null), c));
        } catch (RuntimeException e) {
            return ProtocolVectors.thrown(e);
        }
    }

    @ParameterizedTest
    @EnumSource(Family.class)
    void inbound(Family f) throws IOException {
        Decoder d = Codecs.decoder(f);
        Random r = new Random(seed(f));
        boolean flagged = f == Family.CUSTOM || f == Family.R235;
        StringBuilder out = new StringBuilder();
        for (int op = 0; op < 256; op++) {
            List<byte[]> shapes = payloads(f, op, r);
            int contexts = !flagged ? 1 : op == 4 || op == 8 || op == 197 ? 32 : 8;
            String[][] results = new String[contexts][shapes.size()];
            boolean reads = false;
            for (int flags = 0; flags < contexts; flags++) {
                Context c = new Context(flags, SESSION, words);
                for (int i = 0; i < shapes.size(); i++) {
                    byte[] p = shapes.get(i);
                    int length = f == Family.R235 && p.length + 1 < 160 ? p.length + 1 : p.length;
                    results[flags][i] = read(d, op, p, length, c);
                    reads |= !results[flags][i].equals("null") && !results[flags][i].startsWith("!");
                }
            }
            for (int flags = 0; flags < contexts; flags++) {
                for (int i = 0; i < shapes.size(); i++) {
                    byte[] p = shapes.get(i);
                    if (!reads && i > 1 && i < shapes.size() - 1) {
                        continue;
                    }
                    if (reads && sibling(f) && i % 4 != op % 4) {
                        continue;
                    }
                    if (flags > 0 && results[flags][i].equals(results[0][i])) {
                        continue;
                    }
                    int length = f == Family.R235 && p.length + 1 < 160 ? p.length + 1 : p.length;
                    out.append(op).append('\t').append(flags).append('\t').append(length).append('\t').append(ProtocolVectors.hex(p))
                            .append('\t').append(results[flags][i]).append('\n');
                }
            }
        }
        ProtocolVectors.check("inbound-" + f + ".tsv", out);
    }

    private static boolean wieldable(int id) {
        return id % 3 == 1;
    }

    private static boolean stackable(int id) {
        return id % 5 == 2 || id == 10;
    }

    /** An outbox in the family's framing, an ISAAC family's under {@code keys}; 69's item definitions are this class's. */
    static Outbox outbox(Family f, int[] keys) {
        Outbox o = new Outbox();
        Codecs.Framing framing = Codecs.framing(f);
        if (framing == Codecs.Framing.ISAAC) {
            o.authentic(new Isaac(keys), f);
        } else if (framing != Codecs.Framing.CUSTOM) {
            o.plain(framing, f == Family.R69 ? new fastrsc.server.protocol.rev69.Generator(RecordVectorsTest::wieldable,
                    RecordVectorsTest::stackable) : Codecs.generator(f, null));
        }
        return o;
    }

    private static final int[] INTS = {0, 1, 2, 3, 7, 10, 100, 127, 128, 255, 256, 1000, 65535, 65536, -1, Integer.MAX_VALUE};
    private static final long[] LONGS = {0, 1, 255, 65536, 13_034_431, 4_000_000_000L, -1, Long.MAX_VALUE};
    private static final String[] STRINGS = {"", "a", "Zezima", "hello world", "@red@coloured", "na\u00efve \u20ac", "z".repeat(80),
        "two\nlines", "10.0.0.1", "w".repeat(300)};
    private static final int[] LENGTHS = {0, 1, 3, 2, 18, 5};

    /** A value of {@code type} for the {@code v}th of a record's cases. */
    private static Object value(Type type, int v, Random r) {
        if (type == int.class) {
            return v == 0 ? 0 : v == 1 ? 1 : INTS[r.nextInt(INTS.length)];
        }
        if (type == long.class) {
            return v == 0 ? 0L : v == 1 ? 1L : LONGS[r.nextInt(LONGS.length)];
        }
        if (type == boolean.class) {
            return v == 0 ? Boolean.FALSE : v == 1 ? Boolean.TRUE : (Boolean) r.nextBoolean();
        }
        if (type == String.class) {
            return v == 0 ? "" : v == 1 ? "a" : STRINGS[r.nextInt(STRINGS.length)];
        }
        if (type == byte[].class) {
            byte[] b = new byte[LENGTHS[v]];
            r.nextBytes(b);
            return b;
        }
        if (type instanceof Class<?> c && c.isArray()) {
            boolean row = c.getComponentType().isArray();
            int n = LENGTHS[v];
            Object a = Array.newInstance(c.getComponentType(), n);
            for (int i = 0; i < n; i++) {
                Array.set(a, i, value(c.getComponentType(), row ? 2 : v, r));
            }
            return a;
        }
        if (type instanceof ParameterizedType p && p.getRawType() == List.class) {
            Type of = p.getActualTypeArguments()[0];
            List<Object> l = new ArrayList<>();
            for (int i = 0; i < LENGTHS[v]; i++) {
                l.add(value(of, of == int[].class ? 2 : v, r));
            }
            return l;
        }
        if (type instanceof Class<?> c && c.isRecord()) {
            return make(c, v, r);
        }
        throw new IllegalArgumentException("no value of " + type);
    }

    /** The components a record's Rust struct holds as an option, which the last case of a record leaves null. */
    private static final Set<String> NULLABLE = Set.of("QuestUpdate.list", "ServerMessageColoured.sender", "ServerMessageColoured.colour",
            "AuctionListing.seller");

    private static Object make(Class<?> c, int v, Random r) {
        RecordComponent[] cs = c.getRecordComponents();
        Object[] values = new Object[cs.length];
        Class<?>[] types = new Class<?>[cs.length];
        for (int i = 0; i < cs.length; i++) {
            types[i] = cs[i].getType();
            values[i] = value(cs[i].getGenericType(), v, r);
            if (v == 5 && NULLABLE.contains(c.getSimpleName() + "." + cs[i].getName())) {
                values[i] = null;
            }
            if (v == 5 && c == Outbound.BankPreset.class && values[i] instanceof List<?> l) {
                List<Object> holed = new ArrayList<>(l);
                for (int k = 1; k < holed.size(); k += 2) {
                    holed.set(k, null);
                }
                values[i] = holed;
            }
        }
        try {
            var made = c.getDeclaredConstructor(types);
            made.setAccessible(true);
            return made.newInstance(values);
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(c.toString(), e);
        }
    }

    /** Six of every record of {@link Outbound} but {@link Outbound.Built}, whose opcode is its own. */
    private static List<Outbound> made() {
        List<Class<?>> types = new ArrayList<>(Arrays.asList(Outbound.class.getPermittedSubclasses()));
        types.sort(Comparator.comparing(Class::getSimpleName));
        Random r = new Random(20261218);
        List<Outbound> out = new ArrayList<>();
        for (Class<?> c : types) {
            if (c == Outbound.Built.class || !c.isRecord()) {
                continue;
            }
            for (int v = 0; v < 6; v++) {
                out.add((Outbound) make(c, v, r));
            }
        }
        for (int op : new int[] {0, 1, 100, 255}) {
            out.add(new Outbound.Built(op, new byte[0]));
            out.add(new Outbound.Built(op, new byte[] {1, 2, 3, (byte) 0xff}));
        }
        return out;
    }

    private static String sent(Family f, Outbound p) {
        try {
            Outbox o = outbox(f, new int[] {0, 0, 0, 0});
            o.send(p);
            return ProtocolVectors.hex(o.take());
        } catch (RuntimeException e) {
            return ProtocolVectors.thrown(e);
        }
    }

    @ParameterizedTest
    @EnumSource(Family.class)
    void outbound(Family f) throws IOException {
        Set<String> lines = new LinkedHashSet<>();
        List<GeneratorCases.Case> cases = new GeneratorCases(ref, f == Family.CUSTOM ? 235 : version(f)).build();
        Set<String> seen = new java.util.HashSet<>();
        for (int i = 0; i < cases.size(); i++) {
            Outbound p = cases.get(i).mine();
            if (p == null) {
                continue;
            }
            boolean first = seen.add(p.getClass().getSimpleName());
            if (sibling(f) && !first && i % 3 != 0) {
                continue;
            }
            lines.add(ProtocolVectors.text(p) + "\t" + sent(f, p));
        }
        for (Outbound p : made()) {
            lines.add(ProtocolVectors.text(p) + "\t" + sent(f, p));
        }
        StringBuilder out = new StringBuilder();
        for (String l : lines) {
            out.append(l).append('\n');
        }
        ProtocolVectors.check("outbound-" + f + ".tsv", out);
    }

    /**
     * One outbox's calls, a line each: {@code send} and a record's text; {@code kept} and a server message's, sent
     * through the script's one {@link Outbox.Kept}; {@code begin} and an opcode; {@code byte}, {@code short},
     * {@code int}, {@code long}, {@code usi} ({@code writeUnsignedShortInt}), {@code ubi} and a number; {@code bytes}
     * and hex; {@code string} and {@code zq} ({@code writeZeroQuoted}) and a quoted string; {@code bits} and
     * {@code value:width} pairs, written between {@code startBits} and {@code finishBits}; {@code end}, {@code cancel},
     * {@code drop}; {@code put}, a position back from the outbox's end and a short; {@code truncate} and a count of
     * bytes to drop; {@code raw} and hex; {@code state}, then the position, the length of the frame begun ({@code -} with none) and whether the outbox is
     * empty; {@code take}, then whether a view update was sent and the bytes. A call that throws ends its line with a
     * tab and what was thrown.
     */
    private static final class Script {
        final StringBuilder out = new StringBuilder();
        final Outbox o;
        final Outbox.Kept kept = new Outbox.Kept();
        boolean begun;

        Script(Outbox o) {
            this.o = o;
        }

        void call(String line, Runnable r) {
            out.append(line);
            try {
                r.run();
            } catch (RuntimeException e) {
                out.append('\t').append(ProtocolVectors.thrown(e));
            }
            out.append('\n');
        }

        void send(Outbound p) {
            call("send\t" + ProtocolVectors.text(p), () -> o.send(p));
            begun = false;
        }

        void kept(Outbound.ServerMessage p) {
            call("kept\t" + ProtocolVectors.text(p), () -> o.send(p, kept));
            begun = false;
        }

        void begin(int opcode) {
            call("begin\t" + opcode, () -> o.begin(opcode));
            begun = true;
        }

        void number(String what, long v) {
            call(what + "\t" + v, () -> {
                switch (what) {
                    case "byte" -> o.writeByte((int) v);
                    case "short" -> o.writeShort((int) v);
                    case "int" -> o.writeInt((int) v);
                    case "long" -> o.writeLong(v);
                    case "usi" -> o.writeUnsignedShortInt((int) v);
                    default -> o.writeUnsignedByteInt((int) v);
                }
            });
        }

        void bytes(byte[] b) {
            call("bytes\t" + ProtocolVectors.hex(b), () -> o.write(b));
        }

        void string(String s) {
            call("string\t" + ProtocolVectors.quote(s), () -> o.writeString(s));
        }

        void zeroQuoted(String s) {
            call("zq\t" + ProtocolVectors.quote(s), () -> o.writeZeroQuoted(s));
        }

        void bits(int... pairs) {
            StringBuilder line = new StringBuilder("bits\t");
            for (int i = 0; i < pairs.length; i += 2) {
                line.append(i > 0 ? "," : "").append(pairs[i]).append(':').append(pairs[i + 1]);
            }
            call(line.toString(), () -> {
                o.startBits();
                for (int i = 0; i < pairs.length; i += 2) {
                    o.writeBits(pairs[i], pairs[i + 1]);
                }
                o.finishBits();
            });
        }

        void end() {
            call("end", o::end);
            begun = false;
        }

        void cancel() {
            call("cancel", o::cancel);
            begun = false;
        }

        void dropFrame() {
            call("drop", o::dropFrame);
        }

        void put(int back, int v) {
            call("put\t" + back + "\t" + v, () -> o.putShort(o.position() - back, v));
        }

        void truncate(int back) {
            call("truncate\t" + back, () -> o.truncate(o.position() - back));
        }

        void raw(byte[] b) {
            call("raw\t" + ProtocolVectors.hex(b), () -> o.raw(b));
        }

        void state() {
            out.append("state\t").append(o.position()).append('\t').append(begun ? String.valueOf(o.frameLength()) : "-").append('\t').append(o.isEmpty()).append('\n');
        }

        void take() {
            boolean view = o.sentViewUpdate();
            out.append("take\t").append(view).append('\t').append(ProtocolVectors.hex(o.take())).append('\n');
        }
    }

    @ParameterizedTest
    @EnumSource(Family.class)
    void outbox(Family f) throws IOException {
        Script s = new Script(outbox(f, new int[] {1, 2, 3, 4}));
        Random r = new Random(4873);
        // The records the family sends: one that throws leaves its frame begun, which no script goes on from.
        List<Outbound> made = new ArrayList<>();
        for (Outbound p : made()) {
            if (!sent(f, p).startsWith("!")) {
                made.add(p);
            }
        }
        s.state();
        s.take();
        // Frames of each payload length around the framings' own boundaries, the cipher carried from one to the next.
        for (int n : new int[] {0, 1, 2, 3, 158, 159, 160, 161, 162, 255, 256, 257, 600, 5000}) {
            s.begin(n & 0xFF);
            byte[] b = new byte[n];
            r.nextBytes(b);
            s.bytes(b);
            s.state();
            s.end();
            if (n % 3 == 0) {
                s.take();
            }
        }
        s.take();
        // Each write.
        s.begin(7);
        for (long v : new long[] {0, 1, 127, 128, 255, 256, -1, 32767, 32768, 65535, 65536, Integer.MAX_VALUE, Integer.MIN_VALUE}) {
            for (String what : new String[] {"byte", "short", "int", "long", "usi", "ubi"}) {
                s.number(what, v);
            }
        }
        s.number("long", Long.MIN_VALUE);
        s.number("long", 0x0102030405060708L);
        for (String text : STRINGS) {
            s.string(text);
            s.zeroQuoted(text);
        }
        s.bits(1, 1, 0, 1, 5, 3, 2047, 11, 65535, 16, -1, 32, 0, 5, 77, 7);
        s.bits();
        s.bits(1, 1);
        s.bits(0x12345, 17, 3, 2, 1, 31, 0x7fffffff, 31);
        s.state();
        s.put(2, 0xBEEF);
        s.truncate(3);
        s.state();
        s.end();
        s.take();
        // A frame abandoned, a frame dropped after its end, raw bytes between frames.
        s.begin(9);
        s.number("int", 42);
        s.cancel();
        s.state();
        s.begin(10);
        s.number("short", 7);
        s.end();
        s.dropFrame();
        s.raw(new byte[] {9, 8, 7});
        s.begin(11);
        s.end();
        s.take();
        // A tick's bundle: records, the view update's frame, and the lockstep bundle's end after it.
        for (int tick = 0; tick < 4; tick++) {
            for (int i = 0; i < 12; i++) {
                s.send(made.get(r.nextInt(made.size())));
            }
            Outbound.ServerMessage m = new Outbound.ServerMessage(tick & 1, tick, "You have been standing here for " + (tick / 2) + " minutes");
            s.kept(m);
            s.kept(new Outbound.ServerMessage(m.icon(), m.type(), m.message()));
            if (tick != 2) {
                s.begin(79);
                s.bits(tick * 100, 11, 500, 13, 3, 4, 0, 8);
                s.end();
            }
            s.state();
            s.send(new Outbound.TickEnd());
            s.take();
        }
        s.take();
        ProtocolVectors.check("outbox-" + f + ".tsv", s.out);
    }

    private static final String WORDY = "abcdefghijklmnopqrstuvwxyzABCDEF0123456789!?.,:;()-&*\\'@%\u00a3$# ";
    private static final String[] LINES = {"", "a", "hello world", "Hello there, how are you?", "@red@coloured", "@gre@@red@two", "%percent%",
        "z".repeat(80), "w".repeat(150), "na\u00efve \u20ac", "1234567890!?.,:;", "i you to me a for the what", "selling iron ore cheap",
        "buy rune armor now plz", "can't won't don't", "shit fuck", "Sh1t F U C K", "cl4ss", "a b c d e f g h i j k l m n o p", "Cabbage",
        "\ud83d\ude00 smile", "tab\there", "UPPER CASE. new sentence! and? more"};

    private interface Coded {
        Object of();
    }

    private static String coded(Coded c) {
        try {
            Object v = c.of();
            return v instanceof byte[] b ? ProtocolVectors.hex(b) : ProtocolVectors.text(v);
        } catch (RuntimeException e) {
            return ProtocolVectors.thrown(e);
        }
    }

    @Test
    void chat() throws IOException {
        Random r = new Random(115);
        List<String> lines = new ArrayList<>(Arrays.asList(LINES));
        for (int i = 0; i < 300; i++) {
            StringBuilder b = new StringBuilder();
            for (int n = r.nextInt(120); n > 0; n--) {
                b.append(r.nextInt(4) == 0 ? ' ' : WORDY.charAt(r.nextInt(WORDY.length())));
            }
            lines.add(b.toString());
        }
        List<byte[]> coded = new ArrayList<>();
        for (int i = 0; i < 400; i++) {
            byte[] b = new byte[i < 40 ? i : r.nextInt(170)];
            r.nextBytes(b);
            if (i % 5 == 0) {
                for (int k = 0; k < b.length; k++) {
                    b[k] &= 0x3f;
                }
            }
            coded.add(b);
        }
        StringBuilder out = new StringBuilder();
        for (String line : lines) {
            String q = ProtocolVectors.quote(line);
            out.append("cipher-encode\t").append(q).append('\t').append(coded(() -> ChatCipher.encode(line))).append('\n');
            out.append("cipher-bits\t").append(q).append('\t').append(coded(() -> ChatCipher.bitLength(line))).append('\n');
            out.append("compress\t").append(q).append('\t').append(coded(() -> ChatCompression.compress(line))).append('\n');
            out.append("encode115\t").append(q).append('\t').append(coded(() -> Chat115.encode(line, Chat115.GENERATOR_WORDS))).append('\n');
            out.append("encode115-jag\t").append(q).append('\t').append(coded(() -> Chat115.encode(line, words.good()))).append('\n');
        }
        for (String line : lines) {
            for (Coded c : new Coded[] {() -> ChatCipher.encode(line), () -> ChatCompression.compress(line),
                () -> Chat115.encode(line, words.good())}) {
                try {
                    coded.add((byte[]) c.of());
                } catch (RuntimeException e) {
                    continue;
                }
            }
        }
        for (byte[] b : coded) {
            String h = ProtocolVectors.hex(b);
            out.append("cipher-decode\t").append(h).append('\t').append(coded(() -> ChatCipher.decode(b))).append('\n');
            out.append("decompress\t").append(h).append('\t').append(coded(() -> ChatCompression.decompress(b))).append('\n');
            out.append("decode115\t").append(h).append('\t').append(coded(() -> Chat115.decode(b, words))).append('\n');
            out.append("decode115-none\t").append(h).append('\t').append(coded(() -> Chat115.decode(b, JagWords.NONE))).append('\n');
        }
        ProtocolVectors.check("chat.tsv", out);
    }

    @Test
    void profiles() throws IOException {
        StringBuilder out = new StringBuilder();
        ClientProfile.LoginLimits some = new ClientProfile.LoginLimits(1289, 794, 1296, 213, 229, 4, true);
        List<Integer> versions = new ArrayList<>();
        for (int v = -1; v <= 300; v++) {
            versions.add(v);
        }
        for (int v = 9998; v <= 10020; v++) {
            versions.add(v);
        }
        versions.addAll(List.of(19999, 20000, 20001, Integer.MAX_VALUE));
        for (int v : versions) {
            for (int k = 0; k < 4; k++) {
                ClientProfile p = ClientProfile.of(v, (k & 1) == 0 ? ClientProfile.LoginLimits.NONE : some, (k & 2) != 0);
                if (p == null && k > 0) {
                    continue;
                }
                out.append(v).append('\t').append(k).append('\t').append(ProtocolVectors.text(p));
                if (p != null) {
                    out.append('\t').append(p.customClient());
                    for (int i : new int[] {0, 1, 793, 794, 795, 1000, 65535}) {
                        out.append(' ').append(p.npcIndex(i));
                    }
                }
                out.append('\n');
            }
        }
        ProtocolVectors.check("profiles.tsv", out);
    }

    @Test
    void codecs() throws IOException {
        StringBuilder out = new StringBuilder();
        for (Family f : Family.values()) {
            out.append("framing\t").append(f).append('\t').append(Codecs.framing(f)).append('\t').append(Codecs.channelFraming(f)).append('\n');
            out.append("layout\t").append(f).append('\t').append(ProtocolVectors.text(Codecs.streamLayout(f))).append('\n');
            out.append("sends\t").append(f).append('\t');
            for (Inbound.Op op : Inbound.Op.values()) {
                out.append(Codecs.sends(f, op) ? '1' : '0');
            }
            out.append('\n');
            FrameReader.OpcodeCheck check = Codecs.opcodeCheck(f);
            out.append("check\t").append(f).append('\t');
            if (check == null) {
                out.append("null\n");
                continue;
            }
            // For each opcode, the lengths 0 to 161 it may have, as a string of 0 and 1 in hex.
            for (int op = 0; op < 256; op++) {
                java.math.BigInteger bits = java.math.BigInteger.ZERO;
                for (int length = 0; length <= 161; length++) {
                    if (check.possiblyValid(op, length)) {
                        bits = bits.setBit(length);
                    }
                }
                out.append(op > 0 ? "," : "").append(bits.toString(16));
            }
            out.append('\n');
        }
        ProtocolVectors.check("codecs.tsv", out);
    }
}
