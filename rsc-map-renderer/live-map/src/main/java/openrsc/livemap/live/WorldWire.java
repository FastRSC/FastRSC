package openrsc.livemap.live;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/**
 * The world's binary frames, of one format, {@link #FORMAT}: a world's players, NPCs and ground items, and the scenery
 * that differs from the map, as rows of {@link #COLUMNS}, a tick's changes to them in a few bits each (a step is three
 * bits and a bit of a bitmap), and a world feed's hello, chat, teleport bubbles, projectiles, ticks timed and memory
 * read. One frame
 * is one WebSocket binary message; on a feed's byte stream each is preceded by its length as a varint.
 *
 * <p>A frame starts with its kind, {@link #HELLO}, {@link #TICK}, {@link #DETAILS} (a world feed's, to a reader that
 * asks), or {@link #DEFLATED} and another frame raw-deflated. A hello: its format, the world, its realm and name, the
 * interval and the game tick's ms. A tick: its flags ({@code 1} full), the tick, a section of each of the {@link #MOBS}
 * in that order, the chat lines, the teleport bubbles, the projectiles, the live ticks timed and the memory read, then a
 * section of each
 * of the {@link #SCENERY}. A section is the rows gone, the rows new or replacing another mob's at their key (full
 * records), the rows that took one step and changed nothing else their record would carry (the steps: a line over the
 * head the chat carries is not in the record), and the rows changed (patch records). A row the reader already holds is
 * named by its rank: its place, from 0, among the keys of the class it held before the frame, in ascending order
 * ({@link Keys}); a full record's row by its key. Each list is in ascending order with each rank or key written as its
 * gap from the last, and a row appears in a section once. The steps are {@code 2n} and {@code n} ranks as gaps, or
 * {@code 2n + 1} and a bitmap over the rows held (rank {@code r} is bit {@code r % 8} of byte {@code r / 8}); then each
 * step's direction, three bits each from the low bits up. A full frame holds every row as a full record and replaces
 * whatever the reader held. A reader applies the gone rows, then the full records, then the steps and patches, then the
 * chat.
 *
 * <p>A patch record is a head byte, then what it names: its low four bits the motion (0 none, 1 to 8 one step in
 * {@link #DX}/{@link #DZ}'s direction {@code m - 1}, which also turns the row's {@code dir} to it, 9 the place as two
 * varints), then bit 4 {@code dir}, bit 5 {@code hp}, bit 6 a hit this tick ({@code dmg}, its tick the frame's), bit
 * 7 a varint mask of the other columns, which follow in its order: the id, the name, in combat, skulled and noted as
 * one byte, max hp, combat level, the appearance, an older hit and its tick, the line over the head and its tick, the
 * bubble and its tick, the flags, a player's group or an item's amount, and a player's worn items. A full record is the
 * row's id, then a patch record against an empty row. The {@link #SCENERY}'s ids are nullable numbers, every other
 * class's varints.
 *
 * <p>The chat: the count of lines; then, when there are any, the first line's number ({@code 0} for lines not
 * numbered) and, numbered, the time they were read in epoch ms; then each line: a head byte of its kind
 * ({@link #CHAT_KINDS}) in bits 0 and 1, bit 2 when it is from the name its speaker's row bears, bit 3 when it is the
 * line over the speaker's head this tick, bit 4 when it reaches none of the reader's own characters
 * ({@link Chat#distant}) and bit 5 when the players it was sent to follow ({@link Chat#heard}); numbered and after the
 * first, its number's gap from the last; the speaker's name unless bit 2; the speaker's player key; to whom; the line;
 * with bit 5, the count of the players it was sent to and their keys, ascending, each as its gap from the last (the
 * first from 0). A line without bit 5 was sent to no player. A record leaves out a line over the head that a chat line
 * of bit 3 carries.
 *
 * <p>The teleport bubbles: their count, then each one's six varints ({@link Bubble}): its tile ({@code x},
 * {@code z}), kind, flags and the tile of the player it gives away.
 *
 * <p>The projectiles ({@link Projectile}): their count, then each one's four varints: bit 0 when its caster is an NPC
 * and bit 1 when its victim is, the caster's key, the victim's key and the projectile's type.
 *
 * <p>The ticks timed ({@link TickTime}): their count, then each one's five varints: its tick as the frame's less it, its
 * time on the game thread and how late it started in µs, the KiB the game thread allocated in it plus one (0 unknown)
 * and the players online plus one (0 unknown). Then the memory records ({@link Memory}): their count, then each one's six
 * varints: its tick as the frame's less it, the heap used and committed in KiB, the collections and their pauses' ms
 * since the record before, and the last pause's ms plus one (0 for none yet).
 *
 * <p>Values: varints are unsigned LEB128; a nullable number is 0 for null, else its zigzag plus one; a tick column is
 * nullable and written as the frame's tick less it; a string is 0 for null, an odd {@code 2i + 1} for the section's
 * {@code i}th string again, else {@code 2(n + 1)} and {@code n} bytes of UTF-8.
 */
public final class WorldWire {

    private WorldWire() {}

    /**
     * The format of the frames, which a hello names: the one this class writes and reads. A reader refuses a hello of
     * any other ({@link UnknownFormat}).
     */
    public static final int FORMAT = 10;

    /** A {@link Details} record's bit: its inventory follows. */
    public static final int DETAILS_INVENTORY = 1;

    /** A {@link Details} record's bit: its bank follows. */
    public static final int DETAILS_BANK = 2;

    /** A {@link Details} record's bit: its skills follow. */
    public static final int DETAILS_SKILLS = 4;

    /** A {@link Details} record's bit: its quests' stages follow. */
    public static final int DETAILS_QUESTS = 8;

    /** A {@link Details} record's bit: its cache follows. */
    public static final int DETAILS_CACHE = 16;

    /** A {@link Details} record's bit: its fatigue follows. */
    public static final int DETAILS_FATIGUE = 32;

    /** A {@link Details} record's bit: its equipment follows. */
    public static final int DETAILS_EQUIPMENT = 64;

    /** Every {@link Details} record's bit; a reader takes any other as malformed. */
    public static final int DETAILS_ALL = 127;

    /** A {@link Details} record's cache value's kinds, by their number. */
    public static final List<String> CACHE_KINDS = List.of("int", "string", "boolean", "long");

    public static final int HELLO = 1;
    public static final int TICK = 2;
    /** A frame of another kind, raw-deflated ({@link #deflated}). */
    public static final int DEFLATED = 3;
    /**
     * What some players hold ({@link Details}): a world feed sends it only to a reader that asked for those players, so
     * a reader that never asks never meets one.
     */
    public static final int DETAILS = 4;
    /** The most entries any list of a {@link Details} record holds, past which a reader takes it as malformed. */
    public static final int MAX_HELD = 10_000;
    /** The most bytes a deflated frame may inflate to. */
    static final int MAX_INFLATED = 64 << 20;

    /** The classes of a tick frame, in its order: the {@link #MOBS}, then the {@link #SCENERY}. */
    public static final List<String> CLASSES = List.of("players", "npcs", "ground", "objects", "walls");

    /** The classes whose sections lead a tick frame, before its chat, in their order. */
    public static final List<String> MOBS = List.of("players", "npcs", "ground");

    /**
     * The scenery and boundaries that differ from what the map shows of the world, whose sections follow a tick frame's
     * ticks and memory: rows of {@link #COLUMNS} keyed by tile and direction, an {@code id} of -1 for the map's own
     * object gone. Their ids are written as nullable numbers, so -1 can be.
     */
    public static final List<String> SCENERY = List.of("objects", "walls");

    /** A row's columns: {@link WorldPool}'s, then the flags, a player's group or an item's amount, and noted. */
    public static final List<String> COLUMNS = List.of(
            "key",
            "id",
            "x",
            "z",
            "name",
            "dir",
            "inCombat",
            "hp",
            "maxHp",
            "combatLvl",
            "appearance",
            "skulled",
            "dmg",
            "dmgTick",
            "msg",
            "msgTick",
            "bubble",
            "bubbleTick",
            "flags",
            "group|amount",
            "noted",
            "worn");

    public static final int KEY = 0;
    public static final int ID = 1;
    public static final int X = 2;
    public static final int Z = 3;
    public static final int NAME = 4;
    public static final int DIR = 5;
    public static final int IN_COMBAT = 6;
    public static final int HP = 7;
    public static final int MAX_HP = 8;
    public static final int COMBAT = 9;
    public static final int LOOK = 10;
    public static final int SKULLED = 11;
    public static final int DMG = 12;
    public static final int DMG_TICK = 13;
    public static final int MSG = 14;
    public static final int MSG_TICK = 15;
    public static final int BUBBLE = 16;
    public static final int BUBBLE_TICK = 17;
    public static final int FLAGS = 18;
    public static final int AMOUNT = 19;
    public static final int NOTED = 20;
    /**
     * A player's worn items as {@code slot:id:amount} entries joined by commas in slot order (0 head, 1 cape, 2 amulet,
     * 3 weapon, 4 body, 5 shield, 6 legs, 7 gloves, 8 boots, 9 ring, 10 ammo); null when none or not sent.
     */
    public static final int WORN = 21;

    /** The most worn items a row carries, which a reader takes as malformed beyond. */
    public static final int MAX_WORN = 64;

    public static final int WIDTH = COLUMNS.size();

    /** A step's tile offsets by direction, the game's sprite directions 0 to 7 ({@code Formulae.getDirection}). */
    static final int[] DX = {0, 1, 1, 1, 0, -1, -1, -1};

    static final int[] DZ = {-1, -1, 0, 1, 1, 1, 0, -1};

    static final int MOVE_ABSOLUTE = 9;
    static final int H_DIR = 1 << 4;
    static final int H_HP = 1 << 5;
    static final int H_HIT = 1 << 6;
    static final int H_EXT = 1 << 7;

    static final int EXT_ID = 0;
    static final int EXT_NAME = 1;
    static final int EXT_BOOLS = 2;
    static final int EXT_MAX_HP = 3;
    static final int EXT_COMBAT = 4;
    static final int EXT_LOOK = 5;
    static final int EXT_DMG = 6;
    static final int EXT_MSG = 7;
    static final int EXT_BUBBLE = 8;
    static final int EXT_FLAGS = 9;
    static final int EXT_AMOUNT = 10;
    static final int EXT_WORN = 11;

    /** A chat line's kinds, by their bits in its head. */
    public static final List<String> CHAT_KINDS = List.of("public", "private", "clan", "global");

    static final int CHAT_KIND = 3;
    static final int CHAT_FROM_SPEAKER = 1 << 2;
    static final int CHAT_OVERHEAD = 1 << 3;
    static final int CHAT_DISTANT = 1 << 4;
    static final int CHAT_HEARD = 1 << 5;

    /** A frame that does not read as this format. */
    public static class Malformed extends RuntimeException {
        public Malformed(String why) {
            super(why);
        }
    }

    /**
     * A hello of a format this reader does not read: every frame after it would be misread, so the reader stops. A
     * hello's kind and format come first in every format, so any reader can tell.
     */
    public static final class UnknownFormat extends Malformed {
        private final long format;

