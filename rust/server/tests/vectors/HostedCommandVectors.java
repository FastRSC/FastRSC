import fastrsc.server.net.Frame;
import fastrsc.server.protocol.ChatCipher;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.HostedDecoder;
import fastrsc.server.protocol.HostedEncoder;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.MalformedPacket;
import fastrsc.server.protocol.ParseContext;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.PrintStream;
import java.lang.reflect.Array;
import java.lang.reflect.RecordComponent;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import java.util.SplittableRandom;
import java.util.zip.GZIPInputStream;

/**
 * Writes the vectors tests/hosted_commands.rs holds the Rust hosted decoder and encoder to (docs/hosted-engine.md §4),
 * from the Java server's own classes. A deliberate deviation (design §2, D-hosted-engine).
 *
 * <p>A parse state is a context's flags as the protocol vectors have them: 1 bank notes, 2 drop amounts, 4 the
 * equipment tab, 8 not logged in, 16 a duel to decline. A line each, tab-separated, bytes in hex ({@code -} for none),
 * a record as {@code ProtocolVectors}' text, a throw as {@code !} and its class, the message too for a
 * {@code MalformedPacket}:
 * <ul>
 * <li>{@code decode, kind, flags, fields, record, back}: a command read by {@code HostedDecoder}, and its record made
 * back into a command by {@code HostedEncoder} in the same state ({@code none}, or {@code -} with no record). Every
 * command of {@code HostedCommandSamples} (12 of each kind, seed 5) in every state; the decoder test's own; 5,000
 * commands fuzzed as {@code HostedDecoderFuzzTest} does (seed 17).
 * <li>{@code link, index, kind, fields, record}: each command of the {@code every-command} frame of
 * {@code engine-link-vectors.txt}, logged in with a duel to decline, bank notes, drop amounts and the equipment tab.
 * <li>{@code encode, opcode, flags, length, payload, record, command}: a custom client's packet as the custom parser
 * reads it and the command {@code HostedEncoder} makes of the record ({@code none} for none): each sample's packet (12
 * of each kind, seed 6) in every state, and each packet of {@code inbound-CUSTOM.tsv} the parser reads into a record.
 * <li>{@code nopayload, op, flags, command}: every op's {@code NoPayload} record through the encoder.
 * </ul>
 *
 * <p>{@code java -cp fastrsc-server.jar rust/server/tests/vectors/HostedCommandVectors.java
 * server/src/test/resources/fastrsc/server/net/engine-link-vectors.txt
 * rust/server/tests/vectors/protocol/inbound-CUSTOM.tsv.gz | gzip -n > rust/server/tests/vectors/hosted/commands.txt.gz}
 */
public final class HostedCommandVectors {

    private static final HexFormat HEX = HexFormat.of();

    /** A parse state of the protocol vectors' flags. */
    record Context(int flags) implements ParseContext {
        public boolean loggedIn() {
            return (flags & 8) == 0;
        }

        public boolean duelDeclinable() {
            return (flags & 16) != 0;
        }

        public boolean wantBankNotes() {
            return (flags & 1) != 0;
        }

        public boolean wantDropX() {
            return (flags & 2) != 0;
        }

        public boolean wantEquipmentTab() {
            return (flags & 4) != 0;
        }

        public byte[] decryptRsa(byte[] block) {
            throw new UnsupportedOperationException();
        }
    }

