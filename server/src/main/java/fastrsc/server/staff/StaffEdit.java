package fastrsc.server.staff;

import java.io.DataInput;
import java.io.DataOutput;
import java.io.IOException;
import java.util.Locale;
import java.util.Map;

/**
 * One edit a staff member makes of a character on the website (docs/staff-edits.md), as data: what the page asked for,
 * which the world holding the character applies to its player, or the website to the stored row of one no world holds.
 * An item edit names the slot and what the page saw in it, and applies only while the slot still holds that, so a page
 * a step behind changes nothing (U177's rule).
 */
public sealed interface StaffEdit {

    /** A character's item container. */
    enum Box {
        INVENTORY,
        BANK,
        EQUIPMENT;

        public String key() {
            return name().toLowerCase(Locale.ROOT);
        }

        public static Box of(String key) {
            for (Box b : values()) {
                if (b.key().equals(key)) {
                    return b;
                }
            }
            throw new IllegalArgumentException("no item container is named " + key);
        }
    }

    /** The cache value types as the store keeps them, by their names on the page. */
    java.util.List<String> CACHE_TYPES = java.util.List.of("int", "string", "boolean", "long");
    /** The longest string a cache value set here is, in characters: well within what the bus carries ({@code writeUTF}). */
    int CACHE_STRING_MAX = 1_000;

    /** The capability that allows it. */
    StaffRules.Capability capability();

    /**
     * Why a staff member of {@code group} may not make {@code e} under {@code rules}; null when they may. The website checks
     * it on the issuer's stored rank (a player's while banned) and their session's group, the stricter; the world on the
     * group the edit was posted with.
     */
    static String notAllowed(StaffRules rules, String issuer, int group, StaffEdit e) {
        if (e instanceof Batch b) {
            for (int i = 0; i < b.edits().size(); i++) {
                String no = notAllowed(rules, issuer, group, b.edits().get(i));
                if (no != null) {
                    return StoredEdits.numbered(i, no);
                }
            }
            return null;
        }
        if (!rules.allows(group, e.capability())) {
            return issuer + "'s group (" + group + ") may not " + e.capability().key();
        }
        if (e instanceof Equip q && q.force() && !rules.allows(group, StaffRules.Capability.FORCE_EQUIP)) {
            return issuer + "'s group (" + group + ") may not " + StaffRules.Capability.FORCE_EQUIP.key();
        }
        return null;
    }

    /**
     * Why a staff member of {@code group} may not edit a character of {@code target}'s group: the staff commands' rank test,
     * one of the issuer's rank or higher out of reach but for the issuer's own ({@code own}); null when they may.
     */
    static String outranked(int group, boolean own, int target) {
        return !own && target != StaffRules.USER && group >= target ? "You can not modify a staff member of equal or greater rank." : null;
    }

    /** Whether the edit is of items; a batch where any of its edits is. */
    default boolean items() {
        if (this instanceof Batch b) {
            return b.edits().stream().anyMatch(StaffEdit::items);
        }
        return this instanceof Remove || this instanceof Spawn || this instanceof Move || this instanceof Drop || this instanceof Equip
                || this instanceof Unequip;
    }

    /**
     * Edits made together, in order, each on what the ones before it left: all of them, or none where one is refused. Each
     * is allowed by its own capability.
     */
    record Batch(java.util.List<StaffEdit> edits) implements StaffEdit {
        /** The most edits a batch holds. */
        public static final int MAX = 100;

        public Batch {
            edits = java.util.List.copyOf(edits);
            if (edits.isEmpty() || edits.size() > MAX || edits.stream().anyMatch(e -> e instanceof Batch)) {
                throw new IllegalArgumentException("a batch is 1 to " + MAX + " edits, none of them a batch");
            }
        }

        /** None of its own: {@link #notAllowed} checks each edit's. */
        @Override
        public StaffRules.Capability capability() {
            throw new UnsupportedOperationException("a batch's edits each need their own capability");
        }
    }