        public UnknownFormat(long format) {
            super("the frames are of format " + format + "; this reader reads format " + FORMAT + " only");
            this.format = format;
        }

        public long format() {
            return format;
        }
    }

    // ---- frames as read ----

    /** A frame read. */
    public sealed interface Frame permits Hello, Tick, Details {}

    /** A stack a player holds: its item's id, its amount and its {@link #HELD_NOTED} and {@link #HELD_WIELDED} bits. */
    public record Held(long id, long amount, long bits) {}

    /** A held stack's bit: a bank note of the item. */
    public static final long HELD_NOTED = 1;
    /** A held stack's bit: an inventory item wielded, on a world that wields from the inventory. */
    public static final long HELD_WIELDED = 2;

    /** A skill: its current level, its level as trained ({@code max}) and its experience in quarter points. */
    public record Skill(long current, long max, long xp) {}

    /** A quest's stage, by the quest's id: 0 not started, -1 complete. */
    public record QuestStage(long id, long stage) {}

    /** An item in an equipment slot, the slot its definition's wield position; its bits a {@link Held}'s. */
    public record Worn(long slot, long id, long amount, long bits) {}

    /**
     * One player's details under the key its row goes by: its inventory, in its order; its bank, in its order; its
     * skills, in the game's order; its quests' stages; its cache, by key, each value an {@code Integer}, {@code Long},
     * {@code Boolean} or {@code String} ({@link #CACHE_KINDS}); its fatigue; and its equipment, by slot. {@code name} is
     * the player's, or null for a key whose player has left the world, when the inventory and bank are empty and the
     * rest null. A part null is one the record leaves out: as the last record of the key left it.
     */
    public record PlayerDetails(
            long key,
            @Nullable String name,
            @Nullable List<Held> inventory,
            @Nullable List<Held> bank,
            @Nullable List<Skill> skills,
            @Nullable List<QuestStage> quests,
            @Nullable Map<String, Object> cache,
            @Nullable Long fatigue,
            @Nullable List<Worn> equipment) {

        /** A record of an inventory and a bank, every other part left out. */
        public PlayerDetails(
                long key, @Nullable String name, @Nullable List<Held> inventory, @Nullable List<Held> bank) {
            this(key, name, inventory, bank, null, null, null, null, null);
        }

        public boolean gone() {
            return name == null;
        }

        /** The {@code DETAILS_} bits of the parts this record holds. */
        public int parts() {
            return (inventory != null ? DETAILS_INVENTORY : 0)
                    | (bank != null ? DETAILS_BANK : 0)
                    | (skills != null ? DETAILS_SKILLS : 0)
                    | (quests != null ? DETAILS_QUESTS : 0)
                    | (cache != null ? DETAILS_CACHE : 0)
                    | (fatigue != null ? DETAILS_FATIGUE : 0)
                    | (equipment != null ? DETAILS_EQUIPMENT : 0);
        }
    }

    /**
     * What the players a reader asked a world feed for hold, as of the sample of tick {@code tick}: each one new to the
     * reader's asking, or changed, or gone. Its bytes: {@link #DETAILS}, the tick, the count, then each player's key, its
     * name as a string without back references (0 for gone), and unless gone the {@code DETAILS_} bits of the parts that
     * follow, in the bits' order: the inventory's count and each stack's id, amount and bits; the bank's likewise; the
     * skills' count and each one's current level, max level and experience; the quests' count and each one's id and
     * stage (a nullable number); the cache's count and each entry's key (a string without back references), its kind
     * ({@link #CACHE_KINDS}) and its value: an int's a nullable number, a long's eight bytes from the highest, a
     * boolean's 0 or 1, a string's a string without back references; the fatigue; the equipment's count and each item's
     * slot, id, amount and bits. Every number not said otherwise is a varint.
     */
    public record Details(long tick, List<PlayerDetails> players) implements Frame {}

    /** A {@link Details} frame of {@code players}, as a world feed writes it: a null part left out. */
    public static byte[] details(long tick, List<PlayerDetails> players) {
        Buf out = new Buf(64);
        out.u8(DETAILS);
        out.uvarint(tick);
        out.uvarint(players.size());
        Strings seen = new Strings();
        for (PlayerDetails p : players) {
            out.uvarint(p.key());
            out.nstring(p.name(), null, seen);
            if (p.gone()) {
                continue;
            }
            out.uvarint(p.parts());
            for (List<Held> held : Arrays.asList(p.inventory(), p.bank())) {
                if (held == null) {
                    continue;
                }
                out.uvarint(held.size());
                for (Held h : held) {
                    out.uvarint(h.id());
                    out.uvarint(h.amount());
                    out.uvarint(h.bits());
                }
            }
            if (p.skills() != null) {
                out.uvarint(p.skills().size());
                for (Skill k : p.skills()) {
                    out.uvarint(k.current());
                    out.uvarint(k.max());
                    out.uvarint(k.xp());
                }
            }
            if (p.quests() != null) {
                out.uvarint(p.quests().size());
                for (QuestStage q : p.quests()) {
                    out.uvarint(q.id());
                    out.nint(q.stage());
                }
            }
            if (p.cache() != null) {
                out.uvarint(p.cache().size());
                for (Map.Entry<String, Object> e : p.cache().entrySet()) {
                    out.nstring(e.getKey(), null, seen);
                    switch (e.getValue()) {
                        case Integer v -> {
                            out.uvarint(0);
                            out.nint((long) v);
                        }
                        case String v -> {
                            out.uvarint(1);
                            out.nstring(v, null, seen);
                        }
                        case Boolean v -> {
                            out.uvarint(2);
                            out.uvarint(v ? 1 : 0);
                        }
                        case Long v -> {
                            out.uvarint(3);
                            for (int shift = 56; shift >= 0; shift -= 8) {
                                out.u8((int) (v >>> shift));
                            }
                        }
                        default ->
                            throw new IllegalArgumentException(
                                    "a cache value of " + e.getValue().getClass() + ": " + e.getKey());
                    }
                }
            }
            if (p.fatigue() != null) {
                out.uvarint(p.fatigue());
            }
            if (p.equipment() != null) {
                out.uvarint(p.equipment().size());
                for (Worn w : p.equipment()) {
                    out.uvarint(w.slot());
                    out.uvarint(w.id());
                    out.uvarint(w.amount());
                    out.uvarint(w.bits());
                }
            }
        }
        return out.toByteArray();
    }

    /** A world feed's first frame, of {@link #FORMAT}; {@code tickMs} the game tick's length, 0 for unknown. */
    public record Hello(
            int world, @Nullable String realm, @Nullable String name, int interval, int tickMs) implements Frame {

        public Hello(int world, @Nullable String realm, @Nullable String name, int interval) {
            this(world, realm, name, interval, 0);
        }
    }

    /**
     * A tick frame in live-map's JSON world-delta layout: per class {@code u} rows new or replacing another's,
     * {@code p} {@code [key, column, value, ...]} for the columns that changed, {@code r} keys gone. Rows hold
     * {@code Long}, {@code String} or null, their trailing nulls cut.
     */
    public record Tick(
            long tick,
            boolean full,
            Map<String, ClassDelta> classes,
            List<Chat> chat,
            List<Bubble> bubbles,
            List<TickTime> ticks,
            List<Memory> memory,
            List<Projectile> projectiles)
            implements Frame {

        /** A tick frame without projectiles. */
        public Tick(
                long tick,
                boolean full,
                Map<String, ClassDelta> classes,
                List<Chat> chat,
                List<Bubble> bubbles,
                List<TickTime> ticks,
                List<Memory> memory) {
            this(tick, full, classes, chat, bubbles, ticks, memory, List.of());
        }

        /** A tick frame without teleport bubbles, ticks timed or memory read. */
        public Tick(long tick, boolean full, Map<String, ClassDelta> classes, List<Chat> chat) {
            this(tick, full, classes, chat, List.of());
        }

        /** A tick frame without ticks timed or memory read. */
        public Tick(long tick, boolean full, Map<String, ClassDelta> classes, List<Chat> chat, List<Bubble> bubbles) {
            this(tick, full, classes, chat, bubbles, List.of(), List.of());
        }
    }

    /**
     * A live tick of the world timed on its game thread: its tick; its time there and how late it started against its
     * schedule, in µs; the KiB the game thread allocated in it, -1 unknown; the players online after it, -1 unknown (the
     * public is not sent the count, which holds invisible staff).
     */
    public record TickTime(long tick, long micros, long lateMicros, long allocatedKib, long players) {}

    /**
     * The world's JVM after a live tick, read about once a second: the heap used and committed in KiB, the collections
     * and their pauses' ms since the record before, and the last pause's ms, -1 for none yet.
     */
    public record Memory(
            long tick, long usedKib, long committedKib, long collections, long pausedMs, long lastPauseMs) {}

    /**
     * A teleport or telegrab bubble shown at a tile on the frame's tick: {@code kind} the game's own, 0 a teleport and 1 a
     * telegrab or Iban's magic; {@code flags} the flags column's bits of the player it gives away (1 in the wilderness,
     * where the bubble is or the player stands; 2 opted out; 4 invisible staff), 0 for none; {@code aboutX} and
     * {@code aboutZ} that player's tile. A bubble the server sends a player at a time is one for each.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/ActionSender.java#L1659-L1664">ActionSender.sendTeleBubble</a>
     */
    public record Bubble(long x, long z, long kind, long flags, long aboutX, long aboutZ) {}

    /**
     * A projectile a player or NPC launched at another on the frame's tick, as the game's client is sent it: the caster's
     * key ({@code fromNpc} an NPC's, else a player's), the victim's ({@code toNpc} likewise) and its {@code type}, the
     * client's sprite of it (1 magic, 2 ranged, and the custom ones past them). The client flies it from the caster to
     * the victim over 40 of its frames.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/PacketHandler.java#L2688-L2705">PacketHandler: a player's projectile</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/PacketHandler.java#L1919-L1936">PacketHandler: an NPC's projectile</a>
     */
    public record Projectile(boolean fromNpc, long from, boolean toNpc, long to, long type) {}

