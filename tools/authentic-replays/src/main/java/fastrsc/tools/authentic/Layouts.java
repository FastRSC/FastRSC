package fastrsc.tools.authentic;

import java.util.function.IntPredicate;

/**
 * Upstream's protocol-235 layouts as decoders: the server's from {@code Payload235Generator.generate}
 * (net/rsc/generators/impl/Payload235Generator.java:106-688) with the contents
 * {@code GameStateUpdater} puts in the mob, appearance and location structs, the client's from
 * {@code Payload235Parser.parse} (net/rsc/parsers/impl/Payload235Parser.java:309-730). A decoder reads
 * a real packet the way upstream would have written or read it; a packet it does not fit exactly is
 * a mismatch.
 *
 * <p>Player chat is never printed: public chat, private messages and the names that come with them
 * show as their length only.
 */
public final class Layouts {

    /** How a packet fits its upstream layout. */
    public enum Fit {
        /** The layout reads the payload exactly. */
        EXACT,
        /** The layout reads past the end. */
        OVERRUN,
        /** The layout ends before the payload does. */
        TRAILING,
        /** The layout reads a value it does not allow (an unknown update type, a missing string zero). */
        INVALID,
        /** Upstream has no layout for the opcode. */
        NONE
    }

    /** A packet's fit, the fields read, and the reason when it does not fit. */
    public record Check(Fit fit, String fields, String reason) {}

    private static IntPredicate stackable = id -> false;

    private Layouts() {}

    /** Item ids whose inventory entries carry an amount; upstream reads them from its item defs. */
    public static void stackable(IntPredicate p) {
        stackable = p;
    }

    /** The fields upstream's layout reads, or null when it has none or the packet does not fit. */
    public static String describe(Packet p) {
        Check c = check(p);
        return c.fit == Fit.EXACT ? c.fields : null;
    }

    public static Check check(Packet p) {
        if (p.connect()) {
            return new Check(Fit.EXACT, p.fromServer() ? "response " + (p.payload()[0] & 0xFF) : "login block", null);
        }
        Payload r = p.read();
        StringBuilder s = new StringBuilder();
        try {
            boolean known = p.fromServer() ? server(p.opcode(), r, s) : client(p.opcode(), r, s);
            if (!known) {
                return new Check(Fit.NONE, null, "no upstream layout");
            }
        } catch (Payload.Overrun e) {
            return new Check(Fit.OVERRUN, s.toString(), e.getMessage());
        } catch (Invalid e) {
            return new Check(Fit.INVALID, s.toString(), e.getMessage());
        }
        if (!r.done()) {
            return new Check(Fit.TRAILING, s.toString(), r.remaining() + " bytes left");
        }
        return new Check(Fit.EXACT, s.toString(), null);
    }

    /** A value the layout does not allow. */
    static final class Invalid extends RuntimeException {
        Invalid(String message) {
            super(message);
        }
    }

    private static void items(Payload r, StringBuilder s, boolean intAmounts) {
        int n = r.u8();
        s.append(n).append(" items");
        for (int i = 0; i < n; i++) {
            int id = r.u16();
            int amount = intAmounts ? r.s32() : r.shortInt();
            s.append(' ').append(id).append('x').append(amount);
        }
    }