    /** {@code amount} of the item in the slot taken away; the slot holds {@code expected} of it. */
    record Remove(Box from, int slot, int item, boolean noted, int expected, int amount) implements StaffEdit {
        public Remove {
            slotted(slot, item, expected, amount);
        }

        @Override
        public StaffRules.Capability capability() {
            return StaffRules.Capability.EDIT_ITEMS;
        }
    }

    /** {@code amount} of the item made in the inventory or the bank. */
    record Spawn(Box to, int item, boolean noted, int amount) implements StaffEdit {
        public Spawn {
            if (to == Box.EQUIPMENT || item < 0 || amount < 1) {
                throw new IllegalArgumentException("an item is made in the inventory or the bank, one or more of it");
            }
            if (noted && to == Box.BANK) {
                throw new IllegalArgumentException("the bank keeps no notes");
            }
        }

        @Override
        public StaffRules.Capability capability() {
            return StaffRules.Capability.SPAWN_ITEMS;
        }
    }

    /**
     * {@code amount} of the item in the slot moved between the inventory and the bank; a worn item leaves its equipment slot
     * only by an {@link Unequip}.
     */
    record Move(Box from, int slot, int item, boolean noted, int expected, int amount, Box to) implements StaffEdit {
        public Move {
            slotted(slot, item, expected, amount);
            if (from == to || from == Box.EQUIPMENT || to == Box.EQUIPMENT) {
                throw new IllegalArgumentException("an item moves between the inventory and the bank");
            }
        }

        @Override
        public StaffRules.Capability capability() {
            return StaffRules.Capability.EDIT_ITEMS;
        }
    }

    /** {@code amount} of the item in the inventory slot dropped at the player's tile, the player's. */
    record Drop(int slot, int item, boolean noted, int expected, int amount) implements StaffEdit {
        public Drop {
            slotted(slot, item, expected, amount);
        }

        @Override
        public StaffRules.Capability capability() {
            return StaffRules.Capability.EDIT_ITEMS;
        }
    }

    /**
     * The inventory slot's item put on, through the game's own wield; {@code force} passes its quest requirements, never its
     * level requirements, which the login's check would take it off for, nor any slot or room rule.
     */
    record Equip(int slot, int item, boolean noted, int expected, boolean force) implements StaffEdit {
        public Equip {
            slotted(slot, item, expected, expected);
        }

        @Override
        public StaffRules.Capability capability() {
            return StaffRules.Capability.EDIT_ITEMS;
        }
    }

    /**
     * The worn item taken off through the game's own unwield, whole: the equipment tab's slot's into the inventory, or an
     * inventory slot's wielded item unwielded in place.
     */
    record Unequip(Box from, int slot, int item, boolean noted, int expected) implements StaffEdit {
        public Unequip {
            slotted(slot, item, expected, expected);
            if (from == Box.BANK) {
                throw new IllegalArgumentException("an item is taken off from the equipment tab or the inventory");
            }
        }

        @Override
        public StaffRules.Capability capability() {
            return StaffRules.Capability.EDIT_ITEMS;
        }
    }

    /** A skill's current and maximum levels; a maximum that changes puts the experience at its level's start. */
    record Stat(int skill, int current, int max) implements StaffEdit {
        public Stat {
            if (skill < 0 || current < 1 || current > 255 || max < 1) {
                throw new IllegalArgumentException("a skill's current level is 1 to 255, its maximum 1 or more");
            }
        }

        @Override
        public StaffRules.Capability capability() {
            return StaffRules.Capability.EDIT_STATS;
        }
    }

    /**
     * A skill's experience, {@code xp} whole points (a quarter of what the world holds): the levels move with it as
     * {@code ::setxp} moves them, the current level keeping its distance from the maximum.
     */
    record Experience(int skill, long xp) implements StaffEdit {
        /** The most whole experience there is room for in quarter points. */
        public static final long MAX = Long.MAX_VALUE / 4;