    /**
     * A tick frame's classes as live-map's JSON {@code world} delta: {@code full} for a full frame, then each class
     * with its non-empty {@code u}, {@code p} and {@code r}; a full frame gives every class its {@code u}; then, when
     * there are any, {@code bubbles}, each {@code [x, z, kind, flags, aboutX, aboutZ]}, and {@code projectiles}, each
     * {@code [fromClass, from, toClass, to, type]}, a class {@code "players"} or {@code "npcs"}.
     */
    public static Map<String, Object> json(Tick t) {
        Map<String, Object> out = new LinkedHashMap<>();
        if (t.full()) {
            out.put("full", true);
        }
        for (Map.Entry<String, ClassDelta> e : t.classes().entrySet()) {
            ClassDelta c = e.getValue();
            Map<String, Object> d = new LinkedHashMap<>();
            if (!c.u().isEmpty() || t.full()) {
                d.put("u", c.u());
            }
            if (!c.p().isEmpty()) {
                d.put("p", c.p());
            }
            if (!c.r().isEmpty()) {
                d.put("r", c.r());
            }
            if (!d.isEmpty()) {
                out.put(e.getKey(), d);
            }
        }
        if (!t.bubbles().isEmpty()) {
            List<List<Long>> bubbles = new ArrayList<>();
            for (Bubble b : t.bubbles()) {
                bubbles.add(List.of(b.x(), b.z(), b.kind(), b.flags(), b.aboutX(), b.aboutZ()));
            }
            out.put("bubbles", bubbles);
        }
        if (!t.projectiles().isEmpty()) {
            List<List<Object>> projectiles = new ArrayList<>();
            for (Projectile p : t.projectiles()) {
                projectiles.add(List.of(
                        p.fromNpc() ? "npcs" : "players", p.from(), p.toNpc() ? "npcs" : "players", p.to(), p.type()));
            }
            out.put("projectiles", projectiles);
        }
        if (!t.ticks().isEmpty()) {
            List<List<@Nullable Long>> ticks = new ArrayList<>();
            for (TickTime r : t.ticks()) {
                ticks.add(Arrays.asList(
                        r.tick(), r.micros(), r.lateMicros(), orNull(r.allocatedKib()), orNull(r.players())));
            }
            out.put("ticks", ticks);
        }
        if (!t.memory().isEmpty()) {
            List<List<@Nullable Long>> memory = new ArrayList<>();
            for (Memory m : t.memory()) {
                memory.add(Arrays.asList(
                        m.tick(),
                        m.usedKib(),
                        m.committedKib(),
                        m.collections(),
                        m.pausedMs(),
                        orNull(m.lastPauseMs())));
            }
            out.put("memory", memory);
        }
        return out;
    }

    /** One class's part of a {@link Tick}. */
    public record ClassDelta(List<List<@Nullable Object>> u, List<List<@Nullable Object>> p, List<Long> r) {

        public boolean empty() {
            return u.isEmpty() && p.isEmpty() && r.isEmpty();
        }
    }

    /**
     * A chat line: its kind ({@link #CHAT_KINDS}), its speaker and the speaker's player key, -1 for none; its number,
     * 0 for a line not numbered, and when it was read, epoch ms, 0 for a line not numbered; whether it reaches none of
     * the reader's own characters; and the keys of the players whose game clients were sent it, ascending, empty for
     * none.
     */
    public record Chat(
            String kind,
            String from,
            long index,
            @Nullable String to,
            String text,
            long seq,
            long at,
            boolean distant,
            List<Long> heard) {

        public Chat {
            Objects.requireNonNull(heard, "heard");
        }

        /** A line sent to no player. */
        public Chat(
                String kind,
                String from,
                long index,
                @Nullable String to,
                String text,
                long seq,
                long at,
                boolean distant) {
            this(kind, from, index, to, text, seq, at, distant, List.of());
        }

        /** A line not numbered, as a world feed sends it. */
        public Chat(String kind, String from, long index, @Nullable String to, String text) {
            this(kind, from, index, to, text, 0, 0);
        }

        /** A line not marked {@link #distant}. */
        public Chat(String kind, String from, long index, @Nullable String to, String text, long seq, long at) {
            this(kind, from, index, to, text, seq, at, false);
        }
    }

    /**
     * One class's keys as a reader holds them, in ascending order: what a frame's ranks count among. Immutable.
     */
    public static final class Keys {
        public static final Keys EMPTY = new Keys(new long[0], 0);

        private final long[] k;
        private final int n;

        private Keys(long[] k, int n) {
            this.k = k;
            this.n = n;
        }

        /** {@code keys}, which must be distinct, in any order. */
        public static Keys of(java.util.Collection<Long> keys) {
            long[] a = new long[keys.size()];
            int i = 0;
            for (long key : keys) {
                a[i++] = key;
            }
            Arrays.sort(a);
            for (i = 1; i < a.length; i++) {
                if (a[i] == a[i - 1]) {
                    throw new IllegalArgumentException("a key twice: " + a[i]);
                }
            }
            return new Keys(a, a.length);
        }

        public int size() {
            return n;
        }

        /** The key of rank {@code r}, from 0 below {@link #size}. */
        public long key(int r) {
            if (r < 0 || r >= n) {
                throw new IndexOutOfBoundsException("rank " + r + " of " + n);
            }
            return k[r];
        }

        /** The rank of {@code key}; -1 when it is not held. */
        public int rank(long key) {
            int r = Arrays.binarySearch(k, 0, n, key);
            return r < 0 ? -1 : r;
        }

        /** These keys without {@code gone} and with {@code added}, both ascending; an added key already held stays once. */
        public Keys with(long[] gone, long[] added) {
            if (gone.length == 0 && added.length == 0) {
                return this;
            }
            long[] out = new long[n + added.length];
            int o = 0;
            int g = 0;
            int a = 0;
            for (int i = 0; i < n; i++) {
                long key = k[i];
                while (a < added.length && added[a] < key) {
                    out[o++] = added[a++];
                }
                if (a < added.length && added[a] == key) {
                    a++;
                }
                while (g < gone.length && gone[g] < key) {
                    g++;
                }
                if (g < gone.length && gone[g] == key) {
                    g++;
                    continue;
                }
                out[o++] = key;
            }
            while (a < added.length) {
                out[o++] = added[a++];
            }
            return new Keys(out, o);
        }

        public long[] toArray() {
            return Arrays.copyOf(k, n);
        }
    }

    // ---- writing ----

    /** A growable byte buffer with the format's primitives. Not thread-safe. */
    public static final class Buf {
        byte[] b;
        int n;

        public Buf(int capacity) {
            b = new byte[Math.max(16, capacity)];
        }

        public int size() {
            return n;
        }

        public byte[] toByteArray() {
            return Arrays.copyOf(b, n);
        }

        public void clear() {
            n = 0;
        }

        private void room(int more) {
            if (n + more > b.length) {
                b = Arrays.copyOf(b, Math.max(b.length * 2, n + more));
            }
        }

        public void u8(int v) {
            room(1);
            b[n++] = (byte) v;
        }

        public void bytes(byte[] src, int off, int len) {
            room(len);
            System.arraycopy(src, off, b, n, len);
            n += len;
        }

        public void bytes(Buf src) {
            bytes(src.b, 0, src.n);
        }

        public void uvarint(long v) {
            if (v < 0) {
                throw new IllegalArgumentException("a negative varint: " + v);
            }
            room(10);
            while ((v & ~0x7FL) != 0) {
                b[n++] = (byte) ((v & 0x7F) | 0x80);
                v >>>= 7;
            }
            b[n++] = (byte) v;
        }

        void nint(@Nullable Long v) {
            uvarint(v == null ? 0 : ((v << 1) ^ (v >> 63)) + 1);
        }

        void ntick(@Nullable Long t, long frameTick) {
            nint(t == null ? null : frameTick - t);
        }

        void nstring(@Nullable String s, @Nullable Map<String, Integer> table, Strings seen) {
            if (s == null) {
                uvarint(0);
                return;
            }
            Integer at = table == null ? null : table.get(s);
            if (at != null) {
                uvarint(2L * at + 1);
                return;
            }
            byte[] utf8 = s.getBytes(StandardCharsets.UTF_8);
            uvarint(2L * (utf8.length + 1));
            bytes(utf8, 0, utf8.length);
            if (table != null) {
                table.put(s, seen.count);
            }
            seen.count++;
        }
    }

    /** How many strings a section has written so far, which its back references count. */
    static final class Strings {
        int count;
    }

    /**
     * One class's changes for a frame: the keys gone, the rows new or replacing another's, and the rows changed with
     * what they were, against {@link #held}, the keys the reader holds before the frame, which every key gone or
     * changed must be among. Rows are of {@link #COLUMNS}, numbers as {@code Long} or {@code Integer}, shorter rows'
     * missing columns null.
     */
    public static final class Changes {
        final Keys held;
        final List<Long> gone = new ArrayList<>();
        final List<Long> fullKeys = new ArrayList<>();
        final List<List<@Nullable Object>> full = new ArrayList<>();
        final List<Long> patchKeys = new ArrayList<>();
        final List<List<@Nullable Object>> was = new ArrayList<>();
        final List<List<@Nullable Object>> now = new ArrayList<>();

        /** Changes to a reader that holds no row of the class: only full records. */
        public Changes() {
            this(Keys.EMPTY);
        }

        public Changes(Keys held) {
            this.held = held;
        }

        public Keys held() {
            return held;
        }

        /** The keys the reader holds after the frame: {@link #held} without the gone and with the full records'. */
        public Keys after() {
            return held.with(sorted(gone), sorted(fullKeys));
        }

        public void gone(long key) {
            gone.add(key);
        }

        public void full(long key, List<@Nullable Object> row) {
            fullKeys.add(key);
            full.add(row);
        }

        public void patch(long key, List<@Nullable Object> was, List<@Nullable Object> now) {
            patchKeys.add(key);
            this.was.add(was);
            this.now.add(now);
        }

        public boolean empty() {
            return gone.isEmpty() && fullKeys.isEmpty() && patchKeys.isEmpty();
        }

        public List<Long> goneKeys() {
            return Collections.unmodifiableList(gone);
        }

        public List<Long> fullKeys() {
            return Collections.unmodifiableList(fullKeys);
        }

        public List<Long> patchKeys() {
            return Collections.unmodifiableList(patchKeys);
        }

        public List<List<@Nullable Object>> fullRows() {
            return Collections.unmodifiableList(full);
        }

        public List<List<@Nullable Object>> wasRows() {
            return Collections.unmodifiableList(was);
        }

        public List<List<@Nullable Object>> nowRows() {
            return Collections.unmodifiableList(now);
        }
    }

    /** The head of a tick frame: its kind, flags and tick. */
    public static void tickHead(Buf out, long tick, boolean full) {
        out.u8(TICK);
        out.u8(full ? 1 : 0);
        out.uvarint(tick);
    }

    /**
     * A frame's chat lines, none for {@code null}, each line's head from {@link #chatHeads}. Numbered lines must be in
     * ascending order of their numbers and read at one time.
     */
    public static void chat(Buf out, @Nullable List<Chat> lines, int @Nullable [] heads) {
        if (lines == null || lines.isEmpty()) {
            out.uvarint(0);
            return;
        }
        out.uvarint(lines.size());
        Chat first = lines.getFirst();
        boolean numbered = first.seq() > 0;
        out.uvarint(numbered ? first.seq() : 0);
        if (numbered) {
            out.uvarint(first.at());
        }
        Map<String, Integer> table = new HashMap<>();
        Strings seen = new Strings();
        long last = 0;
        for (int i = 0; i < lines.size(); i++) {
            Chat c = lines.get(i);
            int kind = CHAT_KINDS.indexOf(c.kind());
            if (kind < 0) {
                throw new IllegalArgumentException("no such chat kind: " + c.kind());
            }
            if (numbered != c.seq() > 0 || (numbered && (c.at() != first.at() || (i > 0 && c.seq() <= last)))) {
                throw new IllegalArgumentException("chat lines numbered out of order or read apart: " + lines);
            }
            List<Long> heard = c.heard();
            for (int h = 1; h < heard.size(); h++) {
                if (heard.get(h) <= heard.get(h - 1)) {
                    throw new IllegalArgumentException("the players a line was sent to out of order: " + heard);
                }
            }
            int head = (heads == null ? kind : heads[i])
                    | (c.distant() ? CHAT_DISTANT : 0)
                    | (heard.isEmpty() ? 0 : CHAT_HEARD);
            out.u8(head);
            if (numbered && i > 0) {
                out.uvarint(c.seq() - last - 1);
            }
            last = c.seq();
            if ((head & CHAT_FROM_SPEAKER) == 0) {
                out.nstring(c.from(), table, seen);
            }
            out.nint(c.index() < 0 ? null : c.index());
            out.nstring(c.to(), table, seen);
            out.nstring(c.text(), table, seen);
            if ((head & CHAT_HEARD) != 0) {
                out.uvarint(heard.size());
                long lastKey = 0;
                for (long key : heard) {
                    out.uvarint(key - lastKey);
                    lastKey = key;
                }
            }
        }
    }