    private static boolean server(int opcode, Payload r, StringBuilder s) {
        switch (opcode) {
            case 4, 165, 183, 59, 213, 224, 232, 83, 194, 84, 128, 225, 203, 137, 252 -> { }
            case 222, 89 -> s.append('"').append(r.quoted()).append('"');
            case 245 -> {
                int n = r.u8();
                s.append(n).append(" options:");
                for (int i = 0; i < n; i++) {
                    s.append(" \"").append(r.quoted()).append('"');
                }
            }
            case 111 -> s.append("tutorial ").append(r.u8());
            case 52 -> s.append("timer ").append(r.u16());
            case 156 -> {
                s.append("current");
                for (int i = 0; i < 18; i++) {
                    s.append(' ').append(r.u8());
                }
                s.append(" max");
                for (int i = 0; i < 18; i++) {
                    s.append(' ').append(r.u8());
                }
                s.append(" xp");
                for (int i = 0; i < 18; i++) {
                    s.append(' ').append(r.s32());
                }
                s.append(" qp ").append(r.u8());
            }
            case 159 -> s.append("stat ").append(r.u8()).append(' ').append(r.u8()).append('/').append(r.u8()).append(" xp ").append(r.s32());
            case 33 -> s.append("stat ").append(r.u8()).append(" xp ").append(r.s32());
            case 153 -> s.append("armour ").append(r.u8()).append(" aim ").append(r.u8()).append(" power ").append(r.u8())
                .append(" magic ").append(r.u8()).append(" prayer ").append(r.u8());
            case 5 -> {
                for (int i = 0; i < 50; i++) {
                    s.append(r.u8());
                }
            }
            case 206 -> {
                while (!r.done()) {
                    s.append(r.u8());
                }
            }
            case 114, 244 -> s.append("fatigue ").append(r.u16());
            case 204 -> s.append("sound ").append(r.quoted());
            case 36 -> s.append("type ").append(r.u8()).append(" at ").append(r.s8()).append(',').append(r.s8());
            case 240 -> s.append("camera ").append(r.u8()).append(" mouse ").append(r.u8()).append(" sound ").append(r.u8());
            case 51 -> s.append("chat ").append(r.u8()).append(" pm ").append(r.u8()).append(" trade ").append(r.u8()).append(" duel ").append(r.u8());
            case 92, 176 -> s.append("index ").append(r.u16());
            case 15, 162, 210, 253 -> s.append("accepted ").append(r.u8());
            case 20 -> {
                s.append("<name ").append(r.quoted().length()).append("> ");
                items(r, s, true);
                s.append(" / ");
                items(r, s, true);
            }
            case 97, 6 -> items(r, s, true);
            case 30 -> s.append("retreat ").append(r.u8()).append(" magic ").append(r.u8()).append(" prayer ").append(r.u8())
                .append(" weapons ").append(r.u8());
            case 172 -> {
                s.append("<name ").append(r.quoted().length()).append("> ");
                items(r, s, true);
                s.append(" / ");
                items(r, s, true);
                s.append(" rules ").append(r.u8()).append(r.u8()).append(r.u8()).append(r.u8());
            }
            case 117 -> {
                s.append("image ").append(r.remaining()).append(" bytes");
                r.skip(r.remaining());
            }
            case 149 -> {
                s.append("<name ").append(r.quoted().length()).append("> <former ").append(r.quoted().length()).append("> status ");
                s.append(r.u8());
                if (!r.done()) {
                    s.append(" world \"").append(r.quoted()).append('"');
                }
            }
            case 237 -> {
                for (int i = 0; i < 4; i++) {
                    s.append("<name ").append(r.quoted().length()).append("> ");
                }
                s.append("existing ").append(r.u8());
            }
            case 109 -> {
                int n = r.u8();
                s.append(n).append(" ignored");
                for (int i = 0; i < n * 4; i++) {
                    r.quoted();
                }
            }
            case 53 -> {
                int n = r.u8();
                s.append(n).append(" items");
                for (int i = 0; i < n; i++) {
                    int v = r.u16();
                    int id = v & 0x7FFF;
                    s.append(' ').append(id);
                    if ((v & 0x8000) != 0) {
                        s.append('w');
                    }
                    if (stackable.test(id)) {
                        s.append('x').append(r.shortInt());
                    }
                }
            }
            case 123 -> s.append("slot ").append(r.u8());
            case 90 -> {
                s.append("slot ").append(r.u8());
                int v = r.u16();
                int id = v & 0x7FFF;
                s.append(' ').append(id);
                if ((v & 0x8000) != 0) {
                    s.append('w');
                }
                if (v == 0 && r.remaining() == 6 && !stackable.test(0)) {
                    s.append(" null ").append(r.u16()).append(' ').append(r.s32());
                } else if (stackable.test(id)) {
                    s.append('x').append(r.shortInt());
                }
            }
            case 42 -> {
                int n = r.u8();
                s.append(n).append(" of ").append(r.u8());
                for (int i = 0; i < n; i++) {
                    s.append(' ').append(r.u16()).append('x').append(r.shortInt());
                }
            }
            case 249 -> s.append("slot ").append(r.u8()).append(' ').append(r.u16()).append('x').append(r.shortInt());
            case 101 -> {
                int n = r.u8();
                s.append(n).append(" items general ").append(r.u8()).append(" sell ").append(r.u8()).append(" buy ").append(r.u8())
                    .append(" sensitivity ").append(r.u8());
                for (int i = 0; i < n; i++) {
                    s.append(' ').append(r.u16()).append('x').append(r.u16()).append('/').append(r.u16());
                }
            }
            case 131 -> {
                int type = r.u8();
                int info = r.u8();
                s.append("type ").append(type).append(" info ").append(info).append(" \"").append(r.quoted()).append('"');
                if ((info & 1) != 0) {
                    s.append(" <sender ").append(r.quoted().length()).append("> <sender ").append(r.quoted().length()).append('>');
                }
                if ((info & 2) != 0) {
                    s.append(" colour ").append(r.quoted());
                }
            }
            case 120 -> {
                s.append("<name ").append(r.quoted().length()).append("> <former ").append(r.quoted().length()).append("> icon ")
                    .append(r.u8()).append(" id ").append(Long.toHexString(r.u64()));
                s.append(" <message ").append(r.rscString().length()).append('>');
            }
            case 87 -> s.append("<name ").append(r.quoted().length()).append("> <message ").append(r.rscString().length()).append('>');
            case 182 -> s.append("ip ").append(r.u8()).append('.').append(r.u8()).append('.').append(r.u8()).append('.').append(r.u8())
                .append(" days ").append(r.u16()).append(" recovery ").append(r.u8()).append(" unread ").append(r.u16());
            case 25 -> s.append("index ").append(r.u16()).append(" plane ").append(r.u16()).append('x').append(r.u16())
                .append(" floor ").append(r.u16()).append(" spacing ").append(r.u16());
            case 191 -> playerCoords(r, s);
            case 79 -> npcCoords(r, s);
            case 104 -> npcUpdates(r, s);
            case 234 -> playerUpdates(r, s);
            case 48 -> {
                int n = 0;
                while (!r.done()) {
                    int id = r.u16();
                    s.append(n++ == 0 ? "" : " ").append(id).append('@').append(r.s8()).append(',').append(r.s8());
                }
            }
            case 91 -> {
                int n = 0;
                while (!r.done()) {
                    int id = r.u16();
                    s.append(n++ == 0 ? "" : " ").append(id).append('@').append(r.s8()).append(',').append(r.s8()).append('/').append(r.u8());
                }
            }
            case 99 -> {
                int n = 0;
                while (!r.done()) {
                    s.append(n++ == 0 ? "" : " ");
                    if (r.peek() == 255) {
                        r.u8();
                        s.append("clear");
                    } else {
                        int id = r.u16();
                        s.append((id & 0x8000) != 0 ? "-" : "+").append(id & 0x7FFF);
                    }
                    s.append('@').append(r.s8()).append(',').append(r.s8());
                }
            }
            case 211 -> {
                int n = 0;
                while (!r.done()) {
                    s.append(n++ == 0 ? "" : " ").append(r.s16()).append(',').append(r.s16());
                }
            }
            default -> {
                return false;
            }
        }
        return true;
    }