    public static void main(String[] args) throws IOException {
        PrintStream out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        SplittableRandom r = new SplittableRandom(5);
        for (int kind = 1; kind <= HostedDecoder.LAST; kind++) {
            for (int i = 0; i < 12; i++) {
                Sample s = sample(kind, r);
                for (int flags = 0; flags < 32; flags++) {
                    decode(out, kind, s.fields, flags);
                }
            }
        }
        for (byte[][] own : OWN) {
            decode(out, own[0][0] & 0xFF, own[1], 0);
        }
        fuzz(out, 5000, 17);
        link(out, Path.of(args[0]));
        r = new SplittableRandom(6);
        for (int kind = 1; kind <= HostedDecoder.LAST; kind++) {
            for (int i = 0; i < 12; i++) {
                Sample s = sample(kind, r);
                for (int flags = 0; flags < 32; flags++) {
                    byte[] p = (flags & 1) != 0 ? s.payloadWithBankNotes : s.payload;
                    encode(out, s.opcode, flags, p.length, p);
                }
            }
        }
        byte[] corpus;
        try (InputStream in = new GZIPInputStream(Files.newInputStream(Path.of(args[1])))) {
            corpus = in.readAllBytes();
        }
        for (String line : new String(corpus, StandardCharsets.UTF_8).split("\n")) {
            String[] p = line.split("\t");
            encode(out, Integer.parseInt(p[0]), Integer.parseInt(p[1]), Integer.parseInt(p[2]), unhex(p[3]));
        }
        for (Inbound.Op op : Inbound.Op.values()) {
            for (int flags : new int[] {0, 31}) {
                out.append("nopayload\t").append(op.name()).append('\t').append(String.valueOf(flags)).append('\t')
                        .append(command(new Inbound.NoPayload(op), new Context(flags))).append('\n');
            }
        }
        out.flush();
    }

    /** The decoder test's own commands: cut short, too long, of no kind, of no text a client writes, and its names. */
    private static final byte[][][] OWN = {
        {{HostedDecoder.WALK}, {0, (byte) 130, 2, (byte) 138, 2, 3, 2, (byte) -5, 0}},
        {{HostedDecoder.WALK}, {0, 1, 0, 2, 1, 5}},
        {{HostedDecoder.WALK}, {0, 1, 0, 2, 0, 9}},
        {{HostedDecoder.HEARTBEAT}, {1}},
        {{HostedDecoder.TAKE}, {0, 1, 0, 2, 0}},
        {{HostedDecoder.TAKE}, {0, (byte) 130, 2, (byte) 138, 0, 10}},
        {{0}, {}},
        {{HostedDecoder.LAST + 1}, {}},
        {{(byte) 255}, {}},
        {{HostedDecoder.ITEM_DROP}, {(byte) 0xFF, (byte) 0xFF, 0, 0, 3, (byte) 0xE8, 0x04, (byte) 0xFD}},
        {{HostedDecoder.FRIEND_ADD}, str("Zo\u00eb")},
        {{HostedDecoder.FRIEND_REMOVE}, str("Zo\u00eb")},
        {{HostedDecoder.SLEEP_WORD}, str("wool\u4e2d")},
        {{HostedDecoder.CHAT}, str("Hello \u20ac\u4e2d")},
        {{HostedDecoder.FRIEND_ADD}, str("a\nb")},
        {{HostedDecoder.FRIEND_REMOVE}, str("a\nb")},
        {{HostedDecoder.FRIEND_REMOVE}, str("a\0b")},
        {{HostedDecoder.IGNORE_REMOVE}, str("\u0100\u010a")},
        {{HostedDecoder.FRIEND_ADD}, {0, 1, (byte) 0xC3}},
        {{HostedDecoder.FRIEND_ADD}, {0, 3, (byte) 0xED, (byte) 0xA0, (byte) 0x80}},
        {{HostedDecoder.FRIEND_ADD}, {0, 2, (byte) 0xC0, (byte) 0x80}},
        {{HostedDecoder.FRIEND_ADD}, {0, 4, (byte) 0xF4, (byte) 0x90, (byte) 0x80, (byte) 0x80}},
        {{HostedDecoder.FRIEND_ADD}, {0, 4, (byte) 0xF0, (byte) 0x9F, (byte) 0x98, (byte) 0x80}},
        {{HostedDecoder.FRIEND_ADD}, {0, 3, (byte) 0xEF, (byte) 0xBF, (byte) 0xBF}},
        {{HostedDecoder.COMMAND}, str("\u00ff\u0080x")},
        {{HostedDecoder.TRADE_OFFER}, {(byte) 128}},
        {{HostedDecoder.DUEL_OFFER}, {(byte) 255}},
        {{HostedDecoder.ITEM_MOVE}, {6, 0, 0, 0, 0, 0, 0, 0, 0}},
        {{HostedDecoder.ITEM_MOVE}, {1, 0, 0, 0, 0, 0, 0, 0, 0}},
        {{HostedDecoder.AUCTION}, {5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0}},
        {{HostedDecoder.AUCTION}, {(byte) -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0}},
        {{HostedDecoder.CHAT}, str("x".repeat(5000))},
        {{HostedDecoder.CHAT}, str("x".repeat(40000))},
        {{HostedDecoder.PRIVATE_MESSAGE}, cat(str("Ann"), str("\ud83d\ude00".repeat(3)))},
        {{HostedDecoder.BANK_PIN}, cat(new byte[] {0}, str("1234"))},
        {{HostedDecoder.BANK_PIN}, cat(new byte[] {1}, str("cancel"))},
        {{HostedDecoder.SLEEP_WORD}, str("")},
        {{HostedDecoder.SLEEP_WORD}, str("\u0153\u20ac\u2122\u00a0\t")},
    };