    /**
     * Each line's head: its kind, {@link #CHAT_FROM_SPEAKER} when its speaker's row ({@code players}, the player of a
     * key as the reader holds it after the frame) bears the name it is from, and {@link #CHAT_OVERHEAD} when that row's
     * line over the head is it, said at {@code frameTick}. Each such speaker's key goes in {@code overhead}.
     */
    static int[] chatHeads(
            List<Chat> lines,
            java.util.function.LongFunction<@Nullable List<@Nullable Object>> players,
            long frameTick,
            java.util.Set<Long> overhead) {
        int[] heads = new int[lines.size()];
        for (int i = 0; i < heads.length; i++) {
            Chat c = lines.get(i);
            int head = CHAT_KINDS.indexOf(c.kind());
            List<@Nullable Object> row = c.index() < 0 ? null : players.apply(c.index());
            if (row != null) {
                if (Objects.equals(str(row, NAME), c.from())) {
                    head |= CHAT_FROM_SPEAKER;
                }
                if (Objects.equals(str(row, MSG), c.text()) && Objects.equals(num(row, MSG_TICK), frameTick)) {
                    head |= CHAT_OVERHEAD;
                    overhead.add(c.index());
                }
            }
            heads[i] = head;
        }
        return heads;
    }

    /**
     * {@code frame} as a {@link #DEFLATED} frame, its kind and then the frame raw-deflated on its own, so one deflated
     * frame serves every reader; the frame itself when that is no smaller.
     */
    public static byte[] deflated(byte[] frame) {
        java.util.zip.Deflater d = new java.util.zip.Deflater(java.util.zip.Deflater.DEFAULT_COMPRESSION, true);
        try {
            d.setInput(frame);
            d.finish();
            byte[] out = new byte[frame.length + 1];
            out[0] = DEFLATED;
            int n = 1;
            while (!d.finished() && n < out.length) {
                n += d.deflate(out, n, out.length - n);
            }
            return d.finished() && n < frame.length ? Arrays.copyOf(out, n) : frame;
        } finally {
            d.end();
        }
    }

    /**
     * A hello frame: the first of a feed, and of each world a viewer is sent. It is never deflated, and its kind and
     * {@link #FORMAT} lead it, so a reader of any format can tell it.
     */
    public static byte[] hello(int world, @Nullable String realm, @Nullable String name, int interval) {
        return hello(world, realm, name, interval, 0);
    }

    /** A hello naming the game tick's length, {@code tickMs}, 0 for unknown. */
    public static byte[] hello(int world, @Nullable String realm, @Nullable String name, int interval, int tickMs) {
        Buf out = new Buf(64);
        out.u8(HELLO);
        out.uvarint(FORMAT);
        out.uvarint(world);
        Strings seen = new Strings();
        out.nstring(realm, null, seen);
        out.nstring(name, null, seen);
        out.uvarint(interval);
        out.uvarint(Math.max(0, tickMs));
        return out.toByteArray();
    }

    /** A whole tick frame: its head, a section of each class (a missing one empty), the chat. */
    public static byte[] tick(long tick, boolean full, Map<String, Changes> classes, @Nullable List<Chat> chat) {
        return tick(tick, full, classes, chat, null, List.of());
    }

    /** {@link #tick(long, boolean, Map, List, java.util.function.LongFunction, List)} without bubbles. */
    public static byte[] tick(
            long tick,
            boolean full,
            Map<String, Changes> classes,
            @Nullable List<Chat> chat,
            java.util.function.@Nullable LongFunction<@Nullable List<@Nullable Object>> players) {
        return tick(tick, full, classes, chat, players, List.of());
    }

    /**
     * A whole tick frame. {@code players} gives a player's row by its key as the reader holds it after the frame; with
     * it, a chat line names its speaker by the row, and a line over a speaker's head goes in the chat alone. Null
     * writes each line whole. The {@code bubbles} follow the chat.
     */
    public static byte[] tick(
            long tick,
            boolean full,
            Map<String, Changes> classes,
            @Nullable List<Chat> chat,
            java.util.function.@Nullable LongFunction<@Nullable List<@Nullable Object>> players,
            List<Bubble> bubbles) {
        return tick(tick, full, classes, chat, players, bubbles, List.of(), List.of());
    }

    /** {@link #tick(long, boolean, Map, List, java.util.function.LongFunction, List, List, List, List)} without projectiles. */
    public static byte[] tick(
            long tick,
            boolean full,
            Map<String, Changes> classes,
            @Nullable List<Chat> chat,
            java.util.function.@Nullable LongFunction<@Nullable List<@Nullable Object>> players,
            List<Bubble> bubbles,
            List<TickTime> ticks,
            List<Memory> memory) {
        return tick(tick, full, classes, chat, players, bubbles, List.of(), ticks, memory);
    }

    /**
     * A whole tick frame, as {@link #tick(long, boolean, Map, List, java.util.function.LongFunction, List)} writes it,
     * with its {@code projectiles}, {@code ticks} timed and {@code memory} read, each of a tick no later than the
     * frame's, and a section of each of the {@link #SCENERY} (a class missing from {@code classes} empty) after them.
     */
    public static byte[] tick(
            long tick,
            boolean full,
            Map<String, Changes> classes,
            @Nullable List<Chat> chat,
            java.util.function.@Nullable LongFunction<@Nullable List<@Nullable Object>> players,
            List<Bubble> bubbles,
            List<Projectile> projectiles,
            List<TickTime> ticks,
            List<Memory> memory) {
        Buf out = new Buf(4096);
        tickHead(out, tick, full);
        java.util.Set<Long> overhead = new java.util.HashSet<>();
        int[] heads = chat == null || players == null ? null : chatHeads(chat, players, tick, overhead);
        for (String cls : MOBS) {
            Changes c = classes.get(cls);
            section(out, c == null ? new Changes() : c, tick, "players".equals(cls) ? overhead : java.util.Set.of());
        }
        chat(out, chat, heads);
        bubbles(out, bubbles);
        projectiles(out, projectiles);
        times(out, tick, ticks, memory);
        for (String cls : SCENERY) {
            Changes c = classes.get(cls);
            section(out, c == null ? new Changes() : c, tick, java.util.Set.of(), true);
        }
        return out.toByteArray();
    }

    /** A frame's ticks timed and memory read, each of a tick no later than the frame's {@code frameTick}. */
    public static void times(Buf out, long frameTick, List<TickTime> ticks, List<Memory> memory) {
        out.uvarint(ticks.size());
        for (TickTime r : ticks) {
            out.uvarint(frameTick - r.tick());
            out.uvarint(r.micros());
            out.uvarint(r.lateMicros());
            out.uvarint(r.allocatedKib() < 0 ? 0 : r.allocatedKib() + 1);
            out.uvarint(r.players() < 0 ? 0 : r.players() + 1);
        }
        out.uvarint(memory.size());
        for (Memory m : memory) {
            out.uvarint(frameTick - m.tick());
            out.uvarint(m.usedKib());
            out.uvarint(m.committedKib());
            out.uvarint(m.collections());
            out.uvarint(m.pausedMs());
            out.uvarint(m.lastPauseMs() < 0 ? 0 : m.lastPauseMs() + 1);
        }
    }

    private static @Nullable Long orNull(long v) {
        return v < 0 ? null : v;
    }

    /** A frame's teleport bubbles: their count, then each one's six varints. */
    public static void bubbles(Buf out, List<Bubble> bubbles) {
        out.uvarint(bubbles.size());
        for (Bubble b : bubbles) {
            out.uvarint(b.x());
            out.uvarint(b.z());
            out.uvarint(b.kind());
            out.uvarint(b.flags());
            out.uvarint(b.aboutX());
            out.uvarint(b.aboutZ());
        }
    }

    /** A frame's projectiles: their count, then each one's four varints. */
    public static void projectiles(Buf out, List<Projectile> projectiles) {
        out.uvarint(projectiles.size());
        for (Projectile p : projectiles) {
            out.uvarint((p.fromNpc() ? 1 : 0) | (p.toNpc() ? 2 : 0));
            out.uvarint(p.from());
            out.uvarint(p.to());
            out.uvarint(p.type());
        }
    }

    /** One class's section, its lists put in order, its strings written once each. */
    public static void section(Buf out, Changes c, long frameTick) {
        section(out, c, frameTick, java.util.Set.of());
    }

    /** One class's section; the rows of {@code noLine}'s keys leave their line over the head to the chat. */
    static void section(Buf out, Changes c, long frameTick, java.util.Set<Long> noLine) {
        section(out, c, frameTick, noLine, false);
    }

    /** One class's section, its ids written as nullable numbers when {@code nintIds}, as the {@link #SCENERY}'s are. */
    static void section(Buf out, Changes c, long frameTick, java.util.Set<Long> noLine, boolean nintIds) {
        Map<String, Integer> table = new HashMap<>();
        Strings seen = new Strings();
        long[] gone = sorted(c.gone);
        out.uvarint(gone.length);
        long last = -1;
        for (long k : gone) {
            int r = rankOf(c.held, k);
            if (r <= last) {
                throw new IllegalArgumentException("a key gone twice: " + k);
            }
            out.uvarint(r - last - 1);
            last = r;
        }
        int[] order = order(c.fullKeys);
        out.uvarint(order.length);
        last = -1;
        for (int i : order) {
            long key = c.fullKeys.get(i);
            out.uvarint(key - last - 1);
            last = key;
            List<@Nullable Object> row = c.full.get(i);
            Long id = num(row, ID);
            if (nintIds) {
                out.nint(id);
            } else {
                out.uvarint(id == null ? 0 : id);
            }
            long plan = plan(EMPTY, row, frameTick, true, !noLine.isEmpty() && noLine.contains(key));
            write(out, row, frameTick, plan, table, seen, nintIds);
        }
        int n = c.patchKeys.size();
        int[] stepRanks = new int[n];
        int[] stepDirs = new int[n];
        int steps = 0;
        int[] restRanks = new int[n];
        int[] rest = new int[n];
        long[] restPlans = new long[n];
        int others = 0;
        for (int i : order(c.patchKeys)) {
            long key = c.patchKeys.get(i);
            long plan = plan(c.was.get(i), c.now.get(i), frameTick, false, !noLine.isEmpty() && noLine.contains(key));
            if (plan == 0) {
                continue;
            }
            int r = rankOf(c.held, key);
            if (plan >= 1 && plan <= 8) {
                stepRanks[steps] = r;
                stepDirs[steps++] = (int) plan - 1;
            } else {
                restRanks[others] = r;
                rest[others] = i;
                restPlans[others++] = plan;
            }
        }
        steps(out, stepRanks, stepDirs, steps, c.held.size());
        out.uvarint(others);
        last = -1;
        for (int j = 0; j < others; j++) {
            out.uvarint(restRanks[j] - last - 1);
            last = restRanks[j];
            write(out, c.now.get(rest[j]), frameTick, restPlans[j], table, seen, nintIds);
        }
    }