    /** 235's player coordinates (GameStateUpdater.java:384-452): own x 11, y 13, sprite 4, the known players, then new ones. */
    private static void playerCoords(Payload r, StringBuilder s) {
        r.startBits();
        s.append("at ").append(r.bits(11)).append(',').append(r.bits(13)).append(" sprite ").append(r.bits(4));
        int known = r.bits(8);
        s.append(" known ").append(known);
        mobUpdates(r, s, known);
        int added = 0;
        while (r.bitsLeft() >= 25) {
            r.bits(11);
            r.bits(5);
            r.bits(5);
            r.bits(4);
            added++;
        }
        s.append(" new ").append(added);
        padding(r);
    }

    /** 235's NPC coordinates (GameStateUpdater.java:200-281): the known NPCs, then new ones of 12+5+5+4+10 bits. */
    private static void npcCoords(Payload r, StringBuilder s) {
        r.startBits();
        int known = r.bits(8);
        s.append("known ").append(known);
        mobUpdates(r, s, known);
        int added = 0;
        while (r.bitsLeft() >= 36) {
            r.bits(12);
            r.bits(5);
            r.bits(5);
            r.bits(4);
            r.bits(10);
            added++;
        }
        s.append(" new ").append(added);
        padding(r);
    }

    private static void mobUpdates(Payload r, StringBuilder s, int known) {
        int moved = 0;
        int turned = 0;
        int removed = 0;
        for (int i = 0; i < known; i++) {
            if (r.bits(1) == 0) {
                continue;
            }
            if (r.bits(1) == 0) {
                r.bits(3);
                moved++;
            } else if (r.bits(2) == 3) {
                removed++;
            } else {
                r.bits(2);
                turned++;
            }
        }
        s.append(" (moved ").append(moved).append(" turned ").append(turned).append(" removed ").append(removed).append(')');
    }