        public Experience {
            if (skill < 0 || xp < 0 || xp > MAX) {
                throw new IllegalArgumentException("a skill's experience is 0 to " + MAX);
            }
        }

        @Override
        public StaffRules.Capability capability() {
            return StaffRules.Capability.EDIT_STATS;
        }
    }

    /** The character's tile; its floor is in {@code y}, 944 a floor. */
    record Location(int x, int y) implements StaffEdit {
        @Override
        public StaffRules.Capability capability() {
            return StaffRules.Capability.EDIT_LOCATION;
        }
    }

    /** A quest's stage, -1 complete. */
    record Quest(int quest, int stage) implements StaffEdit {
        public Quest {
            if (quest < 0) {
                throw new IllegalArgumentException("no quest has a negative id");
            }
        }

        @Override
        public StaffRules.Capability capability() {
            return StaffRules.Capability.EDIT_QUESTS;
        }
    }

    /** A cache key set to {@code value} of {@code type}, or removed where {@code value} is null. */
    record Cache(String key, String type, String value) implements StaffEdit {
        public Cache {
            if (key == null || key.isBlank() || key.length() > 64) {
                throw new IllegalArgumentException("a cache key is a name of 1 to 64 characters");
            }
            if (value != null) {
                if (!CACHE_TYPES.contains(type)) {
                    throw new IllegalArgumentException("a cache value is an int, a string, a boolean or a long");
                }
                if (value.length() > CACHE_STRING_MAX) {
                    throw new IllegalArgumentException("a cache value is at most " + CACHE_STRING_MAX + " characters");
                }
                var _ = typed(type, value);
            }
        }

        @Override
        public StaffRules.Capability capability() {
            return StaffRules.Capability.EDIT_CACHE;
        }

        /** The value as the cache holds it. */
        public Object typed() {
            return typed(type, value);
        }

        private static Object typed(String type, String value) {
            return switch (type) {
                case "int" -> Integer.parseInt(value);
                case "long" -> Long.parseLong(value);
                case "boolean" -> switch (value) {
                    case "true" -> Boolean.TRUE;
                    case "false" -> Boolean.FALSE;
                    default -> throw new IllegalArgumentException("a boolean is true or false");
                };
                default -> value;
            };
        }
    }

    /** The fatigue, as {@code ::fatigue} takes it: a percentage. */
    record Fatigue(int percent) implements StaffEdit {
        public Fatigue {
            if (percent < 0 || percent > 100) {
                throw new IllegalArgumentException("fatigue is 0 to 100 per cent");
            }
        }

        @Override
        public StaffRules.Capability capability() {
            return StaffRules.Capability.EDIT_FATIGUE;
        }
    }

    private static void slotted(int slot, int item, int expected, int amount) {
        if (slot < 0 || item < 0 || amount < 1 || amount > expected) {
            throw new IllegalArgumentException("an item edit names a slot, the item in it and 1 to its amount");
        }
    }