    private static byte[] cat(byte[] a, byte[] b) {
        byte[] out = Arrays.copyOf(a, a.length + b.length);
        System.arraycopy(b, 0, out, a.length, b.length);
        return out;
    }

    private static byte[] str(String s) {
        byte[] b = s.getBytes(StandardCharsets.UTF_8);
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        o.write(b.length >> 8);
        o.write(b.length);
        o.writeBytes(b);
        return o.toByteArray();
    }

    private static Frame hosted(int kind, byte[] fields) {
        return new Frame(kind, fields, fields.length + 1, true, fields.length, null, false, true);
    }

    private static void decode(PrintStream out, int kind, byte[] fields, int flags) {
        Context c = new Context(flags);
        String record;
        String back = "-";
        try {
            Inbound in = HostedDecoder.INSTANCE.decode(hosted(kind, fields), c);
            record = text(in);
            if (in != null) {
                back = command(in, c);
            }
        } catch (RuntimeException e) {
            record = thrown(e);
        }
        out.append("decode\t").append(String.valueOf(kind)).append('\t').append(String.valueOf(flags)).append('\t').append(hex(fields))
                .append('\t').append(record).append('\t').append(back).append('\n');
    }

    private static String command(Inbound in, Context c) {
        try {
            byte[] b = HostedEncoder.command(in, c);
            return b == null ? "none" : hex(b);
        } catch (RuntimeException e) {
            return thrown(e);
        }
    }

    private static void encode(PrintStream out, int opcode, int flags, int length, byte[] payload) {
        Context c = new Context(flags);
        Inbound in;
        try {
            in = Codecs.decoder(ClientProfile.Family.CUSTOM).decode(new Frame(opcode, payload, payload.length + 3, true, length), c);
        } catch (RuntimeException e) {
            return;
        }
        if (in == null) {
            return;
        }
        out.append("encode\t").append(String.valueOf(opcode)).append('\t').append(String.valueOf(flags)).append('\t')
                .append(String.valueOf(length)).append('\t').append(hex(payload)).append('\t').append(text(in)).append('\t')
                .append(command(in, c)).append('\n');
    }

    /** The {@code every-command} frame: u32 length, u8 type 2, u16 world, u32 join, u32 count, its COMMAND entries. */
    private static void link(PrintStream out, Path vectors) throws IOException {
        String line = Files.readAllLines(vectors, StandardCharsets.UTF_8).stream().filter(l -> l.startsWith("every-command\t")).findFirst()
                .orElseThrow();
        java.nio.ByteBuffer b = java.nio.ByteBuffer.wrap(HEX.parseHex(line.substring(line.indexOf('\t') + 1)));
        b.getInt();
        b.get();
        b.getShort();
        b.getInt();
        int count = b.getInt();
        Context c = new Context(1 | 2 | 4 | 16);
        for (int i = 0; i < count; i++) {
            b.get();
            b.getInt();
            byte[] body = new byte[b.getShort()];
            b.get(body);
            int kind = body[0] & 0xFF;
            byte[] fields = Arrays.copyOfRange(body, 1, body.length);
            String record;
            try {
                record = text(HostedDecoder.INSTANCE.decode(hosted(kind, fields), c));
            } catch (RuntimeException e) {
                record = thrown(e);
            }
            out.append("link\t").append(String.valueOf(i)).append('\t').append(String.valueOf(kind)).append('\t').append(hex(fields))
                    .append('\t').append(record).append('\n');
        }
    }

