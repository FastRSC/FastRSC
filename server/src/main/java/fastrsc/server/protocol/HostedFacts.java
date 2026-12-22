package fastrsc.server.protocol;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.function.IntPredicate;

/**
 * What a seat's player is told, as one normalized line a fact, read two ways: from the custom client's packets as the
 * custom client reads them (the lab's {@code world/own/client.ts}), and from a hosted seat's records
 * ({@link HostedGenerator}, docs/hosted-engine.md §3). Each line is the hosted record's kind name, then its fields in
 * order, space-separated: numbers in decimal, strings quoted, a list's count before its items, an absent optional
 * item {@code -}, a sleep image in hex. The engine's reader renders its records the same way
 * ({@code engine/src/link/records.rs}), against {@code hosted-record-vectors.txt}. The relabel replay reads a recorded
 * connection's packets and its seat's records with it, through the host's {@code GameServer.engineFacts}.
 */
public final class HostedFacts {

    private HostedFacts() {}

    /** A frame of the custom framing: its opcode or kind, and its body. */
    public record Frame(int op, byte[] body) {}

    /** The frames of {@code b}, each a u16 of its whole size, its opcode or kind, its body. */
    public static List<Frame> frames(byte[] b, int from, int to) {
        List<Frame> out = new ArrayList<>();
        int at = from;
        while (at < to) {
            int size = (b[at] & 0xFF) << 8 | b[at + 1] & 0xFF;
            if (size < 3 || at + size > to) {
                throw new IllegalArgumentException("a frame of " + size + " bytes at " + at + " of " + to);
            }
            out.add(new Frame(b[at + 2] & 0xFF, java.util.Arrays.copyOfRange(b, at + 3, at + size)));
            at += size;
        }
        return out;
    }

    public static List<Frame> frames(byte[] b) {
        return frames(b, 0, b.length);
    }

    /** The records of a seat's bot's memory and its character's saves, which no custom client's packet tells of. */
    public static final java.util.Set<Integer> SEAT_ONLY = java.util.Set.of(HostedGenerator.MEMORY, HostedGenerator.SAVE);

    /**
     * The custom client's view packets, which a seat is not sent (its view is the engine's), and the server configs, which
     * a seat is not sent either (the engine has the realm's).
     */
    public static final java.util.Set<Integer> VIEW = java.util.Set.of(191, 79, 234, 104, 48, 91, 99, 211, 19);

    /**
     * The custom client's packets a seat is sent nothing for: the welcome screen (182), a sound (204), the lockstep
     * bundle's end (248), the account's recovery and details screens (224, 232).
     */
    public static final java.util.Set<Integer> NOT_SENT = java.util.Set.of(182, 204, 248, 224, 232);

    /** How the custom client reads its items: which stack, and whether the world's offers carry a noted byte. */
    public record Reading(IntPredicate stackable, boolean notes) {}

