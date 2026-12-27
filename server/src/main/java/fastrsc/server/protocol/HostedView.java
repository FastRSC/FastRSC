package fastrsc.server.protocol;

import java.nio.charset.StandardCharsets;

/**
 * A hosted-family channel's view (docs/self-hosted-bots.md §3.3): the view updates its player's custom client would be
 * sent, made by the custom family's {@link ViewGenerator} into an outbox bound to the client's buffer, so its caps, the
 * appearances it leaves for a later tick and its splits are a socket client's own; then written to the seat as typed
 * records, a VIEW record a packet, its bit-packed and line-ended fields unpacked and nothing added.
 * A deliberate deviation (design §2, D-hosted-family).
 *
 * <p>The records, big-endian, a string a u16 length and its UTF-8:
 * <ul>
 * <li>{@link #PLAYERS}: {@code u16 x, u16 y, u8 sprite, u8 known}, then entries, each a {@code u8} op: {@link #KEPT};
 * {@link #MOVED} and {@link #TURNED}, {@code u8 sprite}; {@link #REMOVED}; {@link #ADDED}, {@code u16 index, i8 dx,
 * i8 dy, u8 sprite}.
 * <li>{@link #NPCS}: {@code u8 known}, then the same entries, an added one's {@code u16 id} after its sprite.
 * <li>{@link #PLAYER_UPDATES}: {@code u16 count} as the client reads it, then entries to the record's end, each
 * {@code u16 index, u8 type} (the count those the record holds where it holds its own player's alone): 0 a bubble, {@code u16 item}; 1 chat, {@code i32 crown, str text}; 6 quest chat,
 * {@code str text}; 7 muted chat, {@code i32 crown, u8 muted, u8 on Tutorial Island, str text} (empty but to an admin);
 * 2 damage, {@code u8 damage, u8 hits, u8 max}; 3 and 4 a projectile at an NPC or a player, {@code u16 type, u16 victim};
 * 5 an appearance, {@code str name, u8 count, u16 worn × count, u8 hair, u8 top, u8 trousers, u8 skin, u8 combat level,
 * u8 skulled, u8 clan (1: str tag), u8 invisible, u8 invulnerable, u8 group, i32 crown}; 9 a party member's hits,
 * {@code u8 hits, u8 max}.
 * <li>{@link #NPC_UPDATES}: {@code u16 count}, then entries, each {@code u16 index, u8 type}: 1 chat, {@code u16 to}
 * (0xFFFF none){@code , str text}; 2 damage and 3 and 4 a projectile as a player's.
 * <li>{@link #SCENERY} and {@link #BOUNDARIES}: entries of {@code u16 id} (60000 removed){@code , i8 dx, i8 dy,
 * u8 direction}.
 * <li>{@link #ITEMS}: entries of {@code u8 op} (0 added, 1 removed, 2 out of range){@code , u16 id} (0 out of range)
 * {@code , i8 dx, i8 dy, u8 noted}.
 * <li>{@link #CLEARS}: entries of {@code i16 dx, i16 dy}.
 * </ul>
 * A bot with no {@link HostedGenerator#PLAYERS} interest is written no {@link #PLAYERS} and, of the player updates, its
 * own player's alone; one with no {@link HostedGenerator#GROUND} no {@link #ITEMS}.
 */
public final class HostedView {

    private HostedView() {}

    public static final int PLAYERS = 84;
    public static final int NPCS = 85;
    public static final int PLAYER_UPDATES = 86;
    public static final int NPC_UPDATES = 87;
    public static final int SCENERY = 88;
    public static final int BOUNDARIES = 89;
    public static final int ITEMS = 90;
    public static final int CLEARS = 91;

    public static final int KEPT = 0;
    public static final int MOVED = 1;
    public static final int TURNED = 2;
    public static final int REMOVED = 3;
    public static final int ADDED = 4;