    /** {@code HostedDecoderFuzzTest}'s inputs: commands whole or mangled, and bytes at random. */
    private static void fuzz(PrintStream out, int inputs, long seed) {
        SplittableRandom r = new SplittableRandom(seed);
        for (int i = 0; i < inputs; i++) {
            int kind;
            byte[] b;
            if (r.nextInt(8) == 0) {
                kind = r.nextInt(HostedDecoder.LAST + 3);
                b = new byte[r.nextInt(24)];
                r.nextBytes(b);
            } else {
                Sample s = sample(1 + r.nextInt(HostedDecoder.LAST), r);
                kind = r.nextInt(16) == 0 ? 1 + r.nextInt(HostedDecoder.LAST) : s.kind;
                b = mangle(s.fields, r);
            }
            decode(out, kind, b, r.nextInt(32));
        }
    }

    /** Whole a quarter of the time, else changed one to three times. */
    private static byte[] mangle(byte[] b, SplittableRandom r) {
        if (r.nextInt(4) == 0) {
            return b;
        }
        byte[] out = b;
        for (int k = 1 + r.nextInt(3); k > 0; k--) {
            switch (r.nextInt(5)) {
                case 0 -> {
                    if (out.length > 0) {
                        out = out.clone();
                        out[r.nextInt(out.length)] ^= (byte) (1 << r.nextInt(8));
                    }
                }
                case 1 -> out = Arrays.copyOf(out, r.nextInt(out.length + 1));
                case 2 -> {
                    int at = r.nextInt(out.length + 1);
                    byte[] x = new byte[out.length + 1 + r.nextInt(3)];
                    System.arraycopy(out, 0, x, 0, at);
                    for (int j = at; j < at + x.length - out.length; j++) {
                        x[j] = (byte) r.nextInt(256);
                    }
                    System.arraycopy(out, at, x, at + x.length - out.length, out.length - at);
                    out = x;
                }
                case 3 -> {
                    if (out.length > 0) {
                        out = out.clone();
                        out[r.nextInt(out.length)] = (byte) (r.nextBoolean() ? 0xFF : r.nextBoolean() ? 0x80 : 10);
                    }
                }
                default -> {
                    if (out.length >= 2) {
                        out = out.clone();
                        int at = r.nextInt(out.length - 1);
                        out[at] = (byte) r.nextInt(256);
                        out[at + 1] = (byte) r.nextInt(256);
                    }
                }
            }
        }
        return out;
    }

    // HostedCommandSamples, as the decoder's tests draw them.

    record Sample(int kind, byte[] fields, int opcode, byte[] payload, byte[] payloadWithBankNotes) {}

    static final class Two {
        final ByteArrayOutputStream h = new ByteArrayOutputStream();
        final ByteArrayOutputStream c = new ByteArrayOutputStream();
        final ByteArrayOutputStream n = new ByteArrayOutputStream();

        Two u8(int v) {
            return h8(v).c8(v);
        }

        Two u16(int v) {
            return h16(v).c16(v);
        }

        Two u32(int v) {
            return h32(v).c32(v);
        }

        Two h8(int v) {
            h.write(v);
            return this;
        }

        Two h16(int v) {
            return h8(v >> 8).h8(v);
        }

        Two h32(int v) {
            return h16(v >> 16).h16(v);
        }

        Two c8(int v) {
            c.write(v);
            n.write(v);
            return this;
        }

        Two c16(int v) {
            return c8(v >> 8).c8(v);
        }

        Two c32(int v) {
            return c16(v >> 16).c16(v);
        }

        Two notes8(int v) {
            n.write(v);
            return this;
        }

        Two hStr(String s) {
            byte[] b = s.getBytes(StandardCharsets.UTF_8);
            h16(b.length);
            h.writeBytes(b);
            return this;
        }

        Two cBytes(byte[] b) {
            c.writeBytes(b);
            n.writeBytes(b);
            return this;
        }