    private static int rankOf(Keys held, long key) {
        int r = held.rank(key);
        if (r < 0) {
            throw new IllegalArgumentException("a key the reader does not hold: " + key);
        }
        return r;
    }

    /**
     * The steps: {@code 2n} and the {@code n} ranks as gaps, or {@code 2n + 1} and a bitmap over the {@code held}
     * rows, whichever is shorter; then the directions, three bits each from the low bits up, in rank order.
     */
    private static void steps(Buf out, int[] ranks, int[] dirs, int n, int held) {
        if (n == 0) {
            out.uvarint(0);
            return;
        }
        int gaps = 0;
        int last = -1;
        for (int i = 0; i < n; i++) {
            gaps += varintLength(ranks[i] - last - 1);
            last = ranks[i];
        }
        int bitmap = (held + 7) >>> 3;
        if (bitmap < gaps) {
            out.uvarint(2L * n + 1);
            out.room(bitmap);
            int base = out.n;
            Arrays.fill(out.b, base, base + bitmap, (byte) 0);
            for (int i = 0; i < n; i++) {
                out.b[base + (ranks[i] >>> 3)] |= (byte) (1 << (ranks[i] & 7));
            }
            out.n += bitmap;
        } else {
            out.uvarint(2L * n);
            last = -1;
            for (int i = 0; i < n; i++) {
                out.uvarint(ranks[i] - last - 1);
                last = ranks[i];
            }
        }
        int bits = 0;
        int have = 0;
        for (int i = 0; i < n; i++) {
            bits |= dirs[i] << have;
            have += 3;
            if (have >= 8) {
                out.u8(bits);
                bits >>>= 8;
                have -= 8;
            }
        }
        if (have > 0) {
            out.u8(bits);
        }
    }

    static int varintLength(long v) {
        int n = 1;
        for (; (v & ~0x7FL) != 0; v >>>= 7) {
            n++;
        }
        return n;
    }

    private static long[] sorted(List<Long> keys) {
        long[] a = new long[keys.size()];
        for (int i = 0; i < a.length; i++) {
            a[i] = keys.get(i);
        }
        Arrays.sort(a);
        return a;
    }

    /** The indices of {@code keys}, which are distinct, in ascending order of their keys. */
    private static int[] order(List<Long> keys) {
        long[] sorted = sorted(keys);
        int[] out = new int[sorted.length];
        for (int i = 0; i < sorted.length; i++) {
            out[Arrays.binarySearch(sorted, keys.get(i))] = i;
        }
        return out;
    }

    private static final List<@Nullable Object> EMPTY = Collections.nCopies(WIDTH, null);

    /**
     * What {@code now}'s record against {@code was} holds: its head in the low byte, its mask above; 0 when nothing,
     * and 1 to 8 for one step and nothing else the record would carry. {@code noLine} leaves the line over the head out, as the chat carries it.
     */
    private static long plan(
            List<@Nullable Object> was, List<@Nullable Object> now, long frameTick, boolean absolute, boolean noLine) {
        int head = 0;
        Long x0 = num(was, X);
        Long z0 = num(was, Z);
        Long x1 = num(now, X);
        Long z1 = num(now, Z);
        int implied = -1;
        if (absolute || !Objects.equals(x0, x1) || !Objects.equals(z0, z1)) {
            if (x1 == null || z1 == null) {
                throw new IllegalArgumentException("a row without a place: " + now);
            }
            int step = absolute || x0 == null || z0 == null ? -1 : direction(x1 - x0, z1 - z0);
            if (step >= 0) {
                head = step + 1;
                implied = step;
            } else {
                head = MOVE_ABSOLUTE;
            }
        }
        Long dir = num(now, DIR);
        boolean dirOut = implied >= 0 ? !Objects.equals(dir, (long) implied) : !Objects.equals(num(was, DIR), dir);
        if (dirOut) {
            head |= H_DIR;
        }
        if (!absolute && onlyPlaceAndFacing(was, now)) {
            return head;
        }
        if (!Objects.equals(num(was, HP), num(now, HP))) {
            head |= H_HP;
        }
        Long dmg = num(now, DMG);
        Long dmgTick = num(now, DMG_TICK);
        boolean dmgChanged = !Objects.equals(num(was, DMG), dmg) || !Objects.equals(num(was, DMG_TICK), dmgTick);
        boolean hit = dmgChanged && dmg != null && dmgTick != null && dmgTick == frameTick;
        if (hit) {
            head |= H_HIT;
        }
        long mask = 0;
        if (!Objects.equals(num(was, ID), num(now, ID)) && !absolute) {
            mask |= 1L << EXT_ID;
        }
        if (!Objects.equals(str(was, NAME), str(now, NAME))) {
            mask |= 1L << EXT_NAME;
        }
        if (bools(was) != bools(now)) {
            mask |= 1L << EXT_BOOLS;
        }
        if (!Objects.equals(num(was, MAX_HP), num(now, MAX_HP))) {
            mask |= 1L << EXT_MAX_HP;
        }
        if (!Objects.equals(num(was, COMBAT), num(now, COMBAT))) {
            mask |= 1L << EXT_COMBAT;
        }
        if (!Objects.equals(str(was, LOOK), str(now, LOOK))) {
            mask |= 1L << EXT_LOOK;
        }
        if (dmgChanged && !hit) {
            mask |= 1L << EXT_DMG;
        }
        if (!noLine
                && (!Objects.equals(str(was, MSG), str(now, MSG))
                        || !Objects.equals(num(was, MSG_TICK), num(now, MSG_TICK)))) {
            mask |= 1L << EXT_MSG;
        }
        if (!Objects.equals(num(was, BUBBLE), num(now, BUBBLE))
                || !Objects.equals(num(was, BUBBLE_TICK), num(now, BUBBLE_TICK))) {
            mask |= 1L << EXT_BUBBLE;
        }
        if (flags(was) != flags(now)) {
            mask |= 1L << EXT_FLAGS;
        }
        if (!Objects.equals(num(was, AMOUNT), num(now, AMOUNT))) {
            mask |= 1L << EXT_AMOUNT;
        }
        if (!Objects.equals(str(was, WORN), str(now, WORN))) {
            mask |= 1L << EXT_WORN;
        }
        if (mask != 0) {
            head |= H_EXT;
        }
        return mask << 8 | head;
    }

    /**
     * Whether the rows hold the same values in every column but the place and facing; false when they may not, as
     * when a number is a {@code Long} in one and an {@code Integer} in the other.
     */
    private static boolean onlyPlaceAndFacing(List<@Nullable Object> was, List<@Nullable Object> now) {
        int n = Math.max(was.size(), now.size());
        for (int c = 1; c < n; c++) {
            if (c == X || c == Z || c == DIR) {
                continue;
            }
            Object a = c < was.size() ? was.get(c) : null;
            Object b = c < now.size() ? now.get(c) : null;
            if (a != b && (a == null || !a.equals(b))) {
                return false;
            }
        }
        return true;
    }

    /** The record {@link #plan} planned for {@code now}. */
    private static void write(
            Buf out,
            List<@Nullable Object> now,
            long frameTick,
            long plan,
            @Nullable Map<String, Integer> table,
            Strings seen,
            boolean nintIds) {
        int head = (int) (plan & 0xFF);
        long mask = plan >>> 8;
        out.u8(head);
        if ((head & 0xF) == MOVE_ABSOLUTE) {
            out.uvarint(Objects.requireNonNull(num(now, X)));
            out.uvarint(Objects.requireNonNull(num(now, Z)));
        }
        if ((head & H_DIR) != 0) {
            out.nint(num(now, DIR));
        }
        if ((head & H_HP) != 0) {
            out.nint(num(now, HP));
        }
        Long dmg = num(now, DMG);
        if ((head & H_HIT) != 0) {
            out.nint(dmg);
        }
        if (mask == 0) {
            return;
        }
        out.uvarint(mask);
        if ((mask & (1L << EXT_ID)) != 0) {
            Long id = num(now, ID);
            if (nintIds) {
                out.nint(id);
            } else {
                out.uvarint(id == null ? 0 : id);
            }
        }
        if ((mask & (1L << EXT_NAME)) != 0) {
            out.nstring(str(now, NAME), table, seen);
        }
        if ((mask & (1L << EXT_BOOLS)) != 0) {
            out.u8(bools(now));
        }
        if ((mask & (1L << EXT_MAX_HP)) != 0) {
            out.nint(num(now, MAX_HP));
        }
        if ((mask & (1L << EXT_COMBAT)) != 0) {
            out.nint(num(now, COMBAT));
        }
        if ((mask & (1L << EXT_LOOK)) != 0) {
            look(out, str(now, LOOK), table, seen);
        }
        if ((mask & (1L << EXT_DMG)) != 0) {
            out.nint(dmg);
            out.ntick(num(now, DMG_TICK), frameTick);
        }
        if ((mask & (1L << EXT_MSG)) != 0) {
            out.nstring(str(now, MSG), table, seen);
            out.ntick(num(now, MSG_TICK), frameTick);
        }
        if ((mask & (1L << EXT_BUBBLE)) != 0) {
            out.nint(num(now, BUBBLE));
            out.ntick(num(now, BUBBLE_TICK), frameTick);
        }
        if ((mask & (1L << EXT_FLAGS)) != 0) {
            out.uvarint(flags(now));
        }
        if ((mask & (1L << EXT_AMOUNT)) != 0) {
            out.nint(num(now, AMOUNT));
        }
        if ((mask & (1L << EXT_WORN)) != 0) {
            worn(out, str(now, WORN));
        }
    }

    /** Worn items: {@code n + 1} (0 for null) and each entry's slot, id and amount as varints. */
    private static void worn(Buf out, @Nullable String token) {
        if (token == null || token.isEmpty()) {
            out.uvarint(0);
            return;
        }
        String[] entries = token.split(",");
        out.uvarint(entries.length + 1L);
        for (String e : entries) {
            String[] f = e.split(":");
            if (f.length != 3) {
                throw new IllegalArgumentException("worn of " + token);
            }
            for (String v : f) {
                out.uvarint(Long.parseLong(v));
            }
        }
    }