    /**
     * {@code view}, the custom client's frames of a view update as {@link Outbox#take} hands them over, written to
     * {@code out} as records for the bot of {@code interests} whose player is {@code index}, on a world whose items carry a
     * noted byte or not.
     */
    public static void write(byte[] view, Outbox out, int interests, int index, boolean notes) {
        int at = 0;
        while (at < view.length) {
            int size = (view[at] & 0xFF) << 8 | view[at + 1] & 0xFF;
            int opcode = view[at + 2] & 0xFF;
            In in = new In(view, at + 3, at + size);
            at += size;
            switch (opcode) {
                case 191 -> {
                    if ((interests & HostedGenerator.PLAYERS) != 0) {
                        mobs(in, out, false);
                    }
                }
                case 79 -> mobs(in, out, true);
                case 234 -> playerUpdates(in, out, (interests & HostedGenerator.PLAYERS) != 0 ? -1 : index);
                case 104 -> npcUpdates(in, out);
                case 48 -> objects(in, out, SCENERY);
                case 91 -> objects(in, out, BOUNDARIES);
                case 99 -> {
                    if ((interests & HostedGenerator.GROUND) != 0) {
                        items(in, out, notes);
                    }
                }
                case 213 -> {
                    // The appearance keepalive: no record, a bot draws nothing.
                }
                case 211 -> {
                    out.begin(CLEARS);
                    while (in.more()) {
                        out.writeShort(in.u16()).writeShort(in.u16());
                    }
                    out.end();
                }
                default -> throw new IllegalStateException("a view update of opcode " + opcode + ", which no VIEW record carries");
            }
        }
    }

    /** SEND_PLAYER_COORDS or SEND_NPC_COORDS, as the custom client reads its bits. */
    private static void mobs(In in, Outbox out, boolean npcs) {
        out.begin(npcs ? NPCS : PLAYERS);
        if (!npcs) {
            out.writeShort(in.bits(11)).writeShort(in.bits(13)).writeByte(in.bits(4));
        }
        int known = in.bits(8);
        out.writeByte(known);
        for (int i = 0; i < known; i++) {
            if (in.bits(1) == 0) {
                out.writeByte(KEPT);
            } else if (in.bits(1) == 0) {
                out.writeByte(MOVED).writeByte(in.bits(3));
            } else {
                int high = in.bits(2);
                if (high == 3) {
                    out.writeByte(REMOVED);
                } else {
                    out.writeByte(TURNED).writeByte(high << 2 | in.bits(2));
                }
            }
        }
        int entry = npcs ? 38 : 27;
        while (in.bitsLeft() >= entry) {
            out.writeByte(ADDED).writeShort(in.bits(npcs ? 12 : 11)).writeByte(offset(in.bits(6))).writeByte(offset(in.bits(6)))
                    .writeByte(in.bits(4));
            if (npcs) {
                out.writeShort(in.bits(10));
            }
        }
        out.end();
    }

    /** {@code DataConversions.getMobCoordOffset}'s inverse: a 6-bit offset, 32 and over negative. */
    private static int offset(int b) {
        return b > 31 ? b - 64 : b;
    }

    /** SEND_UPDATE_PLAYERS; with {@code only} at or past 0, that player's entries alone, none written for none. */
    private static void playerUpdates(In in, Outbox out, int only) {
        int count = in.u16();
        Outbox.Mark mark = out.mark();
        out.begin(PLAYER_UPDATES);
        int countAt = out.position();
        out.writeShort(count);
        int kept = 0;
        while (in.more()) {
            int from = out.position();
            int index = in.u16();
            int type = in.u8();
            out.writeShort(index).writeByte(type);
            switch (type) {
                case 0 -> out.writeShort(in.u16());
                case 1 -> {
                    out.writeInt(in.i32());
                    string(out, in.line());
                }
                case 6 -> string(out, in.line());
                case 7 -> {
                    out.writeInt(in.i32()).writeByte(in.u8()).writeByte(in.u8());
                    string(out, in.line());
                }
                case 2 -> out.writeByte(in.u8()).writeByte(in.u8()).writeByte(in.u8());
                case 3, 4 -> out.writeShort(in.u16()).writeShort(in.u16());
                case 5 -> {
                    string(out, in.line());
                    int worn = in.u8();
                    out.writeByte(worn);
                    for (int i = 0; i < worn; i++) {
                        out.writeShort(in.u16());
                    }
                    for (int i = 0; i < 6; i++) {
                        out.writeByte(in.u8());
                    }
                    int clan = in.u8();
                    out.writeByte(clan);
                    if (clan == 1) {
                        string(out, in.line());
                    }
                    out.writeByte(in.u8()).writeByte(in.u8()).writeByte(in.u8()).writeInt(in.i32());
                }
                case 9 -> out.writeByte(in.u8()).writeByte(in.u8());
                default -> throw new IllegalStateException("a player update of type " + type);
            }
            if (only >= 0 && index != only) {
                out.truncate(from);
            } else {
                kept++;
            }
        }
        if (only >= 0) {
            out.putShort(countAt, kept);
        }
        out.end();
        if (only >= 0 && kept == 0) {
            out.rollBack(mark);
        }
    }