    private static void padding(Payload r) {
        int left = r.bitsLeft();
        if (left >= 8) {
            throw new Invalid(left + " bits after the last whole entry");
        }
        if (left > 0 && r.bits(left) != 0) {
            throw new Invalid("non-zero padding");
        }
        r.endBits();
    }

    /** 235's NPC updates (GameStateUpdater.java:505-570): chat (1) and damage (2) only. */
    private static void npcUpdates(Payload r, StringBuilder s) {
        int n = r.u16();
        s.append(n).append(" updates");
        for (int i = 0; i < n; i++) {
            int index = r.u16();
            int type = r.u8();
            s.append(" [").append(index).append(' ');
            switch (type) {
                case 1 -> s.append("says to ").append(r.s16()).append(" \"").append(r.rscString()).append('"');
                case 2 -> s.append("hit ").append(r.u8()).append(' ').append(r.u8()).append('/').append(r.u8());
                default -> throw new Invalid("npc update type " + type);
            }
            s.append(']');
        }
    }

    /** 235's player updates (GameStateUpdater.java:684-1039), types 0 to 6. */
    private static void playerUpdates(Payload r, StringBuilder s) {
        int n = r.u16();
        s.append(n).append(" updates");
        for (int i = 0; i < n; i++) {
            int index = r.u16();
            int type = r.u8();
            s.append(" [").append(index).append(' ');
            switch (type) {
                case 0 -> s.append("bubble ").append(r.u16());
                case 1 -> s.append("chat icon ").append(r.u8()).append(" <").append(r.rscString().length()).append('>');
                case 2 -> s.append("hit ").append(r.u8()).append(' ').append(r.u8()).append('/').append(r.u8());
                case 3 -> s.append("projectile ").append(r.u16()).append(" at npc ").append(r.u16());
                case 4 -> s.append("projectile ").append(r.u16()).append(" at player ").append(r.u16());
                case 5 -> {
                    s.append("appearance ").append(r.u16());
                    s.append(" <name ").append(r.quoted().length()).append("> <name ").append(r.quoted().length()).append('>');
                    int worn = r.u8();
                    s.append(" worn");
                    for (int k = 0; k < worn; k++) {
                        s.append(' ').append(r.u8());
                    }
                    s.append(" colours ").append(r.u8()).append(' ').append(r.u8()).append(' ').append(r.u8()).append(' ').append(r.u8());
                    s.append(" level ").append(r.u8()).append(" skull ").append(r.u8());
                }
                case 6 -> s.append("says \"").append(r.rscString()).append('"');
                default -> throw new Invalid("player update type " + type);
            }
            s.append(']');
        }
    }