        Two line(String s) {
            return hStr(s).cBytes(s.getBytes(StandardCharsets.UTF_8)).c8(10);
        }

        Two nullLine(String s) {
            hStr(s).c8(0);
            for (int i = 0; i < s.length(); i++) {
                c8(ChatCipher.clientByte(s.charAt(i)));
            }
            return c8(0);
        }

        Two cipher(String s) {
            return hStr(s).cBytes(ChatCipher.encode(s));
        }

        Sample sample(int kind, int opcode) {
            return new Sample(kind, h.toByteArray(), opcode, c.toByteArray(), n.toByteArray());
        }
    }

    private static final String CHARS = "abcXYZ019 .,!?:;'-_@~\u00e9\u00fc\u00ff\u00a0\u20ac\u0153\u2122\u0100\u4e2d\ud83d\ude00\t\r";

    static String text(SplittableRandom r, int most) {
        int n = r.nextInt(most + 1);
        StringBuilder s = new StringBuilder();
        while (s.length() < n) {
            int i = r.nextInt(CHARS.length());
            char ch = CHARS.charAt(i);
            if (Character.isHighSurrogate(ch)) {
                s.append(ch).append(CHARS.charAt(i + 1));
            } else if (!Character.isLowSurrogate(ch)) {
                s.append(ch);
            }
        }
        return s.toString();
    }

    private static int u16(SplittableRandom r) {
        return switch (r.nextInt(6)) {
            case 0 -> 0;
            case 1 -> 0xFFFF;
            case 2 -> 0x7FFF + r.nextInt(2);
            default -> r.nextInt(0x10000);
        };
    }

    private static int u8(SplittableRandom r) {
        return r.nextInt(4) == 0 ? (r.nextBoolean() ? 0 : 255) : r.nextInt(256);
    }

    private static int u32(SplittableRandom r) {
        return switch (r.nextInt(5)) {
            case 0 -> 0;
            case 1 -> -1;
            case 2 -> r.nextInt(1000);
            default -> r.nextInt();
        };
    }

    private static int slot(SplittableRandom r) {
        return r.nextInt(3) == 0 ? 0xFFFF : r.nextInt(3) == 0 ? u16(r) : r.nextInt(30);
    }