    /** The direction of a step of {@code (dx, dz)}, -1 when it is not one step. */
    static int direction(long dx, long dz) {
        for (int d = 0; d < 8; d++) {
            if (DX[d] == dx && DZ[d] == dz) {
                return d;
            }
        }
        return -1;
    }

    private static int bools(List<@Nullable Object> row) {
        return (truthy(row, IN_COMBAT) ? 1 : 0) | (truthy(row, SKULLED) ? 2 : 0) | (truthy(row, NOTED) ? 4 : 0);
    }

    private static boolean truthy(List<@Nullable Object> row, int col) {
        Long v = num(row, col);
        return v != null && v != 0;
    }

    private static long flags(List<@Nullable Object> row) {
        Long v = num(row, FLAGS);
        return v == null ? 0 : v;
    }

    /**
     * An appearance token ({@code s1,...,s12|hair,top,trousers,skin}, or with no sprites {@code |h,t,tr,s}): 0 null, 2
     * the four colours, 3 the twelve sprites and the colours, as varints; 1 and the token as a string otherwise.
     */
    private static void look(Buf out, @Nullable String token, @Nullable Map<String, Integer> table, Strings seen) {
        if (token == null) {
            out.uvarint(0);
            return;
        }
        long[] parts = lookParts(token);
        if (parts == null) {
            out.uvarint(1);
            out.nstring(token, table, seen);
            return;
        }
        out.uvarint(parts.length == 4 ? 2 : 3);
        for (long p : parts) {
            out.uvarint(p);
        }
    }

    private static long @Nullable [] lookParts(String token) {
        int bar = token.indexOf('|');
        if (bar < 0 || token.indexOf('|', bar + 1) >= 0) {
            return null;
        }
        long[] sprites = bar == 0 ? new long[0] : numbers(token.substring(0, bar), 12);
        long[] colours = numbers(token.substring(bar + 1), 4);
        if (sprites == null || colours == null) {
            return null;
        }
        long[] out = Arrays.copyOf(sprites, sprites.length + 4);
        System.arraycopy(colours, 0, out, sprites.length, 4);
        return out;
    }

    private static long @Nullable [] numbers(String s, int count) {
        String[] parts = s.split(",", -1);
        if (parts.length != count) {
            return null;
        }
        long[] out = new long[count];
        for (int i = 0; i < count; i++) {
            String p = parts[i];
            if (p.isEmpty() || p.length() > 9 || (p.length() > 1 && p.charAt(0) == '0')) {
                return null;
            }
            for (int j = 0; j < p.length(); j++) {
                if (p.charAt(j) < '0' || p.charAt(j) > '9') {
                    return null;
                }
            }
            out[i] = Long.parseLong(p);
        }
        return out;
    }

    static @Nullable Long num(List<@Nullable Object> row, int col) {
        Object v = col < row.size() ? row.get(col) : null;
        if (v == null) {
            return null;
        }
        if (v instanceof Long l) {
            return l;
        }
        if (v instanceof Integer i) {
            return (long) i;
        }
        if (v instanceof Short || v instanceof Byte) {
            return ((Number) v).longValue();
        }
        throw new IllegalArgumentException(COLUMNS.get(col) + " is not a whole number: " + v);
    }

    static @Nullable String str(List<@Nullable Object> row, int col) {
        Object v = col < row.size() ? row.get(col) : null;
        if (v == null || v instanceof String) {
            return (String) v;
        }
        throw new IllegalArgumentException(COLUMNS.get(col) + " is not a string: " + v);
    }

    // ---- reading ----

    /**
     * Reads frames, holding each class's rows as the frames left them, since a frame names rows by their rank among
     * them and a step is from where its row stood. A reader of one stream, from its first frame; a hello of another
     * format than {@link #FORMAT} throws {@link UnknownFormat}. Not thread-safe.
     */
    public static final class Decoder {
        private final Map<String, Map<Long, List<@Nullable Object>>> rows = new LinkedHashMap<>();
        private final Map<String, Keys> keys = new HashMap<>();
        private final int[] sizes = new int[MOBS.size() + 2];

        public Decoder() {
            for (String cls : CLASSES) {
                rows.put(cls, new LinkedHashMap<>());
                keys.put(cls, Keys.EMPTY);
            }
        }

        /**
         * Every row of {@code cls} as the frames left it, by key, each {@link #WIDTH} columns; unchangeable, but a row
         * a later frame steps changes in place.
         */
        public Map<Long, List<@Nullable Object>> rows(String cls) {
            return Collections.unmodifiableMap(rows.get(cls));
        }

        /** The keys of {@code cls} held, which the next frame's ranks count among. */
        public Keys keys(String cls) {
            return keys.get(cls);
        }

        /** The bytes of the last tick frame's head, of each of the {@link #MOBS}' sections in order, and of its chat. */
        public int[] sizes() {
            return sizes.clone();
        }

        /** Forgets every row, for a reader starting again. */
        public void reset() {
            rows.values().forEach(Map::clear);
            keys.replaceAll((c, k) -> Keys.EMPTY);
        }

        /** One frame of {@code len} bytes at {@code off}; throws {@link Malformed} for one that does not read. */
        public Frame decode(byte[] b, int off, int len) {
            if (len > 0 && (b[off] & 0xFF) == DEFLATED) {
                byte[] inner = inflate(b, off + 1, len - 1);
                if (inner.length > 0 && (inner[0] & 0xFF) == DEFLATED) {
                    throw new Malformed("a deflated frame inside a deflated frame");
                }
                return decode(inner, 0, inner.length);
            }
            In in = new In(b, off, len);
            Arrays.fill(sizes, 0);
            try {
                int kind = in.u8();
                Frame f = switch (kind) {
                    case HELLO -> hello(in);
                    case TICK -> tick(in);
                    case DETAILS -> details(in);
                    default -> throw new Malformed("no such frame kind: " + kind);
                };
                if (in.at != in.end) {
                    throw new Malformed((in.end - in.at) + " bytes after the frame");
                }
                return f;
            } catch (ArrayIndexOutOfBoundsException e) {
                throw new Malformed("the frame ends early");
            }
        }

        public Frame decode(byte[] frame) {
            return decode(frame, 0, frame.length);
        }

        private static byte[] inflate(byte[] b, int off, int len) {
            java.util.zip.Inflater inf = new java.util.zip.Inflater(true);
            try {
                inf.setInput(b, off, len);
                byte[] out = new byte[Math.max(256, len * 4)];
                int n = 0;
                while (!inf.finished()) {
                    if (n == out.length) {
                        if (out.length >= MAX_INFLATED) {
                            throw new Malformed("a deflated frame past " + MAX_INFLATED + " bytes");
                        }
                        out = Arrays.copyOf(out, Math.min(MAX_INFLATED, out.length * 2));
                    }
                    int got = inf.inflate(out, n, out.length - n);
                    if (got == 0 && (inf.needsInput() || inf.needsDictionary())) {
                        throw new Malformed("a deflated frame cut short");
                    }
                    n += got;
                }
                return Arrays.copyOf(out, n);
            } catch (java.util.zip.DataFormatException e) {
                throw new Malformed("a deflated frame that does not inflate: " + e.getMessage());
            } finally {
                inf.end();
            }
        }

        private Hello hello(In in) {
            long f = in.uvarint();
            if (f != FORMAT) {
                throw new UnknownFormat(f);
            }
            int world = (int) in.uvarint();
            List<String> table = new ArrayList<>();
            String realm = in.nstring(table);
            String name = in.nstring(table);
            int interval = (int) in.uvarint();
            int tickMs = (int) Math.min(Integer.MAX_VALUE, in.uvarint());
            return new Hello(world, realm, name, interval, tickMs);
        }

        private static Details details(In in) {
            long tick = in.uvarint();
            int n = in.count();
            List<PlayerDetails> players = new ArrayList<>(n);
            for (int i = 0; i < n; i++) {
                long key = in.uvarint();
                String name = in.nstring(new ArrayList<>());
                if (name == null) {
                    players.add(new PlayerDetails(key, null, List.of(), List.of()));
                    continue;
                }
                long parts = in.uvarint();
                if (parts > DETAILS_ALL) {
                    throw new Malformed("details parts " + parts);
                }
                List<Held> inventory = (parts & DETAILS_INVENTORY) != 0 ? held(in) : null;
                List<Held> bank = (parts & DETAILS_BANK) != 0 ? held(in) : null;
                List<Skill> skills = (parts & DETAILS_SKILLS) != 0 ? skills(in) : null;
                List<QuestStage> quests = (parts & DETAILS_QUESTS) != 0 ? quests(in) : null;
                Map<String, Object> cache = (parts & DETAILS_CACHE) != 0 ? cache(in) : null;
                Long fatigue = (parts & DETAILS_FATIGUE) != 0 ? in.uvarint() : null;
                List<Worn> equipment = (parts & DETAILS_EQUIPMENT) != 0 ? equipment(in) : null;
                players.add(new PlayerDetails(key, name, inventory, bank, skills, quests, cache, fatigue, equipment));
            }
            return new Details(tick, List.copyOf(players));
        }

        private static int entries(In in, String what) {
            int n = in.count();
            if (n > MAX_HELD) {
                throw new Malformed(n + " " + what);
            }
            return n;
        }

        private static List<Held> held(In in) {
            int n = entries(in, "stacks held");
            List<Held> out = new ArrayList<>(n);
            for (int i = 0; i < n; i++) {
                out.add(new Held(in.uvarint(), in.uvarint(), in.uvarint()));
            }
            return List.copyOf(out);
        }

        private static List<Skill> skills(In in) {
            int n = entries(in, "skills");
            List<Skill> out = new ArrayList<>(n);
            for (int i = 0; i < n; i++) {
                out.add(new Skill(in.uvarint(), in.uvarint(), in.uvarint()));
            }
            return List.copyOf(out);
        }

        private static List<QuestStage> quests(In in) {
            int n = entries(in, "quests");
            List<QuestStage> out = new ArrayList<>(n);
            for (int i = 0; i < n; i++) {
                long id = in.uvarint();
                out.add(new QuestStage(id, number(in)));
            }
            return List.copyOf(out);
        }

        private static Map<String, Object> cache(In in) {
            int n = entries(in, "cache entries");
            Map<String, Object> out = new LinkedHashMap<>();
            for (int i = 0; i < n; i++) {
                String key = in.nstring(new ArrayList<>());
                if (key == null) {
                    throw new Malformed("a cache entry without a key");
                }
                long kind = in.uvarint();
                Object value = switch ((int) Math.min(kind, Integer.MAX_VALUE)) {
                    case 0 -> {
                        long v = number(in);
                        if (v != (int) v) {
                            throw new Malformed("an int cache value " + v);
                        }
                        yield (int) v;
                    }
                    case 1 -> {
                        String v = in.nstring(new ArrayList<>());
                        if (v == null) {
                            throw new Malformed("a null string cache value");
                        }
                        yield v;
                    }
                    case 2 -> {
                        long v = in.uvarint();
                        if (v > 1) {
                            throw new Malformed("a boolean cache value " + v);
                        }
                        yield v == 1;
                    }
                    case 3 -> {
                        long v = 0;
                        for (int b = 0; b < 8; b++) {
                            v = v << 8 | in.u8();
                        }
                        yield v;
                    }
                    default -> throw new Malformed("a cache value of kind " + kind);
                };
                if (out.put(key, value) != null) {
                    throw new Malformed("the cache key " + key + " twice");
                }
            }
            return Collections.unmodifiableMap(out);
        }

