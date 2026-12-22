package fastrsc.server.ops;

import fastrsc.server.net.Frame;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.ParseContext;
import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.util.function.Consumer;

/**
 * Reads the inbound log's records ({@link InboundLog}), from the ring or from a segment, and shows a packet as its
 * family's parser makes it. Layouts, each after the type byte and the body's varint length:
 * <ul>
 *   <li>{@code TICK}: the tick (varint), the wall time in ms (8 bytes).
 *   <li>{@code PACKET}: the player's index (2), its character id (varint), the opcode (1), the flags (1), the frame's
 *       length as the parser reads it (varint, {@code Frame.length}), then the payload as kept (none when withheld, cut at
 *       {@link InboundLog#MAX_PAYLOAD}).
 *   <li>{@code PLAYER}: the index (2), the character id (varint), the client family's ordinal (1), the name (a length
 *       byte, then ASCII).
 *   <li>{@code LOST}: how many packets the disk lost before this record (varint).
 *   <li>{@code SESSION}: the player's index (2), its character id (varint), 1 for a session attached or 0 for one let
 *       go of while another stays (1), the connection's accept ordinal (varint).
 *   <li>{@code SEGMENT}: the format (1), the world's number (varint), its flags (1: bank notes, drop X, equipment tab),
 *       its server name and its realm (a length byte, then ASCII each).
 * </ul>
 */
public final class InboundRecords {

    private InboundRecords() {}

    /** One record, as read. */
    public sealed interface Rec {}

    public record Tick(long tick, long wallMs) implements Rec {}

    public record Packet(long tick, long wallMs, int index, long databaseId, int opcode, int flags, int length, byte[] payload)
            implements Rec {}

    public record Player(long tick, int index, long databaseId, int family, String name) implements Rec {}

    public record Lost(long packets) implements Rec {}

    public record Session(long tick, int index, long databaseId, boolean attached, int ordinal) implements Rec {}

    public record Segment(int world, int configFlags, String server, String realm) implements Rec {}

    /** The world's flags a segment carries, which some opcodes' meaning hangs on. */
    public static final int BANK_NOTES = 1;
    public static final int DROP_X = 2;
    public static final int EQUIPMENT_TAB = 4;

    /** Every record of {@code in} to {@code out}, a packet with the tick and wall time of the last tick before it. */
    public static void read(InputStream in, Consumer<Rec> out) throws IOException {
        long tick = -1;
        long wall = 0;
        while (true) {
            int type = in.read();
            if (type < 0) {
                return;
            }
            int len;
            byte[] body;
            try {
                len = (int) varLong(in);
                body = in.readNBytes(len);
            } catch (EOFException e) {
                return;
            }
            if (body.length < len) {
                return;
            }
            Body b = new Body(body);
            switch (type) {
                case InboundLog.TICK -> {
                    tick = b.varLong();
                    wall = b.long8();
                    out.accept(new Tick(tick, wall));
                }
                case InboundLog.PACKET -> {
                    int index = b.short2();
                    long id = b.varLong();
                    int opcode = b.u8();
                    int flags = b.u8();
                    int length = (int) b.varLong();
                    out.accept(new Packet(tick, wall, index, id, opcode, flags, length, b.rest()));
                }
                case InboundLog.PLAYER -> {
                    int index = b.short2();
                    long id = b.varLong();
                    int family = b.u8();
                    out.accept(new Player(tick, index, id, family, b.text()));
                }
                case InboundLog.LOST -> out.accept(new Lost(b.varLong()));
                case InboundLog.SESSION -> {
                    int index = b.short2();
                    long id = b.varLong();
                    boolean attached = b.u8() == 1;
                    out.accept(new Session(tick, index, id, attached, (int) b.varLong()));
                }
                case InboundLog.SEGMENT -> {
                    b.u8();
                    int world = (int) b.varLong();
                    int flags = b.u8();
                    String server = b.text();
                    out.accept(new Segment(world, flags, server, b.text()));
                }
                default -> {
                    // A record of a later format: skipped whole.
                }
            }
        }
    }

    /** The body of a {@code SEGMENT} record. */
    public static byte[] segment(int world, int configFlags, String server, String realm) {
        byte[] b = new byte[16 + 2 * 64];
        int n = 0;
        b[n++] = 1;
        n = InboundLog.putVarLong(b, n, world);
        b[n++] = (byte) configFlags;
        n = text(b, n, server);
        n = text(b, n, realm);
        return java.util.Arrays.copyOf(b, n);
    }

    private static int text(byte[] b, int n, String s) {
        int len = Math.min(s.length(), 64);
        b[n++] = (byte) len;
        for (int i = 0; i < len; i++) {
            char c = s.charAt(i);
            b[n++] = (byte) (c < 128 ? c : '?');
        }
        return n;
    }

