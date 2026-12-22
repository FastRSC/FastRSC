package fastrsc.server.protocol;

import fastrsc.server.net.Frame;
import java.io.ByteArrayOutputStream;
import java.lang.reflect.RecordComponent;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.SplittableRandom;

/**
 * Each hosted command with fields drawn at random, beside the custom client's packet for the same fields as the client
 * writes it (Client_Base's mudclient.java, and the lab's play/encode.ts, which writes them as the client does): what
 * {@link HostedDecoder} must read as the custom parser reads the packet.
 */
public final class HostedCommandSamples {

    private HostedCommandSamples() {}

    /** A command's kind and fields, and the client's packet: its opcode and its payload, which only the bank's notes flag shapes. */
    public record Sample(int kind, byte[] fields, int opcode, byte[] payload, byte[] payloadWithBankNotes) {

        public byte[] payload(ParseContext c) {
            return c.wantBankNotes() ? payloadWithBankNotes : payload;
        }

        public Inbound hosted(ParseContext c) {
            return HostedDecoder.INSTANCE.decode(new Frame(kind, fields, fields.length + 1, true, fields.length, null, false, true), c);
        }

        public Inbound custom(ParseContext c) {
            byte[] p = payload(c);
            return Codecs.decoder(ClientProfile.Family.CUSTOM).decode(new Frame(opcode, p, p.length + 3, true, p.length), c);
        }
    }

    /** A parse state: the player's and the world's. */
    public record State(boolean loggedIn, boolean duelDeclinable, boolean wantBankNotes, boolean wantDropX, boolean wantEquipmentTab)
            implements ParseContext {

        /** Every combination. */
        public static List<State> all() {
            List<State> out = new ArrayList<>();
            for (int bits = 0; bits < 32; bits++) {
                out.add(new State((bits & 1) != 0, (bits & 2) != 0, (bits & 4) != 0, (bits & 8) != 0, (bits & 16) != 0));
            }
            return out;
        }

        @Override
        public byte[] decryptRsa(byte[] block) {
            throw new UnsupportedOperationException();
        }
    }

    /** The two writers: the command's fields, and the client's payload (twice, without and with the bank's notes flag). */
    public static final class Two {
        final ByteArrayOutputStream h = new ByteArrayOutputStream();
        final ByteArrayOutputStream c = new ByteArrayOutputStream();
        final ByteArrayOutputStream n = new ByteArrayOutputStream();

        public Two u8(int v) {
            return h8(v).c8(v);
        }

        public Two u16(int v) {
            return h16(v).c16(v);
        }

        public Two u32(int v) {
            return h32(v).c32(v);
        }

        public Two h8(int v) {
            h.write(v);
            return this;
        }

        public Two h16(int v) {
            return h8(v >> 8).h8(v);
        }

        public Two h32(int v) {
            return h16(v >> 16).h16(v);
        }

        public Two c8(int v) {
            c.write(v);
            n.write(v);
            return this;
        }

        public Two c16(int v) {
            return c8(v >> 8).c8(v);
        }

        public Two c32(int v) {
            return c16(v >> 16).c16(v);
        }

        /** A byte of the client's payload on a world with bank notes alone. */
        public Two notes8(int v) {
            n.write(v);
            return this;
        }

        public Two hStr(String s) {
            byte[] b = s.getBytes(StandardCharsets.UTF_8);
            h16(b.length);
            h.writeBytes(b);
            return this;
        }

        public Two cBytes(byte[] b) {
            c.writeBytes(b);
            n.writeBytes(b);
            return this;
        }

        /** {@code putString}: the text's bytes and a newline (RSBuffer.java). */
        public Two line(String s) {
            return hStr(s).cBytes(s.getBytes(StandardCharsets.UTF_8)).c8(10);
        }

        /** {@code putNullThenString}: a zero, each char as the client's byte, a zero (RSBuffer.java). */
        public Two nullLine(String s) {
            hStr(s).c8(0);
            for (int i = 0; i < s.length(); i++) {
                c8(ChatCipher.clientByte(s.charAt(i)));
            }
            return c8(0);
        }