        private static List<Worn> equipment(In in) {
            int n = entries(in, "items worn");
            List<Worn> out = new ArrayList<>(n);
            for (int i = 0; i < n; i++) {
                out.add(new Worn(in.uvarint(), in.uvarint(), in.uvarint(), in.uvarint()));
            }
            return List.copyOf(out);
        }

        /** A nullable number that may not be null. */
        private static long number(In in) {
            Long v = in.nint();
            if (v == null) {
                throw new Malformed("a null number");
            }
            return v;
        }

        private Tick tick(In in) {
            int flags = in.u8();
            boolean full = (flags & 1) != 0;
            long tick = in.uvarint();
            Section[] sections = new Section[CLASSES.size()];
            int at = in.at;
            sizes[0] = at - in.start;
            for (int i = 0; i < MOBS.size(); i++) {
                String cls = MOBS.get(i);
                Map<Long, List<@Nullable Object>> pool = rows.get(cls);
                if (full) {
                    pool.clear();
                    keys.put(cls, Keys.EMPTY);
                }
                sections[i] = section(in, pool, keys.get(cls), tick, false);
                sizes[i + 1] = in.at - at;
                at = in.at;
            }
            List<Chat> chat = chat(in, sections[0], tick);
            sizes[MOBS.size() + 1] = in.at - at;
            List<Bubble> bubbles = bubbles(in);
            List<Projectile> projectiles = projectiles(in);
            List<TickTime> ticks = ticks(in, tick);
            List<Memory> memory = memory(in, tick);
            for (int i = MOBS.size(); i < sections.length; i++) {
                String cls = CLASSES.get(i);
                Map<Long, List<@Nullable Object>> pool = rows.get(cls);
                if (full) {
                    pool.clear();
                    keys.put(cls, Keys.EMPTY);
                }
                sections[i] = section(in, pool, keys.get(cls), tick, true);
            }
            Map<String, ClassDelta> classes = new LinkedHashMap<>();
            for (int i = 0; i < sections.length; i++) {
                String cls = CLASSES.get(i);
                Section sec = sections[i];
                classes.put(cls, sec.delta(rows.get(cls)));
                keys.put(cls, sec.held.with(sec.goneSorted(), sec.fullSorted()));
            }
            return new Tick(tick, full, classes, chat, bubbles, ticks, memory, projectiles);
        }

        private static List<TickTime> ticks(In in, long frameTick) {
            int n = in.count();
            List<TickTime> out = new ArrayList<>(n);
            for (int i = 0; i < n; i++) {
                long at = frameTick - in.uvarint();
                long micros = in.uvarint();
                long late = in.uvarint();
                long kib = in.uvarint() - 1;
                long players = in.uvarint() - 1;
                if (at < 0) {
                    throw new Malformed("a tick timed before tick 0");
                }
                out.add(new TickTime(at, micros, late, kib, players));
            }
            return out;
        }

        private static List<Memory> memory(In in, long frameTick) {
            int n = in.count();
            List<Memory> out = new ArrayList<>(n);
            for (int i = 0; i < n; i++) {
                long at = frameTick - in.uvarint();
                Memory m = new Memory(at, in.uvarint(), in.uvarint(), in.uvarint(), in.uvarint(), in.uvarint() - 1);
                if (at < 0) {
                    throw new Malformed("memory read before tick 0");
                }
                out.add(m);
            }
            return out;
        }

        private static List<Bubble> bubbles(In in) {
            int n = in.count();
            List<Bubble> out = new ArrayList<>(n);
            for (int i = 0; i < n; i++) {
                out.add(new Bubble(in.uvarint(), in.uvarint(), in.uvarint(), in.uvarint(), in.uvarint(), in.uvarint()));
            }
            return out;
        }

        private static List<Projectile> projectiles(In in) {
            int n = in.count();
            List<Projectile> out = new ArrayList<>(n);
            for (int i = 0; i < n; i++) {
                long kinds = in.uvarint();
                out.add(new Projectile((kinds & 1) != 0, in.uvarint(), (kinds & 2) != 0, in.uvarint(), in.uvarint()));
            }
            return out;
        }

        /** A section ranked among {@code held}, its ids nullable numbers when {@code nintIds}. */
        private static Section section(
                In in, Map<Long, List<@Nullable Object>> pool, Keys held, long tick, boolean nintIds) {
            Section sec = new Section(held);
            List<String> table = new ArrayList<>();
            int n = in.count();
            long r = -1;
            for (int i = 0; i < n; i++) {
                r = in.nextKey(r);
                sec.gone(pool, r);
            }
            fullRecords(in, pool, sec, tick, table, nintIds);
            long v = in.uvarint();
            long steps = v >>> 1;
            if (steps > held.size()) {
                throw new Malformed(steps + " steps of " + held.size() + " rows");
            }
            int[] ranks = new int[(int) steps];
            if ((v & 1) != 0) {
                int bytes = (held.size() + 7) >>> 3;
                if (bytes > in.end - in.at) {
                    throw new Malformed("a bitmap of " + bytes + " bytes in " + (in.end - in.at));
                }
                int s = 0;
                for (int j = 0; j < bytes; j++) {
                    int bits = in.b[in.at + j] & 0xFF;
                    while (bits != 0) {
                        int rank = j * 8 + Integer.numberOfTrailingZeros(bits);
                        bits &= bits - 1;
                        if (s == ranks.length || rank >= held.size()) {
                            throw new Malformed("a bitmap of more steps than " + steps);
                        }
                        ranks[s++] = rank;
                    }
                }
                if (s != ranks.length) {
                    throw new Malformed("a bitmap of " + s + " steps, not " + steps);
                }
                in.at += bytes;
            } else {
                r = -1;
                for (int j = 0; j < ranks.length; j++) {
                    r = in.nextKey(r);
                    ranks[j] = (int) r;
                }
            }
            int bits = 0;
            int have = 0;
            for (int rank : ranks) {
                if (have < 3) {
                    bits |= in.u8() << have;
                    have += 8;
                }
                sec.step(pool, rank, bits & 7);
                bits >>>= 3;
                have -= 3;
            }
            n = in.count();
            r = -1;
            for (int i = 0; i < n; i++) {
                r = in.nextKey(r);
                in.record(sec.patch(pool, r), tick, table, nintIds);
            }
            return sec;
        }

        private static void fullRecords(
                In in,
                Map<Long, List<@Nullable Object>> pool,
                Section sec,
                long tick,
                List<String> table,
                boolean nintIds) {
            int n = in.count();
            long key = -1;
            for (int i = 0; i < n; i++) {
                key = in.nextKey(key);
                List<@Nullable Object> row = new ArrayList<>(EMPTY);
                row.set(KEY, key);
                row.set(ID, nintIds ? in.nint() : (Long) in.uvarint());
                in.record(row, tick, table, nintIds);
                if (row.get(X) == null || row.get(Z) == null) {
                    throw new Malformed("a full record of " + key + " without a place");
                }
                sec.full(pool, key, row);
            }
        }

        private List<Chat> chat(In in, Section players, long tick) {
            int lines = in.count();
            List<Chat> chat = new ArrayList<>(lines);
            if (lines == 0) {
                return chat;
            }
            long seq = in.uvarint();
            long at = seq > 0 ? in.uvarint() : 0;
            Map<Long, List<@Nullable Object>> pool = rows.get("players");
            List<String> table = new ArrayList<>();
            for (int i = 0; i < lines; i++) {
                int head = in.u8();
                if ((head >>> 6) != 0) {
                    throw new Malformed("no such chat head: " + head);
                }
                if (seq > 0 && i > 0) {
                    seq = in.nextKey(seq);
                }
                String from = (head & CHAT_FROM_SPEAKER) != 0 ? null : in.nstring(table);
                Long index = in.nint();
                String to = in.nstring(table);
                String text = in.nstring(table);
                List<Long> heard = List.of();
                if ((head & CHAT_HEARD) != 0) {
                    List<Long> keys = new ArrayList<>();
                    long last = 0;
                    for (int h = in.count(); h > 0; h--) {
                        long gap = in.uvarint();
                        if ((gap == 0 && !keys.isEmpty()) || last + gap < last) {
                            throw new Malformed("the players a line was sent to out of order");
                        }
                        last += gap;
                        keys.add(last);
                    }
                    heard = List.copyOf(keys);
                }
                if ((head & (CHAT_FROM_SPEAKER | CHAT_OVERHEAD)) != 0) {
                    List<@Nullable Object> row = index == null ? null : pool.get(index);
                    if (row == null) {
                        throw new Malformed("a line of a speaker the reader has not: " + index);
                    }
                    if ((head & CHAT_FROM_SPEAKER) != 0) {
                        from = str(row, NAME);
                    }
                    if ((head & CHAT_OVERHEAD) != 0) {
                        List<@Nullable Object> said = players.touched(pool, index);
                        said.set(MSG, text);
                        said.set(MSG_TICK, tick);
                    }
                }
                chat.add(new Chat(
                        CHAT_KINDS.get(head & CHAT_KIND),
                        from == null ? "" : from,
                        index == null ? -1 : index,
                        to,
                        text == null ? "" : text,
                        seq,
                        at,
                        (head & CHAT_DISTANT) != 0,
                        heard));
            }
            return chat;
        }
    }

    /**
     * One class's section as it is read: what each row held before the frame became (gone, replaced by a full record,
     * or patched), the keys of the full records, and the rows patched as they were.
     */
    private static final class Section {
        private static final byte GONE = 1;
        private static final byte FULL = 2;
        private static final byte PATCHED = 3;
        /** A step's state: this, plus its direction, plus 8 when it turned the row. */
        private static final byte STEPPED = 16;

        final Keys held;
        final byte[] state;
        final @Nullable List<@Nullable Object>[] was;
        final List<Long> fullKeys = new ArrayList<>();
        /** Each stepped row's facing before its step, by rank; made at the section's first step. */
        @Nullable
        Object @Nullable [] wasDir;

        int gone;

        @SuppressWarnings("unchecked")
        Section(Keys held) {
            this.held = held;
            this.state = new byte[held.size()];
            this.was = new List[held.size()];
        }

        private int checked(long r) {
            if (r >= held.size()) {
                throw new Malformed("rank " + r + " of " + held.size() + " rows");
            }
            if (state[(int) r] != 0) {
                throw new Malformed("a row twice in a section: " + held.key((int) r));
            }
            return (int) r;
        }

        void gone(Map<Long, List<@Nullable Object>> pool, long r) {
            int rank = checked(r);
            state[rank] = GONE;
            gone++;
            pool.remove(held.key(rank));
        }

        void full(Map<Long, List<@Nullable Object>> pool, long key, List<@Nullable Object> row) {
            int r = held.rank(key);
            if (r >= 0) {
                state[checked(r)] = FULL;
            }
            fullKeys.add(key);
            pool.put(key, row);
        }