    /**
     * A packet as its family's parser makes it, with nothing a player keeps secret (those were withheld at capture):
     * the record's fields, or why it shows none.
     */
    public static String show(Packet p, int family, int configFlags) {
        if ((p.flags() & InboundLog.WITHHELD) != 0) {
            return "opcode " + p.opcode() + ", " + p.length() + " B withheld"
                    + ((p.flags() & InboundLog.MALFORMED) != 0 ? " (malformed)" : (p.flags() & InboundLog.IGNORED) != 0 ? " (ignored)" : "");
        }
        if (family < 0 || family >= ClientProfile.Family.values().length) {
            return "opcode " + p.opcode() + " " + java.util.HexFormat.of().formatHex(p.payload());
        }
        try {
            ClientProfile.Family read = (p.flags() & InboundLog.MAP) != 0 ? ClientProfile.Family.CUSTOM : ClientProfile.Family.values()[family];
            fastrsc.server.protocol.Decoder decoder = (p.flags() & InboundLog.HOSTED) != 0 ? fastrsc.server.protocol.HostedDecoder.INSTANCE
                    : Codecs.decoder(read);
            Inbound in = decoder.decode(new Frame(p.opcode(), p.payload(), p.payload().length, true,
                    p.length()), context((p.flags() & InboundLog.DUEL_DECLINABLE) != 0, configFlags));
            return in == null ? "opcode " + p.opcode() + " (nothing to process)" : fields(in);
        } catch (RuntimeException e) {
            return "opcode " + p.opcode() + " " + java.util.HexFormat.of().formatHex(p.payload()) + " (" + e.getMessage() + ")";
        }
    }

    private static ParseContext context(boolean duelDeclinable, int config) {
        return new ParseContext() {
            @Override
            public boolean loggedIn() {
                return true;
            }

            @Override
            public boolean duelDeclinable() {
                return duelDeclinable;
            }

            @Override
            public boolean wantBankNotes() {
                return (config & BANK_NOTES) != 0;
            }

            @Override
            public boolean wantDropX() {
                return (config & DROP_X) != 0;
            }

            @Override
            public boolean wantEquipmentTab() {
                return (config & EQUIPMENT_TAB) != 0;
            }

            @Override
            public byte[] decryptRsa(byte[] block) {
                throw new UnsupportedOperationException("no RSA block is logged");
            }
        };
    }

    /** A parsed packet's record, its arrays spelled out. */
    static String fields(Inbound in) {
        StringBuilder b = new StringBuilder(in.getClass().getSimpleName()).append('[');
        java.lang.reflect.RecordComponent[] parts = in.getClass().getRecordComponents();
        for (int k = 0; parts != null && k < parts.length; k++) {
            if (k > 0) {
                b.append(", ");
            }
            b.append(parts[k].getName()).append('=');
            try {
                Object v = parts[k].getAccessor().invoke(in);
                b.append(v instanceof int[] a ? java.util.Arrays.toString(a)
                        : v instanceof boolean[] a ? java.util.Arrays.toString(a)
                        : v instanceof byte[] a ? java.util.Arrays.toString(a)
                        : v instanceof Object[] a ? java.util.Arrays.deepToString(a)
                        : String.valueOf(v));
            } catch (ReflectiveOperationException e) {
                b.append('?');
            }
        }
        return b.append(']').toString();
    }

    private static long varLong(InputStream in) throws IOException {
        long v = 0;
        int shift = 0;
        while (true) {
            int b = in.read();
            if (b < 0) {
                throw new EOFException();
            }
            v |= (long) (b & 0x7F) << shift;
            if (b < 0x80) {
                return v;
            }
            shift += 7;
        }
    }

    /** A record's body as it is read. */
    private static final class Body {
        private final byte[] b;
        private int at;

        Body(byte[] b) {
            this.b = b;
        }

        int u8() {
            return b[at++] & 0xFF;
        }

        int short2() {
            return (u8() << 8) | u8();
        }

        long long8() {
            long v = 0;
            for (int k = 0; k < 8; k++) {
                v = (v << 8) | u8();
            }
            return v;
        }

        long varLong() {
            long v = 0;
            int shift = 0;
            while (true) {
                int x = u8();
                v |= (long) (x & 0x7F) << shift;
                if (x < 0x80) {
                    return v;
                }
                shift += 7;
            }
        }

        String text() {
            int len = u8();
            String s = new String(b, at, len, java.nio.charset.StandardCharsets.US_ASCII);
            at += len;
            return s;
        }

        byte[] rest() {
            return java.util.Arrays.copyOfRange(b, at, b.length);
        }
    }
}