    /** The facts of one of the custom client's packets: none for a view packet or one a seat is not sent. */
    public static List<String> custom(Frame f, Reading at) {
        if (VIEW.contains(f.op()) || NOT_SENT.contains(f.op())) {
            return List.of();
        }
        In r = new In(f.body());
        Line l = new Line();
        switch (f.op()) {
            case 25 -> l.kind("WORLD_INFO").n(r.u16()).n(r.u16()).n(r.u16()).n(r.u16()).n(r.u16());
            case 131 -> {
                l.kind("MESSAGE").n(r.i32());
                l.n(r.u8());
                int info = r.u8();
                l.n(info).s(r.line());
                l.s((info & 1) != 0 ? r.line() : "");
                if ((info & 1) != 0) {
                    r.line();
                }
                l.s((info & 2) != 0 ? r.line() : "");
            }
            case 53 -> {
                int n = r.u8();
                l.kind("INVENTORY").n(n);
                for (int i = 0; i < n; i++) {
                    int id = r.u16();
                    boolean wielded = r.u8() != 0;
                    boolean noted = r.u8() != 0;
                    long amount = at.stackable().test(id) || noted ? r.i32() : 1;
                    l.n(id).n(amount).n((wielded ? 1 : 0) | (noted ? 2 : 0));
                }
            }
            case 90 -> {
                l.kind("INVENTORY_ITEM").n(r.u8());
                int v = r.u16();
                int id = v & 0x7FFF;
                boolean noted = r.u8() != 0;
                long amount = at.stackable().test(id) || noted ? r.i32() : 1;
                l.n(id).n(amount).n((v >= 0x8000 ? 1 : 0) | (noted ? 2 : 0));
                // An emptied slot's three zero fields: the client reads the id alone.
                r.rest();
            }
            case 123 -> l.kind("INVENTORY_REMOVE").n(r.u8());
            case 156 -> {
                int n = (r.left() - 1) / 6;
                int[] cur = new int[n];
                int[] max = new int[n];
                for (int i = 0; i < n; i++) {
                    cur[i] = r.u8();
                }
                for (int i = 0; i < n; i++) {
                    max[i] = r.u8();
                }
                l.kind("STATS").n(n);
                for (int i = 0; i < n; i++) {
                    l.n(cur[i]).n(max[i]).n(r.u32());
                }
                l.n(r.u8());
            }
            case 159 -> l.kind("STAT").n(r.u8()).n(r.u8()).n(r.u8()).n(r.u32());
            case 33 -> l.kind("EXPERIENCE").n(r.u8()).n(r.u32());
            case 114 -> l.kind("FATIGUE").n(r.u16()).n(r.u16());
            case 4 -> l.kind("LOGOUT");
            case 183 -> l.kind("CANT_LOGOUT");
            case 5 -> {
                if (r.u8() == 0) {
                    int n = r.u8();
                    l.kind("QUESTS").n(n);
                    for (int i = 0; i < n; i++) {
                        l.n(r.i32()).n(r.i32()).s(r.line());
                    }
                } else {
                    l.kind("QUEST").n(r.i32()).n(r.i32());
                }
            }
            case 254 -> {
                int n = r.u8();
                l.kind("EQUIPMENT").n(n);
                for (int i = 0; i < n; i++) {
                    int slot = r.u8();
                    int id = r.u16();
                    l.n(slot).n(id).n(at.stackable().test(id) ? r.i32() : 1);
                }
            }
            case 255 -> {
                int slot = r.u8();
                int id = r.u16();
                l.kind("EQUIPMENT_SLOT").n(slot).n(id).n(id == 0xFFFF ? 0 : at.stackable().test(id) ? r.i32() : 1);
            }
            case 153 -> {
                int[] bytes = {r.u8(), r.u8(), r.u8(), r.u8(), r.u8()};
                l.kind("EQUIPMENT_STATS");
                for (int b : bytes) {
                    int v = r.i32();
                    if ((v & 0xFF) != b) {
                        throw new IllegalArgumentException("a bonus's byte " + b + " beside its int " + v);
                    }
                    l.n(v);
                }
            }
            case 206 -> l.kind("PRAYERS").flags(r.rest());
            case 129 -> l.kind("COMBAT_STYLE").n(r.u8());
            case 34 -> l.kind("XP_FROZEN").n(r.u8());
            case 240 -> l.kind("GAME_SETTINGS").n(r.u8()).n(r.u8()).n(r.u8()).flags(r.rest());
            case 51 -> l.kind("PRIVACY").n(r.u8()).n(r.u8()).n(r.u8()).n(r.u8());
            case 245 -> {
                int n = r.u8();
                l.kind("MENU").n(n);
                for (int i = 0; i < n; i++) {
                    l.s(r.line());
                }
            }
            case 252 -> l.kind("MENU_CLOSE");
            case 222, 89 -> l.kind("BOX").n(f.op() == 222 ? 1 : 0).s(r.line());
            case 42 -> {
                int n = r.u16();
                l.kind("BANK_OPEN").n(r.u16()).n(n);
                for (int i = 0; i < n; i++) {
                    l.n(r.u16()).n(r.i32());
                }
            }
            case 249 -> l.kind("BANK_SLOT").n(r.u8()).n(r.u16()).n(r.i32());
            case 203 -> l.kind("BANK_CLOSE");
            case 150 -> {
                l.kind("BANK_PRESET").n(r.u16()).n(30);
                for (int i = 0; i < 30; i++) {
                    if (r.peek() == 0xFF) {
                        r.u8();
                        l.none();
                        continue;
                    }
                    int id = r.u16();
                    boolean noted = r.u8() == 1;
                    l.n(id).n(noted ? 1 : 0).n(at.stackable().test(id) || noted ? r.i32() : 1);
                }
                l.n(14);
                for (int i = 0; i < 14; i++) {
                    if (r.peek() == 0xFF) {
                        r.u8();
                        l.none();
                        continue;
                    }
                    int id = r.u16();
                    l.n(id).n(at.stackable().test(id) ? r.i32() : 1);
                }
            }
            case 101 -> {
                int n = r.u8();
                l.kind("SHOP_OPEN").n(r.u8()).n(r.u8()).n(r.u8()).n(r.u8()).n(n);
                for (int i = 0; i < n; i++) {
                    l.n(r.u16()).n(r.u16()).n(r.u16());
                }
            }
            case 137 -> l.kind("SHOP_CLOSE");
            case 117 -> l.kind("SLEEP").hex(r.rest());
            case 244 -> l.kind("SLEEP_FATIGUE").n(r.u16()).n(r.u16());
            case 194 -> l.kind("SLEEP_WRONG");
            case 84 -> l.kind("SLEEP_END");
            case 83 -> l.kind("DEATH");
            case 52 -> l.kind("SYSTEM_UPDATE").n(r.u16());
            case 134 -> {
                int action = r.u8();
                int delay = 0;
                int count = 0;
                if (action > 0 && action != 2) {
                    if (action == 1) {
                        delay = r.u16();
                    }
                    count = r.u8();
                }
                l.kind("PROGRESS").n(action).n(delay).n(count);
            }
            case 111 -> l.kind("TUTORIAL").n(r.u8());
            case 115 -> l.kind("BLACK_HOLE").n(r.u8());
            case 113 -> {
                int iface = r.u8();
                int action = r.u8();
                l.kind("IRON_MAN").n(iface).n(action);
                if (action == 0) {
                    l.n(r.u8()).n(r.u8());
                } else {
                    l.n(0).n(0);
                }
            }
            case 59 -> l.kind("APPEARANCE_SCREEN");
            case 250 -> {
                int[] counts = {r.i32(), r.i32(), r.i32(), r.i32(), r.i32(), r.i32()};
                int n = counts[2];
                byte[] bits = r.rest();
                l.kind("UNLOCKED_APPEARANCES").n(n);
                for (int i = 0; i < n; i++) {
                    l.n(bits[i >> 3] >> (7 - (i & 7)) & 1);
                }
            }
            case 147 -> l.kind("NPC_KILLS").n(r.i32()).n(r.i32()).n(r.i32());
            case 92 -> l.kind("TRADE_OPEN").n(r.u16());
            case 97 -> {
                l.kind("TRADE_OFFERS");
                offer(l, r, at.notes());
                offer(l, r, at.notes());
            }
            case 15, 162 -> l.kind("TRADE_ACCEPTED").n(f.op() == 162 ? 1 : 0).n(r.u8());
            case 20 -> {
                l.kind("TRADE_CONFIRM").s(r.line());
                offer(l, r, at.notes());
                offer(l, r, at.notes());
            }
            case 128 -> l.kind("TRADE_CLOSE");
            case 176 -> l.kind("DUEL_OPEN").n(r.u16());
            case 6 -> {
                l.kind("DUEL_OFFER");
                offer(l, r, at.notes());
            }
            case 30 -> l.kind("DUEL_RULES").n(r.u8()).n(r.u8()).n(r.u8()).n(r.u8());
            case 210, 253 -> l.kind("DUEL_ACCEPTED").n(f.op() == 253 ? 1 : 0).n(r.u8());
            case 172 -> {
                l.kind("DUEL_CONFIRM").s(r.line());
                offer(l, r, at.notes());
                offer(l, r, at.notes());
                l.n(r.u8()).n(r.u8()).n(r.u8()).n(r.u8());
            }
            case 225 -> l.kind("DUEL_CLOSE");
            case 120 -> l.kind("PRIVATE_MESSAGE").s(r.line()).s(r.line()).n(r.i32()).s(ChatCipher.decode(r.rest()));
            case 87 -> l.kind("PRIVATE_MESSAGE_SENT").s(r.line()).s(ChatCipher.decode(r.rest()));
            case 149 -> l.kind("FRIEND").s(r.line()).s(r.line()).n(r.u8()).s(r.left() > 0 ? r.line() : "");
            case 109 -> {
                int n = r.u8();
                l.kind("IGNORES").n(n);
                for (int i = 0; i < n; i++) {
                    String name = twice(r);
                    l.s(name).s(twice(r));
                }
            }
            case 237 -> l.kind("IGNORE_RENAMED").s(twice(r)).s(twice(r)).n(r.u8());
            case 36 -> l.kind("BUBBLE").n(r.u8()).n(r.i8()).n(r.i8());
            case 118 -> l.kind("KILL_FEED").s(r.line()).s(r.line()).n(r.i32());
            case 116 -> {
                switch (r.u8()) {
                    case 0 -> {
                        l.kind("PARTY").s(r.line()).n(r.u8());
                        int n = r.u8();
                        l.n(n);
                        for (int i = 0; i < n; i++) {
                            l.s(r.line());
                            for (int k = 0; k < 11; k++) {
                                l.n(r.u8());
                            }
                            l.n(r.i64());
                        }
                    }
                    case 1 -> l.kind("PARTY_LEAVE");
                    case 2 -> l.kind("PARTY_INVITE").s(r.line()).s(r.line());
                    case 3 -> l.kind("PARTY_SETTINGS").n(r.u8()).n(r.u8()).n(r.u8()).n(r.u8()).n(r.u8());
                    case 4 -> {
                        int n = r.u16();
                        l.kind("PARTY_LIST").n(n);
                        for (int i = 0; i < n; i++) {
                            l.n(r.u16()).n(r.u8()).n(r.u8()).n(r.i32());
                            rank(r, i);
                        }
                    }
                    default -> throw new IllegalArgumentException("a party action");
                }
            }
            case 112 -> {
                switch (r.u8()) {
                    case 0 -> {
                        l.kind("CLAN").s(r.line()).s(r.line()).s(r.line()).n(r.u8());
                        int n = r.u8();
                        l.n(n);
                        for (int i = 0; i < n; i++) {
                            l.s(r.line()).n(r.u8()).n(r.u8());
                        }
                    }
                    case 1 -> l.kind("CLAN_LEAVE");
                    case 2 -> l.kind("CLAN_INVITE").s(r.line()).s(r.line());
                    case 3 -> l.kind("CLAN_SETTINGS").n(r.u8()).n(r.u8()).n(r.u8()).n(r.u8()).n(r.u8());
                    case 4 -> {
                        int n = r.u16();
                        l.kind("CLAN_LIST").n(n);
                        for (int i = 0; i < n; i++) {
                            l.n(r.u16()).s(r.line()).s(r.line()).n(r.u8()).n(r.u8()).n(r.i32());
                            rank(r, i);
                        }
                    }
                    default -> throw new IllegalArgumentException("a clan action");
                }
            }
            case 98 -> l.kind("EXP_SHARED").n(r.u16());
            case 148 -> l.kind("PK_POINTS").n(r.i64());
            case 144 -> l.kind("PK_POINTS_SCREEN");
            case 132 -> {
                if (r.u8() == 0) {
                    l.kind("AUCTION_CLEAR");
                } else {
                    int n = r.u16();
                    l.kind("AUCTION").n(n);
                    for (int i = 0; i < n; i++) {
                        l.n(r.i32()).n(r.i32()).n(r.i32()).n(r.i32());
                        int mine = r.u8();
                        l.n(mine).s(mine != 0 ? "" : r.line()).n(r.u8());
                    }
                }
            }
            case 135 -> l.kind("BANK_PIN_SCREEN").n(r.u8());
            case 133 -> {
                l.kind("TRAWLER").n(r.u8());
                int action = r.u8();
                l.n(action);
                if (action == 1) {
                    l.n(r.u16()).n(r.u16()).n(r.u8()).n(r.u8());
                } else {
                    l.n(0).n(0).n(0).n(0);
                }
            }
            case 136 -> {
                l.kind("ONLINE_LIST").n(r.u16());
                List<String> players = new ArrayList<>();
                while (r.left() > 0) {
                    players.add(new Line().s(r.line()).n(r.i32()).s(r.line()).toString());
                }
                l.n(players.size());
                for (String p : players) {
                    l.raw(p);
                }
            }
            default -> throw new IllegalArgumentException("the custom client's packet " + f.op());
        }
        if (r.left() != 0) {
            throw new IllegalArgumentException(r.left() + " bytes past packet " + f.op() + "'s fields");
        }
        return List.of(l.toString());
    }