        /** The row of rank {@code r}, to be patched in place: a copy of what it was, which is kept. */
        List<@Nullable Object> patch(Map<Long, List<@Nullable Object>> pool, long r) {
            int rank = checked(r);
            state[rank] = PATCHED;
            long key = held.key(rank);
            List<@Nullable Object> before = Objects.requireNonNull(pool.get(key));
            was[rank] = before;
            List<@Nullable Object> row = new ArrayList<>(before);
            pool.put(key, row);
            return row;
        }

        /** A step of the row of rank {@code r} in direction {@code d}, made in place: its patch is the step's columns. */
        void step(Map<Long, List<@Nullable Object>> pool, long r, int d) {
            int rank = checked(r);
            List<@Nullable Object> row = Objects.requireNonNull(pool.get(held.key(rank)));
            if (!(row.get(X) instanceof Long x) || !(row.get(Z) instanceof Long z)) {
                throw new Malformed("a step of a row without a place");
            }
            if (wasDir == null) {
                wasDir = new Object[state.length];
            }
            wasDir[rank] = row.get(DIR);
            row.set(X, x + DX[d]);
            row.set(Z, z + DZ[d]);
            row.set(DIR, (long) d);
            state[rank] = (byte) (STEPPED | d);
        }

        /** The row of {@code key}, which the reader holds now, to be changed in place after its section was read. */
        List<@Nullable Object> touched(Map<Long, List<@Nullable Object>> pool, long key) {
            int r = held.rank(key);
            if (r >= 0 && state[r] == 0) {
                patch(pool, r);
            } else if (r >= 0 && state[r] >= STEPPED) {
                int d = state[r] & 7;
                List<@Nullable Object> row = Objects.requireNonNull(pool.get(key));
                List<@Nullable Object> before = new ArrayList<>(row);
                before.set(X, (Long) Objects.requireNonNull(row.get(X)) - DX[d]);
                before.set(Z, (Long) Objects.requireNonNull(row.get(Z)) - DZ[d]);
                before.set(DIR, Objects.requireNonNull(wasDir)[r]);
                was[r] = before;
                state[r] = PATCHED;
            }
            return Objects.requireNonNull(pool.get(key));
        }

        long[] goneSorted() {
            long[] out = new long[gone];
            int o = 0;
            for (int r = 0; r < state.length; r++) {
                if (state[r] == GONE) {
                    out[o++] = held.key(r);
                }
            }
            return out;
        }

        long[] fullSorted() {
            long[] out = new long[fullKeys.size()];
            for (int i = 0; i < out.length; i++) {
                out[i] = fullKeys.get(i);
            }
            return out;
        }

        /** The section as a {@link ClassDelta}, its rows as {@code pool} holds them now. */
        ClassDelta delta(Map<Long, List<@Nullable Object>> pool) {
            List<Long> r = new ArrayList<>(gone);
            List<List<@Nullable Object>> p = new ArrayList<>();
            for (int rank = 0; rank < state.length; rank++) {
                if (state[rank] == GONE) {
                    r.add(held.key(rank));
                } else if (state[rank] >= STEPPED) {
                    int d = state[rank] & 7;
                    List<@Nullable Object> row = Objects.requireNonNull(pool.get(held.key(rank)));
                    List<@Nullable Object> patch = new ArrayList<>(7);
                    patch.add(held.key(rank));
                    if (DX[d] != 0) {
                        patch.add((long) X);
                        patch.add(row.get(X));
                    }
                    if (DZ[d] != 0) {
                        patch.add((long) Z);
                        patch.add(row.get(Z));
                    }
                    if (!Objects.equals(Objects.requireNonNull(wasDir)[rank], (long) d)) {
                        patch.add((long) DIR);
                        patch.add((long) d);
                    }
                    p.add(patch);
                } else if (state[rank] == PATCHED) {
                    long key = held.key(rank);
                    List<@Nullable Object> before = Objects.requireNonNull(was[rank]);
                    List<@Nullable Object> row = Objects.requireNonNull(pool.get(key));
                    List<@Nullable Object> patch = new ArrayList<>();
                    patch.add(key);
                    for (int c = 1; c < WIDTH; c++) {
                        if (!Objects.equals(before.get(c), row.get(c))) {
                            patch.add((long) c);
                            patch.add(row.get(c));
                        }
                    }
                    if (patch.size() > 1) {
                        p.add(patch);
                    }
                }
            }
            List<List<@Nullable Object>> u = new ArrayList<>(fullKeys.size());
            for (long key : fullKeys) {
                u.add(cut(Objects.requireNonNull(pool.get(key))));
            }
            return new ClassDelta(u, p, r);
        }

        private static List<@Nullable Object> cut(List<@Nullable Object> row) {
            int last = row.size() - 1;
            while (last > 0 && row.get(last) == null) {
                last--;
            }
            return new ArrayList<>(row.subList(0, last + 1));
        }
    }

    /** A frame being read. */
    private static final class In {
        final byte[] b;
        final int start;
        int at;
        final int end;

        In(byte[] b, int off, int len) {
            this.b = b;
            this.start = off;
            this.at = off;
            this.end = off + len;
        }

        int u8() {
            if (at >= end) {
                throw new Malformed("the frame ends early");
            }
            return b[at++] & 0xFF;
        }

        long uvarint() {
            long v = 0;
            for (int shift = 0; shift < 64; shift += 7) {
                int c = u8();
                v |= (long) (c & 0x7F) << shift;
                if ((c & 0x80) == 0) {
                    if (v < 0) {
                        throw new Malformed("a varint past 2^63");
                    }
                    return v;
                }
            }
            throw new Malformed("a varint of more than ten bytes");
        }

        int count() {
            long n = uvarint();
            if (n > end - at) {
                throw new Malformed("a count of " + n + " in " + (end - at) + " bytes");
            }
            return (int) n;
        }

        long nextKey(long last) {
            long k = last + 1 + uvarint();
            if (k < 0) {
                throw new Malformed("a key past 2^63");
            }
            return k;
        }

        @Nullable
        Long nint() {
            long v = uvarint();
            if (v == 0) {
                return null;
            }
            v--;
            return (v >>> 1) ^ -(v & 1);
        }

        @Nullable
        Long ntick(long frameTick) {
            Long age = nint();
            return age == null ? null : frameTick - age;
        }

        @Nullable
        String nstring(List<String> table) {
            long v = uvarint();
            if (v == 0) {
                return null;
            }
            if ((v & 1) != 0) {
                long i = (v - 1) / 2;
                if (i >= table.size()) {
                    throw new Malformed("string " + i + " of " + table.size());
                }
                return table.get((int) i);
            }
            long len = v / 2 - 1;
            if (len > end - at) {
                throw new Malformed("a string of " + len + " in " + (end - at) + " bytes");
            }
            String s = new String(b, at, (int) len, StandardCharsets.UTF_8);
            at += (int) len;
            table.add(s);
            return s;
        }

        void record(List<@Nullable Object> row, long tick, List<String> table, boolean nintIds) {
            int head = u8();
            int move = head & 0xF;
            if (move >= 1 && move <= 8) {
                Long x = (Long) row.get(X);
                Long z = (Long) row.get(Z);
                if (x == null || z == null) {
                    throw new Malformed("a step of a row without a place");
                }
                row.set(X, x + DX[move - 1]);
                row.set(Z, z + DZ[move - 1]);
                row.set(DIR, (long) (move - 1));
            } else if (move == MOVE_ABSOLUTE) {
                row.set(X, uvarint());
                row.set(Z, uvarint());
            } else if (move != 0) {
                throw new Malformed("no such motion: " + move);
            }
            if ((head & H_DIR) != 0) {
                row.set(DIR, nint());
            }
            if ((head & H_HP) != 0) {
                row.set(HP, nint());
            }
            if ((head & H_HIT) != 0) {
                row.set(DMG, nint());
                row.set(DMG_TICK, tick);
            }
            if ((head & H_EXT) == 0) {
                return;
            }
            long mask = uvarint();
            if ((mask >>> (EXT_WORN + 1)) != 0) {
                throw new Malformed("no such column in mask " + Long.toBinaryString(mask));
            }
            if ((mask & (1L << EXT_ID)) != 0) {
                row.set(ID, nintIds ? nint() : (Long) uvarint());
            }
            if ((mask & (1L << EXT_NAME)) != 0) {
                row.set(NAME, nstring(table));
            }
            if ((mask & (1L << EXT_BOOLS)) != 0) {
                int bits = u8();
                row.set(IN_COMBAT, (bits & 1) != 0 ? 1L : null);
                row.set(SKULLED, (bits & 2) != 0 ? 1L : null);
                row.set(NOTED, (bits & 4) != 0 ? 1L : null);
            }
            if ((mask & (1L << EXT_MAX_HP)) != 0) {
                row.set(MAX_HP, nint());
            }
            if ((mask & (1L << EXT_COMBAT)) != 0) {
                row.set(COMBAT, nint());
            }
            if ((mask & (1L << EXT_LOOK)) != 0) {
                row.set(LOOK, look(table));
            }
            if ((mask & (1L << EXT_DMG)) != 0) {
                row.set(DMG, nint());
                row.set(DMG_TICK, ntick(tick));
            }
            if ((mask & (1L << EXT_MSG)) != 0) {
                row.set(MSG, nstring(table));
                row.set(MSG_TICK, ntick(tick));
            }
            if ((mask & (1L << EXT_BUBBLE)) != 0) {
                row.set(BUBBLE, nint());
                row.set(BUBBLE_TICK, ntick(tick));
            }
            if ((mask & (1L << EXT_FLAGS)) != 0) {
                long f = uvarint();
                row.set(FLAGS, f == 0 ? null : f);
            }
            if ((mask & (1L << EXT_AMOUNT)) != 0) {
                row.set(AMOUNT, nint());
            }
            if ((mask & (1L << EXT_WORN)) != 0) {
                row.set(WORN, worn());
            }
        }

        @Nullable
        String worn() {
            long n = uvarint() - 1;
            if (n < 0) {
                return null;
            }
            if (n > MAX_WORN) {
                throw new Malformed("worn items: " + n);
            }
            StringBuilder sb = new StringBuilder();
            for (long i = 0; i < n; i++) {
                if (i > 0) {
                    sb.append(',');
                }
                sb.append(uvarint()).append(':').append(uvarint()).append(':').append(uvarint());
            }
            return sb.toString();
        }

        @Nullable
        String look(List<String> table) {
            long tag = uvarint();
            if (tag == 0) {
                return null;
            }
            if (tag == 1) {
                return nstring(table);
            }
            if (tag != 2 && tag != 3) {
                throw new Malformed("no such appearance tag: " + tag);
            }
            StringBuilder s = new StringBuilder(48);
            if (tag == 3) {
                for (int i = 0; i < 12; i++) {
                    s.append(i == 0 ? "" : ",").append(uvarint());
                }
            }
            s.append('|');
            for (int i = 0; i < 4; i++) {
                s.append(i == 0 ? "" : ",").append(uvarint());
            }
            return s.toString();
        }
    }
}