    static Sample sample(int kind, SplittableRandom r) {
        Two t = new Two();
        return switch (kind) {
            case HostedDecoder.HEARTBEAT -> t.sample(kind, 67);
            case HostedDecoder.WALK, HostedDecoder.WALK_TO_ENTITY -> {
                t.u16(u16(r)).u16(u16(r));
                int n = r.nextInt(4) == 0 ? r.nextInt(256) : r.nextInt(26);
                t.h8(n);
                for (int i = 0; i < 2 * n; i++) {
                    t.u8(u8(r));
                }
                yield t.sample(kind, kind == HostedDecoder.WALK ? 187 : 16);
            }
            case HostedDecoder.LOGOUT -> t.sample(kind, 102);
            case HostedDecoder.TAKE -> t.u16(u16(r)).u16(u16(r)).u16(u16(r)).sample(kind, 247);
            case HostedDecoder.CONFIRM_LOGOUT -> t.sample(kind, 31);
            case HostedDecoder.ANSWER -> t.u8(u8(r)).sample(kind, 116);
            case HostedDecoder.COMBAT_STYLE -> t.u8(u8(r)).sample(kind, 29);
            case HostedDecoder.SLEEP_WORD -> t.c8(1).nullLine(text(r, 12)).sample(kind, 45);
            case HostedDecoder.NPC_TALK -> t.u16(u16(r)).sample(kind, 153);
            case HostedDecoder.NPC_COMMAND -> t.u16(u16(r)).sample(kind, 202);
            case HostedDecoder.NPC_COMMAND2 -> t.u16(u16(r)).sample(kind, 203);
            case HostedDecoder.NPC_ATTACK -> t.u16(u16(r)).sample(kind, 190);
            case HostedDecoder.NPC_USE_ITEM -> t.u16(u16(r)).u16(slot(r)).sample(kind, 135);
            case HostedDecoder.NPC_CAST -> t.u16(u16(r)).u16(u16(r)).sample(kind, 50);
            case HostedDecoder.OBJECT_COMMAND -> t.u16(u16(r)).u16(u16(r)).sample(kind, 136);
            case HostedDecoder.OBJECT_COMMAND2 -> t.u16(u16(r)).u16(u16(r)).sample(kind, 79);
            case HostedDecoder.OBJECT_USE_ITEM -> t.u16(u16(r)).u16(u16(r)).u16(slot(r)).sample(kind, 115);
            case HostedDecoder.OBJECT_CAST -> t.u16(u16(r)).u16(u16(r)).u16(u16(r)).sample(kind, 99);
            case HostedDecoder.BOUNDARY_COMMAND -> t.u16(u16(r)).u16(u16(r)).u8(u8(r)).sample(kind, 14);
            case HostedDecoder.BOUNDARY_COMMAND2 -> t.u16(u16(r)).u16(u16(r)).u8(u8(r)).sample(kind, 127);
            case HostedDecoder.BOUNDARY_USE_ITEM -> {
                int slot = slot(r);
                int worn = u16(r);
                t.u16(u16(r)).u16(u16(r)).u8(u8(r)).u16(slot).h16(worn);
                if (slot == 0xFFFF) {
                    t.c16(worn);
                }
                yield t.sample(kind, 161);
            }
            case HostedDecoder.GROUND_USE_ITEM -> t.u16(u16(r)).u16(u16(r)).u16(slot(r)).u16(u16(r)).sample(kind, 53);
            case HostedDecoder.GROUND_CAST -> t.u16(u16(r)).u16(u16(r)).u16(u16(r)).u16(u16(r)).sample(kind, 249);
            case HostedDecoder.LAND_CAST -> t.u16(u16(r)).u16(u16(r)).u16(u16(r)).sample(kind, 158);
            case HostedDecoder.SELF_CAST -> t.u16(u16(r)).sample(kind, 137);
            case HostedDecoder.ITEM_CAST -> t.u16(u16(r)).u16(slot(r)).sample(kind, 4);
            case HostedDecoder.ITEM_USE_ITEM -> t.u16(slot(r)).u16(slot(r)).sample(kind, 91);
            case HostedDecoder.ITEM_COMMAND -> {
                int slot = slot(r);
                int worn = u16(r);
                t.u16(slot).u32(u32(r)).h16(worn);
                if (slot == 0xFFFF) {
                    t.c16(worn);
                }
                yield t.u8(u8(r)).sample(kind, 90);
            }
            case HostedDecoder.ITEM_DROP -> {
                int slot = slot(r);
                int worn = u16(r);
                t.u16(slot).u32(u32(r)).h16(worn);
                if (slot == 0xFFFF) {
                    t.c16(worn);
                }
                yield t.sample(kind, 246);
            }
            case HostedDecoder.EQUIP -> t.u16(slot(r)).sample(kind, 169);
            case HostedDecoder.UNEQUIP -> t.u16(slot(r)).sample(kind, 170);
            case HostedDecoder.REMOVE_WORN -> t.u8(u8(r)).sample(kind, 168);
            case HostedDecoder.PRAYER_ON -> t.u8(u8(r)).sample(kind, 60);
            case HostedDecoder.PRAYER_OFF -> t.u8(u8(r)).sample(kind, 254);
            case HostedDecoder.BANK_CLOSE -> t.sample(kind, 212);
            case HostedDecoder.BANK_WITHDRAW -> {
                int noted = r.nextInt(4) == 0 ? u8(r) : r.nextInt(2);
                yield t.u16(u16(r)).u32(u32(r)).h8(noted).notes8(noted).sample(kind, 22);
            }
            case HostedDecoder.BANK_DEPOSIT -> t.u16(u16(r)).u32(u32(r)).sample(kind, 23);
            case HostedDecoder.BANK_DEPOSIT_INVENTORY -> t.sample(kind, 24);
            case HostedDecoder.BANK_DEPOSIT_WORN -> t.sample(kind, 26);
            case HostedDecoder.BANK_WEAR -> t.u16(u16(r)).sample(kind, 172);
            case HostedDecoder.BANK_DEPOSIT_WORN_ITEM -> t.u8(u8(r)).sample(kind, 173);
            case HostedDecoder.BANK_SAVE_PRESET -> t.u16(u16(r)).sample(kind, 27);
            case HostedDecoder.BANK_LOAD_PRESET -> t.u16(u16(r)).sample(kind, 28);
            case HostedDecoder.BANK_CERT_MODE -> t.c8(0).u8(u8(r)).sample(kind, 199);
            case HostedDecoder.BANK_NOTE_MODE -> t.c8(1).u8(u8(r)).sample(kind, 199);
            case HostedDecoder.ITEM_MOVE -> t.u8(2 + r.nextInt(4)).u32(u32(r)).u32(u32(r)).sample(kind, 199);
            case HostedDecoder.CANCEL_BATCH -> t.c8(6).sample(kind, 199);
            case HostedDecoder.BANK_PIN -> {
                int value = r.nextInt(4) == 0 ? u8(r) : r.nextInt(2);
                yield t.c8(8).u8(value).line(value == 1 ? "cancel" : text(r, 6)).sample(kind, 199);
            }
            case HostedDecoder.AUCTION -> {
                int action = r.nextInt(5);
                int a = u32(r);
                int b = u32(r);
                int c = u32(r);
                t.c8(10).u8(action).h32(a).h32(b).h32(c);
                switch (action) {
                    case 0 -> t.c32(a).c32(b);
                    case 1 -> t.c32(a).c32(b).c32(c);
                    case 2 -> t.c32(a);
                    default -> {}
                }
                yield t.sample(kind, 199);
            }
            case HostedDecoder.SHOP_CLOSE -> t.sample(kind, 166);
            case HostedDecoder.SHOP_BUY -> t.u16(u16(r)).u16(u16(r)).u16(u16(r)).sample(kind, 236);
            case HostedDecoder.SHOP_SELL -> t.u16(u16(r)).u16(u16(r)).u16(u16(r)).sample(kind, 221);
            case HostedDecoder.PLAYER_ATTACK -> t.u16(u16(r)).sample(kind, 171);
            case HostedDecoder.PLAYER_FOLLOW -> t.u16(u16(r)).sample(kind, 165);
            case HostedDecoder.PLAYER_USE_ITEM -> t.u16(u16(r)).u16(slot(r)).sample(kind, 113);
            case HostedDecoder.PLAYER_CAST -> t.u16(u16(r)).u16(u16(r)).sample(kind, 229);
            case HostedDecoder.TRADE_REQUEST -> t.u16(u16(r)).sample(kind, 142);
            case HostedDecoder.TRADE_ACCEPT -> t.sample(kind, 55);
            case HostedDecoder.TRADE_CONFIRM -> t.sample(kind, 104);
            case HostedDecoder.TRADE_DECLINE -> t.sample(kind, 230);
            case HostedDecoder.TRADE_OFFER -> offer(t, r, 12).sample(kind, 46);
            case HostedDecoder.DUEL_REQUEST -> t.u16(u16(r)).sample(kind, 103);
            case HostedDecoder.DUEL_RULES -> t.u8(u8(r)).u8(u8(r)).u8(u8(r)).u8(u8(r)).sample(kind, 8);
            case HostedDecoder.DUEL_OFFER -> offer(t, r, 8).sample(kind, 33);
            case HostedDecoder.DUEL_ACCEPT -> t.sample(kind, 176);
            case HostedDecoder.DUEL_CONFIRM -> t.sample(kind, 77);
            case HostedDecoder.DUEL_DECLINE -> t.sample(kind, 197);
            case HostedDecoder.CHAT -> t.cipher(text(r, 80)).sample(kind, 216);
            case HostedDecoder.COMMAND -> t.line(text(r, 20)).sample(kind, 38);
            case HostedDecoder.PRIVATE_MESSAGE -> t.line(text(r, 12)).cipher(text(r, 80)).sample(kind, 218);
            case HostedDecoder.FRIEND_ADD -> t.line(text(r, 12)).sample(kind, 195);
            case HostedDecoder.FRIEND_REMOVE -> t.nullLine(text(r, 12)).sample(kind, 167);
            case HostedDecoder.IGNORE_ADD -> t.line(text(r, 12)).sample(kind, 132);
            case HostedDecoder.IGNORE_REMOVE -> t.nullLine(text(r, 12)).sample(kind, 241);
            case HostedDecoder.IGNORE_ADD_DELAYED -> t.line(text(r, 12)).sample(kind, 194);
            case HostedDecoder.PRIVACY -> t.u8(u8(r)).u8(u8(r)).u8(u8(r)).u8(u8(r)).sample(kind, 64);
            case HostedDecoder.GAME_SETTING -> t.u8(r.nextInt(8)).u8(u8(r)).sample(kind, 111);
            case HostedDecoder.APPEARANCE -> {
                for (int i = 0; i < 10; i++) {
                    t.u8(u8(r));
                }
                yield t.sample(kind, 235);
            }
            case HostedDecoder.SKIP_TUTORIAL -> t.sample(kind, 84);
            case HostedDecoder.LEAVE_BLACK_HOLE -> t.sample(kind, 86);
            default -> throw new IllegalArgumentException("no hosted command " + kind);
        };
    }