    private static boolean client(int opcode, Payload r, StringBuilder s) {
        switch (opcode) {
            case 67, 84, 102, 31, 212, 166, 176, 77, 197, 55, 230, 104 -> { }
            case 29 -> s.append("style ").append(r.u8());
            case 235 -> {
                for (int i = 0; i < 8; i++) {
                    s.append(r.u8()).append(' ');
                }
            }
            case 116 -> s.append("option ").append(r.u8());
            case 216 -> s.append("<chat ").append(r.rscString().length()).append('>');
            case 38 -> s.append("command <").append(r.quoted().length()).append('>');
            case 195, 167, 132, 241 -> s.append("<name ").append(r.quoted().length()).append('>');
            case 218 -> s.append("<name ").append(r.quoted().length()).append("> <message ").append(r.rscString().length()).append('>');
            case 22, 23 -> s.append(r.u16()).append('x').append(r.s32()).append(" magic ").append(Integer.toHexString(r.s32()));
            case 236, 221 -> s.append(r.u16()).append(" stock ").append(r.u16()).append(" amount ").append(r.u16());
            case 170, 169, 90, 246 -> s.append("slot ").append(r.u16());
            case 53 -> s.append("at ").append(r.u16()).append(',').append(r.u16()).append(" item ").append(r.u16()).append(" slot ").append(r.u16());
            case 91 -> s.append("slots ").append(r.u16()).append(' ').append(r.u16());
            case 161 -> s.append("at ").append(r.u16()).append(',').append(r.u16()).append(" dir ").append(r.u8()).append(" slot ").append(r.u16());
            case 115 -> s.append("at ").append(r.u16()).append(',').append(r.u16()).append(" slot ").append(r.u16());
            case 135, 113 -> s.append("index ").append(r.u16()).append(" slot ").append(r.u16());
            case 59 -> s.append("at ").append(r.u16()).append(',').append(r.u16());
            case 247 -> {
                if (r.length() > 0) {
                    s.append("at ").append(r.u16()).append(',').append(r.u16()).append(" item ").append(r.u16());
                }
            }
            case 136, 79 -> s.append("at ").append(r.u16()).append(',').append(r.u16());
            case 14, 127 -> s.append("at ").append(r.u16()).append(',').append(r.u16()).append(" dir ").append(r.u8());
            case 190, 202, 153, 171, 165, 103, 142 -> s.append("index ").append(r.u16());
            case 229, 50, 4 -> s.append("target ").append(r.u16()).append(" spell ").append(r.u16());
            case 137 -> s.append("spell ").append(r.u16());
            case 180 -> s.append("at ").append(r.u16()).append(',').append(r.u16()).append(" dir ").append(r.u8()).append(" spell ").append(r.u16());
            case 99, 158 -> s.append("at ").append(r.u16()).append(',').append(r.u16()).append(" spell ").append(r.u16());
            case 249 -> s.append("at ").append(r.u16()).append(',').append(r.u16()).append(" item ").append(r.u16()).append(" spell ").append(r.u16());
            case 33, 46 -> items(r, s, true);
            case 8 -> s.append("rules ").append(r.u8()).append(r.u8()).append(r.u8()).append(r.u8());
            case 60, 254 -> s.append("prayer ").append(r.u8());
            case 111 -> s.append("setting ").append(r.u8()).append(" = ").append(r.u8());
            case 64 -> s.append("chat ").append(r.u8()).append(" pm ").append(r.u8()).append(" trade ").append(r.u8()).append(" duel ").append(r.u8());
            case 206 -> s.append("<name ").append(r.quoted().length()).append("> reason ").append(r.u8()).append(" mute ").append(r.u8());
            case 45 -> s.append("delay ").append(r.u8()).append(" word <").append(r.quoted().length()).append('>');
            case 187, 16 -> {
                s.append("from ").append(r.u16()).append(',').append(r.u16());
                int steps = r.remaining() / 2;
                s.append(' ').append(steps).append(" steps");
                for (int i = 0; i < steps; i++) {
                    r.s8();
                    r.s8();
                }
            }
            default -> {
                return false;
            }
        }
        return true;
    }

    /**
     * {@code Payload235Parser.isPossiblyValid} (net/rsc/parsers/impl/Payload235Parser.java:734-997): whether
     * upstream's decoder lets a client packet through, tried as 235 and then as 175
     * (net/RSCProtocolDecoder.java:188-191).
     */
    public static boolean upstreamAccepts(int opcode, int payloadLength) {
        int n = payloadLength;
        boolean as235 = switch (opcode) {
            case 67, 31, 102, 176, 197, 77, 166, 55, 230, 104, 212, 84 -> n == 0;
            case 16, 187 -> n >= 4;
            case 59, 8, 50, 135, 229, 113, 4, 91, 136, 79, 64 -> n == 4;
            case 29, 116, 60, 254 -> n == 1;
            case 235, 249, 53 -> n == 8;
            case 132, 195, 167, 241 -> n >= 3 && n <= 22;
            case 218 -> n >= 6;
            case 33, 46 -> n >= 1;
            case 14, 127 -> n == 5;
            case 180, 161 -> n == 7;
            case 153, 202, 190, 171, 103, 142, 165, 170, 169, 90, 246, 137 -> n == 2;
            case 247, 158, 99, 115, 236, 221 -> n == 6;
            case 111 -> n == 2;
            case 216, 38 -> n >= 2;
            case 206 -> n >= 5 && n <= 24;
            case 22, 23 -> n == 10;
            case 45 -> n >= 3;
            default -> false;
        };
        if (as235) {
            return true;
        }
        return switch (opcode) {
            case 197, 247, 196 -> n == 0;
            case 25 -> n > 0;
            case 208 -> n >= 15;
            case 253 -> n >= 8;
            default -> false;
        };
    }
}