    private static void offer(Line l, In r, boolean notes) {
        int n = r.u8();
        l.n(n);
        for (int i = 0; i < n; i++) {
            int id = r.u16();
            int noted = notes ? r.u8() != 0 ? 1 : 0 : 0;
            l.n(id).n(r.i32()).n(noted);
        }
    }

    private static String twice(In r) {
        String a = r.line();
        String b = r.line();
        if (!a.equals(b)) {
            throw new IllegalArgumentException("a name twice: " + a + ", " + b);
        }
        return a;
    }

    private static void rank(In r, int i) {
        int rank = r.u16();
        if (rank != i + 1) {
            throw new IllegalArgumentException("a listed rank " + rank + " at " + i);
        }
    }

    /**
     * Each hosted record's fields, by kind: {@code u8 i8 u16 u32 i32 i64 str}, {@code rest} (the rest of the record, in
     * hex), {@code nN[…]} a list of a uN count, {@code ?[…]} a u8 1 and the group, or a u8 0 for none.
     */
    static final Map<Integer, String[]> LAYOUT = Map.ofEntries(
            layout(HostedGenerator.WORLD_INFO, "WORLD_INFO", "u16 u16 u16 u16 u16"),
            layout(HostedGenerator.MESSAGE, "MESSAGE", "i32 u8 u8 str str str"),
            layout(HostedGenerator.INVENTORY, "INVENTORY", "n8[ u16 i32 u8 ]"),
            layout(HostedGenerator.INVENTORY_ITEM, "INVENTORY_ITEM", "u8 u16 i32 u8"),
            layout(HostedGenerator.INVENTORY_REMOVE, "INVENTORY_REMOVE", "u8"),
            layout(HostedGenerator.STATS, "STATS", "n8[ u8 u8 u32 ] u8"),
            layout(HostedGenerator.STAT, "STAT", "u8 u8 u8 u32"),
            layout(HostedGenerator.EXPERIENCE, "EXPERIENCE", "u8 u32"),
            layout(HostedGenerator.FATIGUE, "FATIGUE", "u16 u16"),
            layout(HostedGenerator.LOGOUT, "LOGOUT", ""),
            layout(HostedGenerator.CANT_LOGOUT, "CANT_LOGOUT", ""),
            layout(HostedGenerator.HIDDEN_NPCS, "HIDDEN_NPCS", "n16[ u16 ]"),
            layout(HostedGenerator.QUESTS, "QUESTS", "n8[ i32 i32 str ]"),
            layout(HostedGenerator.QUEST, "QUEST", "i32 i32"),
            layout(HostedGenerator.EQUIPMENT, "EQUIPMENT", "n8[ u8 u16 i32 ]"),
            layout(HostedGenerator.EQUIPMENT_SLOT, "EQUIPMENT_SLOT", "u8 u16 i32"),
            layout(HostedGenerator.EQUIPMENT_STATS, "EQUIPMENT_STATS", "i32 i32 i32 i32 i32"),
            layout(HostedGenerator.PRAYERS, "PRAYERS", "n8[ u8 ]"),
            layout(HostedGenerator.COMBAT_STYLE, "COMBAT_STYLE", "u8"),
            layout(HostedGenerator.XP_FROZEN, "XP_FROZEN", "u8"),
            layout(HostedGenerator.GAME_SETTINGS, "GAME_SETTINGS", "u8 u8 u8 n8[ u8 ]"),
            layout(HostedGenerator.PRIVACY, "PRIVACY", "u8 u8 u8 u8"),
            layout(HostedGenerator.MENU, "MENU", "n8[ str ]"),
            layout(HostedGenerator.MENU_CLOSE, "MENU_CLOSE", ""),
            layout(HostedGenerator.BOX, "BOX", "u8 str"),
            layout(HostedGenerator.BANK_OPEN, "BANK_OPEN", "u16 n16[ u16 i32 ]"),
            layout(HostedGenerator.BANK_SLOT, "BANK_SLOT", "u8 u16 i32"),
            layout(HostedGenerator.BANK_CLOSE, "BANK_CLOSE", ""),
            layout(HostedGenerator.BANK_PRESET, "BANK_PRESET", "u16 n8[ ?[ u16 u8 i32 ] ] n8[ ?[ u16 i32 ] ]"),
            layout(HostedGenerator.SHOP_OPEN, "SHOP_OPEN", "u8 u8 u8 u8 n8[ u16 u16 u16 ]"),
            layout(HostedGenerator.SHOP_CLOSE, "SHOP_CLOSE", ""),
            layout(HostedGenerator.SLEEP, "SLEEP", "rest"),
            layout(HostedGenerator.SLEEP_FATIGUE, "SLEEP_FATIGUE", "u16 u16"),
            layout(HostedGenerator.SLEEP_WRONG, "SLEEP_WRONG", ""),
            layout(HostedGenerator.SLEEP_END, "SLEEP_END", ""),
            layout(HostedGenerator.DEATH, "DEATH", ""),
            layout(HostedGenerator.SYSTEM_UPDATE, "SYSTEM_UPDATE", "u16"),
            layout(HostedGenerator.PROGRESS, "PROGRESS", "u8 u16 u8"),
            layout(HostedGenerator.TUTORIAL, "TUTORIAL", "u8"),
            layout(HostedGenerator.BLACK_HOLE, "BLACK_HOLE", "u8"),
            layout(HostedGenerator.IRON_MAN, "IRON_MAN", "u8 u8 u8 u8"),
            layout(HostedGenerator.APPEARANCE_SCREEN, "APPEARANCE_SCREEN", ""),
            layout(HostedGenerator.UNLOCKED_APPEARANCES, "UNLOCKED_APPEARANCES", "n8[ u8 ]"),
            layout(HostedGenerator.NPC_KILLS, "NPC_KILLS", "i32 i32 i32"),
            layout(HostedGenerator.TRADE_OPEN, "TRADE_OPEN", "u16"),
            layout(HostedGenerator.TRADE_OFFERS, "TRADE_OFFERS", "n8[ u16 i32 u8 ] n8[ u16 i32 u8 ]"),
            layout(HostedGenerator.TRADE_ACCEPTED, "TRADE_ACCEPTED", "u8 u8"),
            layout(HostedGenerator.TRADE_CONFIRM, "TRADE_CONFIRM", "str n8[ u16 i32 u8 ] n8[ u16 i32 u8 ]"),
            layout(HostedGenerator.TRADE_CLOSE, "TRADE_CLOSE", ""),
            layout(HostedGenerator.DUEL_OPEN, "DUEL_OPEN", "u16"),
            layout(HostedGenerator.DUEL_OFFER, "DUEL_OFFER", "n8[ u16 i32 u8 ]"),
            layout(HostedGenerator.DUEL_RULES, "DUEL_RULES", "u8 u8 u8 u8"),
            layout(HostedGenerator.DUEL_ACCEPTED, "DUEL_ACCEPTED", "u8 u8"),
            layout(HostedGenerator.DUEL_CONFIRM, "DUEL_CONFIRM", "str n8[ u16 i32 u8 ] n8[ u16 i32 u8 ] u8 u8 u8 u8"),
            layout(HostedGenerator.DUEL_CLOSE, "DUEL_CLOSE", ""),
            layout(HostedGenerator.PRIVATE_MESSAGE, "PRIVATE_MESSAGE", "str str i32 str"),
            layout(HostedGenerator.PRIVATE_MESSAGE_SENT, "PRIVATE_MESSAGE_SENT", "str str"),
            layout(HostedGenerator.FRIEND, "FRIEND", "str str u8 str"),
            layout(HostedGenerator.IGNORES, "IGNORES", "n8[ str str ]"),
            layout(HostedGenerator.IGNORE_RENAMED, "IGNORE_RENAMED", "str str u8"),
            layout(HostedGenerator.BUBBLE, "BUBBLE", "u8 i8 i8"),
            layout(HostedGenerator.KILL_FEED, "KILL_FEED", "str str i32"),
            layout(HostedGenerator.PARTY, "PARTY", "str u8 n8[ str u8 u8 u8 u8 u8 u8 u8 u8 u8 u8 u8 i64 ]"),
            layout(HostedGenerator.PARTY_LEAVE, "PARTY_LEAVE", ""),
            layout(HostedGenerator.PARTY_INVITE, "PARTY_INVITE", "str str"),
            layout(HostedGenerator.PARTY_SETTINGS, "PARTY_SETTINGS", "u8 u8 u8 u8 u8"),
            layout(HostedGenerator.PARTY_LIST, "PARTY_LIST", "n16[ u16 u8 u8 i32 ]"),
            layout(HostedGenerator.CLAN, "CLAN", "str str str u8 n8[ str u8 u8 ]"),
            layout(HostedGenerator.CLAN_LEAVE, "CLAN_LEAVE", ""),
            layout(HostedGenerator.CLAN_INVITE, "CLAN_INVITE", "str str"),
            layout(HostedGenerator.CLAN_SETTINGS, "CLAN_SETTINGS", "u8 u8 u8 u8 u8"),
            layout(HostedGenerator.CLAN_LIST, "CLAN_LIST", "n16[ u16 str str u8 u8 i32 ]"),
            layout(HostedGenerator.EXP_SHARED, "EXP_SHARED", "u16"),
            layout(HostedGenerator.PK_POINTS, "PK_POINTS", "i64"),
            layout(HostedGenerator.PK_POINTS_SCREEN, "PK_POINTS_SCREEN", ""),
            layout(HostedGenerator.AUCTION_CLEAR, "AUCTION_CLEAR", ""),
            layout(HostedGenerator.AUCTION, "AUCTION", "n16[ i32 i32 i32 i32 u8 str u8 ]"),
            layout(HostedGenerator.BANK_PIN_SCREEN, "BANK_PIN_SCREEN", "u8"),
            layout(HostedGenerator.TRAWLER, "TRAWLER", "u8 u8 u16 u16 u8 u8"),
            layout(HostedGenerator.ONLINE_LIST, "ONLINE_LIST", "u16 n16[ str i32 str ]"),
            layout(HostedGenerator.MEMORY, "MEMORY", "u8 u8 u8 rest"),
            layout(HostedGenerator.SAVE, "SAVE", "u8"));