        /** {@code putEncryptedString} (RSBufferUtils.java). */
        public Two cipher(String s) {
            return hStr(s).cBytes(ChatCipher.encode(s));
        }

        public Sample sample(int kind, int opcode) {
            return new Sample(kind, h.toByteArray(), opcode, c.toByteArray(), n.toByteArray());
        }
    }

    /** Chars a text is drawn from: letters, marks, Latin-1, Windows-1252's specials, others the client sends as '?'. */
    private static final String CHARS = "abcXYZ019 .,!?:;'-_@~\u00e9\u00fc\u00ff\u00a0\u20ac\u0153\u2122\u0100\u4e2d\ud83d\ude00\t\r";

    public static String text(SplittableRandom r, int most) {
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

    /** A u16 field's value, the ends and -1 among them. */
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

    /** A slot: -1, a worn item's, a third of the time. */
    private static int slot(SplittableRandom r) {
        return r.nextInt(3) == 0 ? 0xFFFF : r.nextInt(3) == 0 ? u16(r) : r.nextInt(30);
    }

    /** A command of {@code kind}, its fields drawn from {@code r}. */
    public static Sample sample(int kind, SplittableRandom r) {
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
                // A worn item's: the slot -1, then its id (play/encode.ts use_on_boundary).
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
                // A worn item's id after the amount (mudclient.java:13354-13359; play/encode.ts equipment_command).
                int slot = slot(r);
                int worn = u16(r);
                t.u16(slot).u32(u32(r)).h16(worn);
                if (slot == 0xFFFF) {
                    t.c16(worn);
                }
                yield t.u8(u8(r)).sample(kind, 90);
            }
            case HostedDecoder.ITEM_DROP -> {
                // The amount on every world, a worn item's id after it (mudclient.java:13412-13454).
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
                // The noted byte only on a world with bank notes (BankInterface.java, CustomBankInterface.java sendWithdraw).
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
                // A PIN, or "cancel" with the value 1 (BankPinInterface.java:66-68, :154-156).
                int value = r.nextInt(4) == 0 ? u8(r) : r.nextInt(2);
                yield t.c8(8).u8(value).line(value == 1 ? "cancel" : text(r, 6)).sample(kind, 199);
            }
            case HostedDecoder.AUCTION -> {
                // Each action's ints (AuctionHouse.java:170-183, :439-461, :987-1001).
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

    /** An offer as the client writes it: each item's noted a u16 (play/encode.ts offerList), the command's a byte. */
    private static Two offer(Two t, SplittableRandom r, int most) {
        int n = r.nextInt(most + 1);
        t.u8(n);
        for (int i = 0; i < n; i++) {
            int noted = r.nextInt(8) == 0 ? u8(r) : r.nextInt(2);
            t.u16(u16(r)).u32(u32(r)).h8(noted).c16(noted);
        }
        return t;
    }

    /** Whether two records are equal, their arrays by content. */
    public static boolean same(Inbound a, Inbound b) {
        if (a == null || b == null || a.getClass() != b.getClass()) {
            return a == b;
        }
        try {
            for (RecordComponent rc : a.getClass().getRecordComponents()) {
                if (!Objects.deepEquals(rc.getAccessor().invoke(a), rc.getAccessor().invoke(b))) {
                    return false;
                }
            }
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
        return true;
    }

    /** A record shown with its arrays' contents. */
    public static String show(Inbound a) {
        if (a == null) {
            return "null";
        }
        StringBuilder s = new StringBuilder(a.getClass().getSimpleName()).append('[');
        try {
            for (RecordComponent rc : a.getClass().getRecordComponents()) {
                Object v = rc.getAccessor().invoke(a);
                s.append(rc.getName()).append('=').append(v != null && v.getClass().isArray() ? java.util.Arrays.deepToString(new Object[] {v})
                        : Objects.toString(v)).append(' ');
            }
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
        return s.append(']').toString();
    }
}