    /** The edit as its JSON object, the {@code staff_edits.op} column's. */
    default String json() {
        Json o = new Json();
        switch (this) {
            case Remove r -> o.s("kind", "remove").s("from", r.from().key()).i("slot", r.slot()).i("item", r.item()).b("noted", r.noted())
                    .i("expected", r.expected()).i("amount", r.amount());
            case Spawn s -> o.s("kind", "spawn").s("to", s.to().key()).i("item", s.item()).b("noted", s.noted()).i("amount", s.amount());
            case Move m -> o.s("kind", "move").s("from", m.from().key()).i("slot", m.slot()).i("item", m.item()).b("noted", m.noted())
                    .i("expected", m.expected()).i("amount", m.amount()).s("to", m.to().key());
            case Drop d -> o.s("kind", "drop").i("slot", d.slot()).i("item", d.item()).b("noted", d.noted()).i("expected", d.expected())
                    .i("amount", d.amount());
            case Stat s -> o.s("kind", "stat").i("skill", s.skill()).i("current", s.current()).i("max", s.max());
            case Experience x -> o.s("kind", "xp").i("skill", x.skill()).i("xp", x.xp());
            case Location l -> o.s("kind", "location").i("x", l.x()).i("y", l.y());
            case Quest q -> o.s("kind", "quest").i("quest", q.quest()).i("stage", q.stage());
            case Cache c -> o.s("kind", "cache").s("key", c.key()).s("type", c.type()).s("value", c.value());
            case Fatigue f -> o.s("kind", "fatigue").i("percent", f.percent());
            case Equip q -> o.s("kind", "equip").i("slot", q.slot()).i("item", q.item()).b("noted", q.noted()).i("expected", q.expected())
                    .b("force", q.force());
            case Unequip u -> o.s("kind", "unequip").s("from", u.from().key()).i("slot", u.slot()).i("item", u.item()).b("noted", u.noted())
                    .i("expected", u.expected());
            case Batch b -> o.s("kind", "batch").raw("edits", array(b.edits().stream().map(StaffEdit::json).toList()));
        }
        return o.done();
    }

    /** The edit a JSON object read into a map names ({@link #json}); an {@link IllegalArgumentException} for anything else. */
    static StaffEdit of(Map<String, ?> o) {
        String kind = text(o, "kind");
        return switch (kind == null ? "" : kind) {
            case "remove" -> new Remove(box(o, "from"), num(o, "slot"), num(o, "item"), flag(o, "noted"), num(o, "expected"), num(o, "amount"));
            case "spawn" -> new Spawn(box(o, "to"), num(o, "item"), flag(o, "noted"), num(o, "amount"));
            case "move" -> new Move(box(o, "from"), num(o, "slot"), num(o, "item"), flag(o, "noted"), num(o, "expected"), num(o, "amount"),
                    box(o, "to"));
            case "drop" -> new Drop(num(o, "slot"), num(o, "item"), flag(o, "noted"), num(o, "expected"), num(o, "amount"));
            case "stat" -> new Stat(num(o, "skill"), num(o, "current"), num(o, "max"));
            case "xp" -> new Experience(num(o, "skill"), whole(o, "xp"));
            case "location" -> new Location(num(o, "x"), num(o, "y"));
            case "quest" -> new Quest(num(o, "quest"), num(o, "stage"));
            case "cache" -> new Cache(text(o, "key"), text(o, "type"), text(o, "value"));
            case "fatigue" -> new Fatigue(num(o, "percent"));
            case "equip" -> new Equip(num(o, "slot"), num(o, "item"), flag(o, "noted"), num(o, "expected"), flag(o, "force"));
            case "unequip" -> new Unequip(box(o, "from"), num(o, "slot"), num(o, "item"), flag(o, "noted"), num(o, "expected"));
            case "batch" -> {
                if (!(o.get("edits") instanceof java.util.List<?> l)) {
                    throw new IllegalArgumentException("a batch's edits are a list");
                }
                java.util.List<StaffEdit> edits = new java.util.ArrayList<>();
                for (Object one : l) {
                    if (!(one instanceof Map<?, ?> m)) {
                        throw new IllegalArgumentException("a batch's edit is an object");
                    }
                    @SuppressWarnings("unchecked")
                    Map<String, ?> edit = (Map<String, ?>) m;
                    edits.add(of(edit));
                }
                yield new Batch(edits);
            }
            default -> throw new IllegalArgumentException("no staff edit is of the kind " + kind);
        };
    }

    /** JSON values as one array. */
    static String array(java.util.List<String> values) {
        return "[" + String.join(",", values) + "]";
    }

    private static String text(Map<String, ?> o, String k) {
        Object v = o.get(k);
        if (v != null && !(v instanceof String)) {
            throw new IllegalArgumentException(k + " is a string");
        }
        return (String) v;
    }