    /** SEND_UPDATE_NPC. */
    private static void npcUpdates(In in, Outbox out) {
        out.begin(NPC_UPDATES);
        out.writeShort(in.u16());
        while (in.more()) {
            out.writeShort(in.u16());
            int type = in.u8();
            out.writeByte(type);
            switch (type) {
                case 1 -> {
                    out.writeShort(in.u16());
                    string(out, in.line());
                }
                case 2 -> out.writeByte(in.u8()).writeByte(in.u8()).writeByte(in.u8());
                case 3, 4 -> out.writeShort(in.u16()).writeShort(in.u16());
                default -> throw new IllegalStateException("an NPC update of type " + type);
            }
        }
        out.end();
    }

    /** SEND_SCENERY_HANDLER or SEND_BOUNDARY_HANDLER. */
    private static void objects(In in, Outbox out, int kind) {
        out.begin(kind);
        while (in.more()) {
            out.writeShort(in.u16()).writeByte(in.u8()).writeByte(in.u8()).writeByte(in.u8());
        }
        out.end();
    }

    /** SEND_GROUND_ITEM_HANDLER: 255 for out of range, an id past 32767 a removal. */
    private static void items(In in, Outbox out, boolean notes) {
        out.begin(ITEMS);
        while (in.more()) {
            int first = in.u8();
            if (first == 255) {
                out.writeByte(2).writeShort(0);
            } else {
                int id = first << 8 | in.u8();
                out.writeByte(id >= 32768 ? 1 : 0).writeShort(id & 0x7FFF);
            }
            out.writeByte(in.u8()).writeByte(in.u8()).writeByte(notes ? in.u8() : 0);
        }
        out.end();
    }

    private static void string(Outbox o, String s) {
        byte[] b = s.getBytes(StandardCharsets.UTF_8);
        o.writeShort(b.length).write(b);
    }

    /** A frame's payload, read as the custom client reads it. */
    private static final class In {
        private final byte[] b;
        private int at;
        private final int end;
        private int bit;

        In(byte[] b, int from, int end) {
            this.b = b;
            this.at = from;
            this.end = end;
        }

        boolean more() {
            return at < end;
        }

        int u8() {
            if (at >= end) {
                throw new IllegalStateException("a view update read past its end");
            }
            return b[at++] & 0xFF;
        }

        int u16() {
            return u8() << 8 | u8();
        }

        int i32() {
            return u16() << 16 | u16();
        }

        /** {@code Outbox.writeString}'s: UTF-8 to the line's end. */
        String line() {
            int from = at;
            int c;
            do {
                c = u8();
            } while (c != 10);
            return new String(b, from, at - 1 - from, StandardCharsets.UTF_8);
        }

        int bits(int n) {
            int v = 0;
            for (int i = 0; i < n; i++) {
                if (at * 8 + bit >= end * 8) {
                    throw new IllegalStateException("a view update's bits read past its end");
                }
                v = v << 1 | (b[at + bit / 8] >> 7 - bit % 8) & 1;
                bit++;
            }
            return v;
        }

        int bitsLeft() {
            return (end - at) * 8 - bit;
        }
    }
}