    private static Map.Entry<Integer, String[]> layout(int kind, String name, String fields) {
        return Map.entry(kind, new String[] {name, fields});
    }

    /** The kind's name. */
    public static String name(int kind) {
        String[] l = LAYOUT.get(kind);
        if (l == null) {
            throw new IllegalArgumentException("a hosted record of kind " + kind);
        }
        return l[0];
    }

    /** A hosted record's fact. */
    public static String hosted(Frame f) {
        String[] layout = LAYOUT.get(f.op());
        if (layout == null) {
            throw new IllegalArgumentException("a hosted record of kind " + f.op());
        }
        In r = new In(f.body());
        Line l = new Line().kind(layout[0]);
        String[] tokens = layout[1].isEmpty() ? new String[0] : layout[1].split(" ");
        int end = group(tokens, 0, r, l);
        if (end != tokens.length) {
            throw new IllegalStateException("a layout's unmatched ]");
        }
        if (r.left() != 0) {
            throw new IllegalArgumentException(r.left() + " bytes past a " + layout[0]);
        }
        return l.toString();
    }

    /** Reads {@code tokens} from {@code at} to their group's end; the index past it. */
    private static int group(String[] t, int at, In r, Line l) {
        while (at < t.length) {
            String k = t[at];
            switch (k) {
                case "]" -> {
                    return at;
                }
                case "u8" -> l.n(r.u8());
                case "i8" -> l.n(r.i8());
                case "u16" -> l.n(r.u16());
                case "u32" -> l.n(r.u32());
                case "i32" -> l.n(r.i32());
                case "i64" -> l.n(r.i64());
                case "str" -> l.s(r.str());
                case "rest" -> l.hex(r.rest());
                case "n8[", "n16[" -> {
                    int n = k.equals("n8[") ? r.u8() : r.u16();
                    l.n(n);
                    int end = skip(t, at + 1);
                    for (int i = 0; i < n; i++) {
                        group(t, at + 1, r, l);
                    }
                    at = end;
                }
                case "?[" -> {
                    int end = skip(t, at + 1);
                    if (r.u8() != 0) {
                        group(t, at + 1, r, l);
                    } else {
                        l.none();
                    }
                    at = end;
                }
                default -> throw new IllegalStateException("a layout's " + k);
            }
            at++;
        }
        return at;
    }