    private static int num(Map<String, ?> o, String k) {
        if (!(o.get(k) instanceof Number n) || n.doubleValue() != Math.rint(n.doubleValue()) || n.longValue() != n.intValue()) {
            throw new IllegalArgumentException(k + " is a whole number");
        }
        return n.intValue();
    }

    private static long whole(Map<String, ?> o, String k) {
        Object v = o.get(k);
        if (v instanceof Integer || v instanceof Long || v instanceof Short || v instanceof Byte) {
            return ((Number) v).longValue();
        }
        if (v instanceof Number n && !(v instanceof java.math.BigInteger) && !(v instanceof java.math.BigDecimal)
                && n.doubleValue() == Math.rint(n.doubleValue()) && Math.abs(n.doubleValue()) < 0x1p63) {
            return n.longValue();
        }
        throw new IllegalArgumentException(k + " is a whole number");
    }

    private static boolean flag(Map<String, ?> o, String k) {
        Object v = o.get(k);
        if (v == null) {
            return false;
        }
        if (!(v instanceof Boolean b)) {
            throw new IllegalArgumentException(k + " is true or false");
        }
        return b;
    }

    private static Box box(Map<String, ?> o, String k) {
        String v = text(o, k);
        if (v == null) {
            throw new IllegalArgumentException(k + " names an item container");
        }
        return Box.of(v);
    }

    /** The edit on the bus. */
    default void write(DataOutput out) throws IOException {
        switch (this) {
            case Remove r -> {
                out.writeByte(1);
                slotted(out, r.from(), r.slot(), r.item(), r.noted(), r.expected(), r.amount());
            }
            case Spawn s -> {
                out.writeByte(2);
                out.writeByte(s.to().ordinal());
                out.writeInt(s.item());
                out.writeBoolean(s.noted());
                out.writeInt(s.amount());
            }
            case Move m -> {
                out.writeByte(3);
                slotted(out, m.from(), m.slot(), m.item(), m.noted(), m.expected(), m.amount());
                out.writeByte(m.to().ordinal());
            }
            case Drop d -> {
                out.writeByte(4);
                slotted(out, Box.INVENTORY, d.slot(), d.item(), d.noted(), d.expected(), d.amount());
            }
            case Stat s -> {
                out.writeByte(5);
                out.writeInt(s.skill());
                out.writeInt(s.current());
                out.writeInt(s.max());
            }
            case Location l -> {
                out.writeByte(6);
                out.writeInt(l.x());
                out.writeInt(l.y());
            }
            case Quest q -> {
                out.writeByte(7);
                out.writeInt(q.quest());
                out.writeInt(q.stage());
            }
            case Cache c -> {
                out.writeByte(8);
                out.writeUTF(c.key());
                out.writeBoolean(c.value() != null);
                if (c.value() != null) {
                    out.writeUTF(c.type());
                    out.writeUTF(c.value());
                }
            }
            case Fatigue f -> {
                out.writeByte(9);
                out.writeInt(f.percent());
            }
            case Equip q -> {
                out.writeByte(10);
                slotted(out, Box.INVENTORY, q.slot(), q.item(), q.noted(), q.expected(), q.expected());
                out.writeBoolean(q.force());
            }
            case Unequip u -> {
                out.writeByte(11);
                slotted(out, u.from(), u.slot(), u.item(), u.noted(), u.expected(), u.expected());
            }
            case Experience x -> {
                out.writeByte(12);
                out.writeInt(x.skill());
                out.writeLong(x.xp());
            }
            case Batch b -> {
                out.writeByte(13);
                out.writeInt(b.edits().size());
                for (StaffEdit one : b.edits()) {
                    one.write(out);
                }
            }
        }
    }

    private static void slotted(DataOutput out, Box box, int slot, int item, boolean noted, int expected, int amount) throws IOException {
        out.writeByte(box.ordinal());
        out.writeInt(slot);
        out.writeInt(item);
        out.writeBoolean(noted);
        out.writeInt(expected);
        out.writeInt(amount);
    }