    private static Two offer(Two t, SplittableRandom r, int most) {
        int n = r.nextInt(most + 1);
        t.u8(n);
        for (int i = 0; i < n; i++) {
            int noted = r.nextInt(8) == 0 ? u8(r) : r.nextInt(2);
            t.u16(u16(r)).u32(u32(r)).h8(noted).c16(noted);
        }
        return t;
    }

    // ProtocolVectors' text.

    private static String hex(byte[] b) {
        return b.length == 0 ? "-" : HEX.formatHex(b);
    }

    private static byte[] unhex(String s) {
        return s.equals("-") ? new byte[0] : HEX.parseHex(s);
    }

    private static String thrown(RuntimeException e) {
        return e instanceof MalformedPacket ? "!" + e.getClass().getName() + ": " + e.getMessage() : "!" + e.getClass().getName();
    }

    private static String quote(String s) {
        StringBuilder out = new StringBuilder(s.length() + 2).append('"');
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == '"' || c == '\\') {
                out.append('\\').append(c);
            } else if (c < 0x20 || c > 0x7e) {
                out.append(String.format("\\u%04x", (int) c));
            } else {
                out.append(c);
            }
        }
        return out.append('"').toString();
    }

    private static String text(Object v) {
        StringBuilder out = new StringBuilder();
        text(out, v);
        return out.toString();
    }

    private static void text(StringBuilder out, Object v) {
        if (v == null) {
            out.append("null");
        } else if (v instanceof String s) {
            out.append(quote(s));
        } else if (v instanceof Enum<?> e) {
            out.append(e.name());
        } else if (v instanceof byte[] b) {
            out.append('x').append(HEX.formatHex(b));
        } else if (v.getClass().isArray()) {
            out.append('[');
            for (int i = 0, n = Array.getLength(v); i < n; i++) {
                if (i > 0) {
                    out.append(',');
                }
                text(out, Array.get(v, i));
            }
            out.append(']');
        } else if (v instanceof List<?> l) {
            out.append('[');
            for (int i = 0; i < l.size(); i++) {
                if (i > 0) {
                    out.append(',');
                }
                text(out, l.get(i));
            }
            out.append(']');
        } else if (v instanceof Record r) {
            out.append(r.getClass().getSimpleName()).append('(');
            RecordComponent[] cs = r.getClass().getRecordComponents();
            for (int i = 0; i < cs.length; i++) {
                if (i > 0) {
                    out.append(',');
                }
                try {
                    text(out, cs[i].getAccessor().invoke(r));
                } catch (ReflectiveOperationException e) {
                    throw new IllegalStateException(e);
                }
            }
            out.append(')');
        } else if (v instanceof Integer || v instanceof Long || v instanceof Boolean || v instanceof Byte || v instanceof Short) {
            out.append(v);
        } else {
            throw new IllegalArgumentException("no text for a " + v.getClass());
        }
    }
}