    /** The index of the ] that closes the group from {@code at}. */
    private static int skip(String[] t, int at) {
        int depth = 0;
        for (int i = at; i < t.length; i++) {
            if (t[i].endsWith("[")) {
                depth++;
            } else if (t[i].equals("]")) {
                if (depth == 0) {
                    return i;
                }
                depth--;
            }
        }
        throw new IllegalStateException("a layout's unclosed group");
    }

    /** A fact's line. */
    static final class Line {
        private final StringBuilder b = new StringBuilder();

        Line kind(String k) {
            b.append(k);
            return this;
        }

        Line n(long v) {
            b.append(' ').append(v);
            return this;
        }

        Line s(String s) {
            b.append(' ').append(quote(s));
            return this;
        }

        /** Another line's fields, as written. */
        Line raw(String fields) {
            b.append(fields);
            return this;
        }

        Line none() {
            b.append(" -");
            return this;
        }

        Line hex(byte[] bytes) {
            b.append(" x").append(HexFormat.of().formatHex(bytes));
            return this;
        }

        Line flags(byte[] bytes) {
            n(bytes.length);
            for (byte x : bytes) {
                n(x & 0xFF);
            }
            return this;
        }

        @Override
        public String toString() {
            return b.toString();
        }
    }

    /** A string quoted: a backslash before each backslash and quote, tabs, line ends and other controls as \\uXXXX. */
    public static String quote(String s) {
        StringBuilder b = new StringBuilder(s.length() + 2).append('"');
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == '"' || c == '\\') {
                b.append('\\').append(c);
            } else if (c < 0x20 || c == 0x7F) {
                b.append(String.format("\\u%04x", (int) c));
            } else {
                b.append(c);
            }
        }
        return b.append('"').toString();
    }

    /** A body read in order. */
    static final class In {
        private final byte[] b;
        private int at;

        In(byte[] b) {
            this.b = b;
        }

        int left() {
            return b.length - at;
        }

        private void need(int n) {
            if (left() < n) {
                throw new IllegalArgumentException(n + " bytes wanted, " + left() + " left");
            }
        }

        int peek() {
            need(1);
            return b[at] & 0xFF;
        }

        int u8() {
            need(1);
            return b[at++] & 0xFF;
        }

        int i8() {
            need(1);
            return b[at++];
        }

        int u16() {
            need(2);
            int v = (b[at] & 0xFF) << 8 | b[at + 1] & 0xFF;
            at += 2;
            return v;
        }

        int i32() {
            need(4);
            int v = (b[at] & 0xFF) << 24 | (b[at + 1] & 0xFF) << 16 | (b[at + 2] & 0xFF) << 8 | b[at + 3] & 0xFF;
            at += 4;
            return v;
        }

        long u32() {
            return i32() & 0xFFFFFFFFL;
        }

        long i64() {
            return (long) i32() << 32 | u32();
        }

        String str() {
            int n = u16();
            need(n);
            String s = new String(b, at, n, StandardCharsets.UTF_8);
            at += n;
            return s;
        }

        /** The custom client's line: its UTF-8 bytes to a newline. */
        String line() {
            ByteArrayOutputStream o = new ByteArrayOutputStream();
            while (true) {
                int c = u8();
                if (c == 10) {
                    return o.toString(StandardCharsets.UTF_8);
                }
                o.write(c);
            }
        }

        byte[] rest() {
            byte[] r = java.util.Arrays.copyOfRange(b, at, b.length);
            at = b.length;
            return r;
        }
    }
}