    /** An edit {@link #write} wrote; an {@link IllegalArgumentException} for anything else. */
    static StaffEdit read(DataInput in) throws IOException {
        int kind = in.readByte();
        return switch (kind) {
            case 1 -> new Remove(box(in), in.readInt(), in.readInt(), in.readBoolean(), in.readInt(), in.readInt());
            case 2 -> new Spawn(box(in), in.readInt(), in.readBoolean(), in.readInt());
            case 3 -> new Move(box(in), in.readInt(), in.readInt(), in.readBoolean(), in.readInt(), in.readInt(), box(in));
            case 4 -> {
                var _ = box(in);
                yield new Drop(in.readInt(), in.readInt(), in.readBoolean(), in.readInt(), in.readInt());
            }
            case 5 -> new Stat(in.readInt(), in.readInt(), in.readInt());
            case 6 -> new Location(in.readInt(), in.readInt());
            case 7 -> new Quest(in.readInt(), in.readInt());
            case 8 -> {
                String key = in.readUTF();
                yield in.readBoolean() ? new Cache(key, in.readUTF(), in.readUTF()) : new Cache(key, null, null);
            }
            case 9 -> new Fatigue(in.readInt());
            case 10 -> {
                var _ = box(in);
                int slot = in.readInt();
                int item = in.readInt();
                boolean noted = in.readBoolean();
                int expected = in.readInt();
                var _ = in.readInt();
                yield new Equip(slot, item, noted, expected, in.readBoolean());
            }
            case 11 -> {
                Box from = box(in);
                int slot = in.readInt();
                int item = in.readInt();
                boolean noted = in.readBoolean();
                int expected = in.readInt();
                var _ = in.readInt();
                yield new Unequip(from, slot, item, noted, expected);
            }
            case 12 -> new Experience(in.readInt(), in.readLong());
            case 13 -> {
                int n = in.readInt();
                if (n < 1 || n > Batch.MAX) {
                    throw new IllegalArgumentException("not a staff edit batch");
                }
                java.util.List<StaffEdit> edits = new java.util.ArrayList<>(n);
                for (int i = 0; i < n; i++) {
                    edits.add(read(in));
                }
                yield new Batch(edits);
            }
            default -> throw new IllegalArgumentException("not a staff edit");
        };
    }

    private static Box box(DataInput in) throws IOException {
        int b = in.readByte();
        if (b < 0 || b >= Box.values().length) {
            throw new IllegalArgumentException("not an item container");
        }
        return Box.values()[b];
    }

    /** A JSON object written field by field, in order. */
    final class Json {
        private final StringBuilder b = new StringBuilder("{");

        public Json s(String k, String v) {
            key(k);
            if (v == null) {
                b.append("null");
            } else {
                quote(b, v);
            }
            return this;
        }

        public Json i(String k, long v) {
            key(k);
            b.append(v);
            return this;
        }

        public Json b(String k, boolean v) {
            key(k);
            b.append(v);
            return this;
        }

        /** {@code v}, a JSON value as text, as it is. */
        public Json raw(String k, String v) {
            key(k);
            b.append(v);
            return this;
        }

        private void key(String k) {
            if (b.length() > 1) {
                b.append(',');
            }
            quote(b, k);
            b.append(':');
        }

        public String done() {
            return b.append('}').toString();
        }

        static void quote(StringBuilder b, String s) {
            b.append('"');
            for (int i = 0; i < s.length(); i++) {
                char c = s.charAt(i);
                switch (c) {
                    case '"' -> b.append("\\\"");
                    case '\\' -> b.append("\\\\");
                    case '\n' -> b.append("\\n");
                    case '\r' -> b.append("\\r");
                    case '\t' -> b.append("\\t");
                    default -> {
                        if (c < 0x20) {
                            b.append(String.format("\\u%04x", (int) c));
                        } else {
                            b.append(c);
                        }
                    }
                }
            }
            b.append('"');
        }
    }
}
