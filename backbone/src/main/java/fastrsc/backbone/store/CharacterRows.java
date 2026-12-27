package fastrsc.backbone.store;

import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterRow;
import java.sql.Array;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Types;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

/**
 * A character's rows as the schema keeps them (docs/schema.md §2.2): the character's one row of arrays, its bank row, its
 * presets' rows and its account's friend and ignore entries; how a read turns them into a {@link CharacterRow} and how
 * a save writes what differs from the image, any number of characters at once, one batch per statement.
 */
public final class CharacterRows {

    private CharacterRows() {}

    /** The players table's appearance defaults (core.sqlite:238-260), a character made before its appearance is set. */
    public static final CharacterRow.Appearance NEW_APPEARANCE = new CharacterRow.Appearance(2, 8, 14, 0, 1, 2, true);

    /**
     * The characters' columns a read selects, from {@code c}, in {@link #character}'s order, but the creation time and the
     * four stored privacy settings, which are the account's ({@code a}); the bank's after them, then where the account's
     * socials stand on the bus and its waiting delayed ignores (D-socials-every-realm).
     */
    static final String COLUMNS = "c.id, a.created_ws, c.last_login_ws, c.last_ip, c.hair_colour, c.top_colour, c.trouser_colour,"
            + " c.skin_colour, c.head_sprite, c.body_sprite, c.male, a.block_chat, a.block_private, a.block_trade, a.block_duel,"
            + " c.camera_auto, c.one_mouse, c.sound_off, c.iron_mode, c.iron_restriction, c.iron_hc_death, c.exp_capped,"
            + " c.cache_key, c.cache_type, c.cache_value, c.quest_id, c.quest_stage, c.kill_npc, c.kill_count, c.eq_slot,"
            + " c.eq_item, c.eq_amount, c.eq_noted, c.eq_worn, c.inv_item, c.inv_amount, c.inv_noted, c.inv_worn, c.skill_cur,"
            + " c.skill_max, c.skill_xp, c.quest_points, c.pk_kills, c.pk_deaths, c.npc_kills, c.combat_style, c.fatigue, c.x, c.y,"
            + " c.save_seq, b.item, b.amount, b.noted, b.worn, a.socials_version, a.delayed_ignores";

    /** How many columns {@link #COLUMNS} names. */
    static final int COLUMN_COUNT = 56;

    /**
     * The presets of the character {@code c}, flattened to one element a filled slot, for a lateral join: preset,
     * container (0 inventory, 1 equipment), slot, item, amount, noted, in that order.
     */
    static final String PRESETS = "LEFT JOIN LATERAL (SELECT array_agg(f.preset ORDER BY f.preset, f.container, f.slot) ps,"
            + " array_agg(f.container ORDER BY f.preset, f.container, f.slot) ct, array_agg(f.slot ORDER BY f.preset, f.container, f.slot) sl,"
            + " array_agg(f.item ORDER BY f.preset, f.container, f.slot) id, array_agg(f.amount ORDER BY f.preset, f.container, f.slot) am,"
            + " array_agg(f.noted ORDER BY f.preset, f.container, f.slot) nt FROM character_presets p, LATERAL ("
            + " SELECT p.preset::int AS preset, 0 AS container, unnest(p.inv_slot) AS slot, unnest(p.inv_item) AS item,"
            + " unnest(p.inv_amount) AS amount, unnest(p.inv_noted) AS noted"
            + " UNION ALL SELECT p.preset::int, 1, unnest(p.eq_slot), unnest(p.eq_item), unnest(p.eq_amount), unnest(p.eq_noted)) f"
            + " WHERE p.character_id = c.id) ps ON true";

    /** The account's friends and ignores, in their order, for lateral joins on the account {@code a}. */
    static final String SOCIALS = "LEFT JOIN LATERAL (SELECT array_agg(hash ORDER BY ord, hash) h, array_agg(name ORDER BY ord, hash) n,"
            + " array_agg(former_name ORDER BY ord, hash) f FROM account_friends WHERE account_id = a.id) fr ON true"
            + " LEFT JOIN LATERAL (SELECT array_agg(hash ORDER BY ord, hash, nth) h, array_agg(former_hash ORDER BY ord, hash, nth) f"
            + " FROM account_ignores WHERE account_id = a.id) ig ON true";

    /**
     * The account's columns a read selects, from the account {@code a} and its user {@code u} ({@link #ACCOUNTS}), in
     * {@link Account#read}'s order: the password, the ban, the rank and the flags are the user's.
     */
    static final String ACCOUNT_COLUMNS = "a.id, a.username, u.password, u.password_salt, u.banned_until_ms, u.rank, a.version,"
            + " a.former_name, u.mute_until_ms, u.global_mute_until_ms, u.shadow_mute, u.map_hidden";

    /** The user {@code u}'s flags' columns, in {@link #flags}'s order. */
    public static final String USER_FLAGS = "u.mute_until_ms, u.global_mute_until_ms, u.shadow_mute, u.map_hidden";

    /** The accounts as {@code a} with each one's user as {@code u}, what {@link #ACCOUNT_COLUMNS} reads from. */
    public static final String ACCOUNTS = "accounts a JOIN users u ON u.id = a.user_id";

    /** How many columns {@link #ACCOUNT_COLUMNS} names. */
    static final int ACCOUNT_COLUMN_COUNT = 12;

    /** An account as a read sees it: what a load takes into its character, and the login's data. */
    public record Account(long id, String username, String password, String salt, long banned, int rank, long version,
            String formerName, fastrsc.server.persist.CharacterStore.UserFlags flags) {

        /** {@link #ACCOUNT_COLUMNS} from {@code at}. */
        static Account read(Connection c, ResultSet rs, int at) throws SQLException {
            return new Account(rs.getLong(at), rs.getString(at + 1), rs.getString(at + 2), rs.getString(at + 3), rs.getLong(at + 4),
                    rs.getInt(at + 5), rs.getLong(at + 6), rs.getString(at + 7), CharacterRows.flags(rs, at + 8));
        }
    }

    /** {@link #USER_FLAGS} from {@code at}. */
    public static fastrsc.server.persist.CharacterStore.UserFlags flags(ResultSet rs, int at) throws SQLException {
        long mute = rs.getLong(at);
        Long muteExpires = rs.wasNull() ? null : mute;
        long global = rs.getLong(at + 1);
        Long globalMute = rs.wasNull() ? null : global;
        boolean shadow = rs.getBoolean(at + 2);
        Boolean shadowMute = rs.wasNull() ? null : shadow;
        return new fastrsc.server.persist.CharacterStore.UserFlags(muteExpires, globalMute, shadowMute, rs.getBoolean(at + 3));
    }

    /** A character as one read sees it: its row, the save sequence it was read at, and its account's socials' parts. */
    record Stored(CharacterRow row, long seq) {}

    /**
     * The character's columns of a read from {@code at} ({@link #COLUMNS}), with its account's {@code account} fields and
     * socials: the row a load returns, its group the account's rank and its user's flags with it, and when the account's
     * pending recovery change was asked ({@code recoveryChangeSet}, 0 for none).
     */
    static Stored character(Connection c, ResultSet rs, int at, Account account, List<CharacterRow.Friend> friends,
            List<CharacterRow.Ignore> ignores, int presetsAt, long recoveryChangeSet, CacheKeys keys) throws SQLException {
        long id = rs.getLong(at);
        CharacterRow.Appearance appearance = new CharacterRow.Appearance(rs.getInt(at + 4), rs.getInt(at + 5), rs.getInt(at + 6),
                rs.getInt(at + 7), rs.getInt(at + 8), rs.getInt(at + 9), rs.getBoolean(at + 10));
        CharacterRow.Settings settings = new CharacterRow.Settings(rs.getInt(at + 11), rs.getInt(at + 12), rs.getInt(at + 13),
                rs.getInt(at + 14), rs.getBoolean(at + 15), rs.getBoolean(at + 16), rs.getBoolean(at + 17));
        rs.getInt(at + 18);
        CharacterRow.IronMan ironMan = rs.wasNull() ? null : new CharacterRow.IronMan(rs.getInt(at + 18), rs.getInt(at + 19), rs.getInt(at + 20));
        long[] expCaps = longsOrNull(rs, at + 21);
        Map<String, Object> cache = cache(c, rs, at + 22, keys);
        long socialsVersion = rs.getLong(at + 54);
        // The waiting delayed ignores are the account's once a save has stored its socials where the bus orders them, a
        // deliberate deviation (design §2, D-socials-every-realm).
        if (socialsVersion > 0) {
            String kept = rs.getString(at + 55);
            if (kept.isEmpty()) {
                cache.remove(fastrsc.server.persist.Socials.DELAYED_IGNORES_KEPT);
            } else {
                cache.put(fastrsc.server.persist.Socials.DELAYED_IGNORES_KEPT, kept);
            }
        }
        // Quests in the order they were saved and kill counts in the order first put, which a login puts them back in.
        Map<Integer, Integer> quests = pairs(ints(rs, at + 25), ints(rs, at + 26));
        Map<Integer, Integer> kills = pairs(ints(rs, at + 27), ints(rs, at + 28));
        List<CharacterRow.Slot> equipment = new ArrayList<>();
        int[] es = ints(rs, at + 29);
        int[] ei = ints(rs, at + 30);
        int[] ea = ints(rs, at + 31);
        boolean[] en = bools(rs, at + 32);
        boolean[] ew = boolsOrNull(rs, at + 33);
        for (int k = 0; k < es.length; k++) {
            equipment.add(new CharacterRow.Slot(es[k], ei[k], ea[k], en[k], ew == null || ew[k]));
        }
        List<CharacterRow.Slot> inventory = slots(ints(rs, at + 34), ints(rs, at + 35), bools(rs, at + 36), bools(rs, at + 37));
        int[] level = ints(rs, at + 38);
        int[] max = ints(rs, at + 39);
        long[] xp = longs(rs, at + 40);
        CharacterRow.Counts counts = new CharacterRow.Counts(rs.getInt(at + 42), rs.getInt(at + 43), rs.getInt(at + 44));
        long seq = rs.getLong(at + 49);
        int[] bi = ints(rs, at + 50);
        boolean[] bw = boolsOrNull(rs, at + 53);
        List<CharacterRow.Slot> bank = slots(bi, ints(rs, at + 51), bools(rs, at + 52), bw == null ? new boolean[bi.length] : bw);
        List<CharacterRow.Preset> presets = presets(rs, presetsAt);
        CharacterRow row = new CharacterRow(id, account.username(), account.password(), account.rank(), rs.getInt(at + 47),
                rs.getInt(at + 48), rs.getLong(at + 1), rs.getLong(at + 2), rs.getString(at + 3), rs.getInt(at + 46), rs.getInt(at + 45),
                rs.getInt(at + 41), level, max, xp, inventory, equipment, bank, cache, quests, kills, appearance, counts, settings, ironMan,
                friends, ignores, presets, expCaps, account.version(), account.banned(), account.flags(), recoveryChangeSet,
                new fastrsc.server.persist.SocialsAt.At(socialsVersion));
        return new Stored(row, seq);
    }

    /** The account's friends from a read's {@link #SOCIALS} columns at {@code at}. */
    static List<CharacterRow.Friend> friends(ResultSet rs, int at) throws SQLException {
        List<CharacterRow.Friend> out = new ArrayList<>();
        long[] h = longs(rs, at);
        String[] n = strings(rs, at + 1);
        String[] f = strings(rs, at + 2);
        for (int k = 0; k < h.length; k++) {
            out.add(new CharacterRow.Friend(h[k], n[k], f[k]));
        }
        return out;
    }

    /** The account's ignores from a read's {@link #SOCIALS} columns at {@code at}. */
    static List<CharacterRow.Ignore> ignores(ResultSet rs, int at) throws SQLException {
        List<CharacterRow.Ignore> out = new ArrayList<>();
        long[] h = longs(rs, at);
        long[] f = longs(rs, at + 1);
        for (int k = 0; k < h.length; k++) {
            out.add(new CharacterRow.Ignore(h[k], f[k]));
        }
        return out;
    }

    /** A cache's three arrays from {@code at}, by key; empty for null arrays. */
    static Map<String, Object> cache(Connection c, ResultSet rs, int at, CacheKeys keys) throws SQLException {
        Map<String, Object> cache = new TreeMap<>();
        short[] k = shorts(rs, at);
        int[] t = ints(rs, at + 1);
        String[] v = strings(rs, at + 2);
        for (int i = 0; i < k.length; i++) {
            cache.put(keys.name(c, k[i]), value(t[i], v[i]));
        }
        return cache;
    }

    /** Each bank preset by its slot, at least {@link Player#BANK_PRESETS}, from {@link #PRESETS}' columns at {@code at}. */
    private static List<CharacterRow.Preset> presets(ResultSet rs, int at) throws SQLException {
        int[] preset = ints(rs, at);
        int[] container = ints(rs, at + 1);
        int[] slot = ints(rs, at + 2);
        int[] item = ints(rs, at + 3);
        int[] amount = ints(rs, at + 4);
        boolean[] noted = bools(rs, at + 5);
        List<List<List<CharacterRow.Slot>>> byPreset = new ArrayList<>();
        for (int k = 0; k < preset.length; k++) {
            while (byPreset.size() <= preset[k]) {
                byPreset.add(List.of(new ArrayList<>(), new ArrayList<>()));
            }
            byPreset.get(preset[k]).get(container[k]).add(new CharacterRow.Slot(slot[k], item[k], amount[k], noted[k], false));
        }
        List<CharacterRow.Preset> out = new ArrayList<>();
        for (int k = 0; k < Math.max(Player.BANK_PRESETS, byPreset.size()); k++) {
            out.add(k < byPreset.size() ? new CharacterRow.Preset(byPreset.get(k).get(0), byPreset.get(k).get(1)) : CharacterRow.Preset.EMPTY);
        }
        return out;
    }

    /** A container's slots from its columns, each at its place; a place holding {@link #EMPTY} is no slot. */
    private static List<CharacterRow.Slot> slots(int[] item, int[] amount, boolean[] noted, boolean[] worn) {
        List<CharacterRow.Slot> out = new ArrayList<>(item.length);
        for (int k = 0; k < item.length; k++) {
            if (item[k] != EMPTY) {
                out.add(new CharacterRow.Slot(k, item[k], amount[k], noted[k], worn[k]));
            }
        }
        return out;
    }

    /**
     * The item of an inventory or bank place no slot holds. A character's rows keep each slot's number, so an item
     * taken out of a character offline leaves its place empty, as upstream's rows do: its removals delete the one row
     * and leave the others' slots (MySqlGameDatabase.java:2117-2128, :2184-2195). The next save writes them packed.
     */
    static final int EMPTY = -1;

    /** The places a container's columns need for {@code slots}, each at its own number, which must rise. */
    static int places(List<CharacterRow.Slot> slots) {
        int last = -1;
        for (CharacterRow.Slot s : slots) {
            if (s.slot() <= last) {
                throw new IllegalArgumentException("slot " + s.slot() + " after slot " + last);
            }
            last = s.slot();
        }
        return last + 1;
    }

    private static Map<Integer, Integer> pairs(int[] keys, int[] values) {
        Map<Integer, Integer> out = new LinkedHashMap<>();
        for (int k = 0; k < keys.length; k++) {
            out.put(keys[k], values[k]);
        }
        return out;
    }

    /** The cache's types: 0 Integer, 1 String, 2 Boolean, 3 Long. */
    public static Object value(int type, String v) {
        return switch (type) {
            case 0 -> Integer.valueOf(v);
            case 2 -> Boolean.valueOf(v);
            case 3 -> Long.valueOf(v);
            default -> v;
        };
    }

    public static int type(Object v) {
        return switch (v) {
            case Integer i -> 0;
            case Boolean b -> 2;
            case Long l -> 3;
            default -> 1;
        };
    }

    // ---- arrays out of a result ----

    private static Object[] array(ResultSet rs, int column) throws SQLException {
        Array a = rs.getArray(column);
        if (a == null) {
            return null;
        }
        try {
            return (Object[]) a.getArray();
        } finally {
            a.free();
        }
    }

    static int[] ints(ResultSet rs, int column) throws SQLException {
        Object[] v = array(rs, column);
        if (v == null) {
            return new int[0];
        }
        int[] out = new int[v.length];
        for (int k = 0; k < v.length; k++) {
            out[k] = ((Number) v[k]).intValue();
        }
        return out;
    }

    static short[] shorts(ResultSet rs, int column) throws SQLException {
        Object[] v = array(rs, column);
        if (v == null) {
            return new short[0];
        }
        short[] out = new short[v.length];
        for (int k = 0; k < v.length; k++) {
            out[k] = ((Number) v[k]).shortValue();
        }
        return out;
    }

    static long[] longs(ResultSet rs, int column) throws SQLException {
        long[] v = longsOrNull(rs, column);
        return v == null ? new long[0] : v;
    }

    private static long[] longsOrNull(ResultSet rs, int column) throws SQLException {
        Object[] v = array(rs, column);
        if (v == null) {
            return null;
        }
        long[] out = new long[v.length];
        for (int k = 0; k < v.length; k++) {
            out[k] = ((Number) v[k]).longValue();
        }
        return out;
    }

    static boolean[] bools(ResultSet rs, int column) throws SQLException {
        boolean[] v = boolsOrNull(rs, column);
        return v == null ? new boolean[0] : v;
    }

    private static boolean[] boolsOrNull(ResultSet rs, int column) throws SQLException {
        Object[] v = array(rs, column);
        if (v == null) {
            return null;
        }
        boolean[] out = new boolean[v.length];
        for (int k = 0; k < v.length; k++) {
            out[k] = (Boolean) v[k];
        }
        return out;
    }

    static String[] strings(ResultSet rs, int column) throws SQLException {
        Object[] v = array(rs, column);
        if (v == null) {
            return new String[0];
        }
        String[] out = new String[v.length];
        for (int k = 0; k < v.length; k++) {
            out[k] = (String) v[k];
        }
        return out;
    }

    // ---- a character made ----

    /**
     * Inserts the character {@code row} of the account in the realm, its bank row with it, and returns its id. The
     * account's friends and ignores are the account's, written apart ({@link Batch#socials}).
     */
    public static long insert(Connection c, long account, short realm, CharacterRow row, long holder, CacheKeys keys)
            throws SQLException {
        Map<String, Object> cache = characterCache(row.cache());
        keys.add(cache.keySet());
        long id;
        try (PreparedStatement p = c.prepareStatement("INSERT INTO characters (account_id, realm, holder,"
                + " last_login_ws, last_ip, hair_colour, top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male,"
                + " block_chat, block_private, block_trade, block_duel, camera_auto, one_mouse, sound_off, iron_mode, iron_restriction,"
                + " iron_hc_death, exp_capped, cache_key, cache_type, cache_value, quest_id, quest_stage, kill_npc, kill_count, eq_slot,"
                + " eq_item, eq_amount, eq_noted, eq_worn, inv_item, inv_amount, inv_noted, inv_worn, skill_cur, skill_max, skill_xp,"
                + " quest_points, pk_kills, pk_deaths, npc_kills, combat_style, fatigue, x, y) VALUES ("
                + "?, ".repeat(49) + "?)"
                + " RETURNING id")) {
            int i = 1;
            p.setLong(i++, account);
            p.setShort(i++, realm);
            p.setLong(i++, holder);
            p.setLong(i++, row.lastLogin());
            p.setString(i++, row.lastIp());
            CharacterRow.Appearance a = row.appearance();
            p.setInt(i++, a.hairColour());
            p.setInt(i++, a.topColour());
            p.setInt(i++, a.trouserColour());
            p.setInt(i++, a.skinColour());
            p.setInt(i++, a.headSprite());
            p.setInt(i++, a.bodySprite());
            p.setBoolean(i++, a.male());
            CharacterRow.Settings s = row.settings() == null ? CharacterRow.Settings.DEFAULT : row.settings();
            p.setInt(i++, s.blockChat());
            p.setInt(i++, s.blockPrivate());
            p.setInt(i++, s.blockTrade());
            p.setInt(i++, s.blockDuel());
            p.setBoolean(i++, s.cameraAuto());
            p.setBoolean(i++, s.oneMouse());
            p.setBoolean(i++, s.soundOff());
            CharacterRow.IronMan m = row.ironMan();
            setIntOrNull(p, i++, m == null ? null : m.mode());
            setIntOrNull(p, i++, m == null ? null : m.restriction());
            setIntOrNull(p, i++, m == null ? null : m.hcDeath());
            setLongsOrNull(p, i++, expCaps(row.expCaps()));
            Encoded e = new Encoded(row, cache, keys);
            i = e.bindArrays(c, p, i);
            p.setInt(i++, row.questPoints());
            p.setInt(i++, row.counts().pkKills());
            p.setInt(i++, row.counts().pkDeaths());
            p.setInt(i++, row.counts().npcKills());
            p.setInt(i++, row.combatStyle());
            p.setInt(i++, row.fatigue());
            p.setInt(i++, row.x());
            p.setInt(i, row.y());
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                id = rs.getLong(1);
            }
        }
        try (PreparedStatement p = c.prepareStatement("INSERT INTO character_banks (character_id, item, amount, noted, worn)"
                + " VALUES (?, ?, ?, ?, ?)")) {
            p.setLong(1, id);
            bindBank(p, 2, row.bank());
            p.executeUpdate();
        }
        // The four stored privacy settings are the account's: its first character's are its, a character made in another
        // realm takes them. A deliberate deviation (design §2, D-socials-every-realm).
        try (PreparedStatement p = c.prepareStatement("UPDATE accounts SET block_chat = ?, block_private = ?, block_trade = ?,"
                + " block_duel = ? WHERE id = ? AND NOT EXISTS (SELECT 1 FROM characters WHERE account_id = ? AND id <> ?)")) {
            CharacterRow.Settings s = row.settings();
            p.setInt(1, s.blockChat());
            p.setInt(2, s.blockPrivate());
            p.setInt(3, s.blockTrade());
            p.setInt(4, s.blockDuel());
            p.setLong(5, account);
            p.setLong(6, account);
            p.setLong(7, id);
            p.executeUpdate();
        }
        if (row.presets() != null) {
            Batch b = new Batch(keys);
            b.presets(id, null, row.presets());
            b.flushDependents(c, Set.of());
        }
        return id;
    }

    private static void setIntOrNull(PreparedStatement p, int i, Integer v) throws SQLException {
        if (v == null) {
            p.setNull(i, Types.INTEGER);
        } else {
            p.setInt(i, v);
        }
    }

    private static void setLongsOrNull(PreparedStatement p, int i, long[] v) throws SQLException {
        if (v == null) {
            p.setNull(i, Types.ARRAY);
        } else {
            p.setObject(i, v);
        }
    }

    /** The stamps of {@code caps} as a column holds them: null when no skill has one. */
    private static long[] expCaps(long[] caps) {
        if (caps == null) {
            return null;
        }
        for (long cap : caps) {
            if (cap != 0) {
                return caps;
            }
        }
        return null;
    }

    /**
     * {@code cache} without a key named as a user flag ({@link fastrsc.server.persist.CharacterStore.Flag#NAMES}), which
     * the user's row holds for every realm and only an account change writes ({@link AccountRows#change}), where
     * upstream's save writes the mutes with the player's cache (PlayerService.java:431-441):
     * a deliberate deviation (design §2, D-account-state).
     */
    static Map<String, Object> characterCache(Map<String, Object> cache) {
        Map<String, Object> out = new TreeMap<>(cache);
        out.keySet().removeAll(fastrsc.server.persist.CharacterStore.Flag.NAMES);
        return out;
    }

    /** The bank's four columns from {@code at}: worn null where no slot is. */
    private static void bindBank(PreparedStatement p, int at, List<CharacterRow.Slot> bank) throws SQLException {
        int places = places(bank);
        int[] item = new int[places];
        java.util.Arrays.fill(item, EMPTY);
        int[] amount = new int[places];
        boolean[] noted = new boolean[places];
        boolean[] worn = new boolean[places];
        boolean anyWorn = false;
        for (CharacterRow.Slot s : bank) {
            item[s.slot()] = s.id();
            amount[s.slot()] = s.amount();
            noted[s.slot()] = s.noted();
            worn[s.slot()] = s.wielded();
            anyWorn |= s.wielded();
        }
        p.setObject(at, item);
        p.setObject(at + 1, amount);
        p.setObject(at + 2, noted);
        if (anyWorn) {
            p.setObject(at + 3, worn);
        } else {
            p.setNull(at + 3, Types.ARRAY);
        }
    }

    /** A character's arrays as the columns hold them, in the characters table's order from {@code cache_key}. */
    private static final class Encoded {
        final short[] cacheKey;
        final short[] cacheType;
        final String[] cacheValue;
        final int[] questId;
        final int[] questStage;
        final int[] killNpc;
        final int[] killCount;
        final int[] eqSlot;
        final int[] eqItem;
        final int[] eqAmount;
        final boolean[] eqNoted;
        final boolean[] eqWorn;
        final int[] invItem;
        final int[] invAmount;
        final boolean[] invNoted;
        final boolean[] invWorn;
        final int[] skillCur;
        final int[] skillMax;
        final long[] skillXp;

        Encoded(CharacterRow r, Map<String, Object> cache, CacheKeys keys) {
            cacheKey = new short[cache.size()];
            cacheType = new short[cache.size()];
            cacheValue = new String[cache.size()];
            int k = 0;
            for (Map.Entry<String, Object> e : cache.entrySet()) {
                cacheKey[k] = keys.id(e.getKey());
                cacheType[k] = (short) type(e.getValue());
                cacheValue[k] = String.valueOf(e.getValue());
                k++;
            }
            questId = new int[r.quests().size()];
            questStage = new int[r.quests().size()];
            k = 0;
            for (Map.Entry<Integer, Integer> e : r.quests().entrySet()) {
                questId[k] = e.getKey();
                questStage[k++] = e.getValue();
            }
            killNpc = new int[r.kills().size()];
            killCount = new int[r.kills().size()];
            k = 0;
            for (Map.Entry<Integer, Integer> e : r.kills().entrySet()) {
                killNpc[k] = e.getKey();
                killCount[k++] = e.getValue();
            }
            List<CharacterRow.Slot> eq = r.equipment();
            eqSlot = new int[eq.size()];
            eqItem = new int[eq.size()];
            eqAmount = new int[eq.size()];
            eqNoted = new boolean[eq.size()];
            boolean[] worn = new boolean[eq.size()];
            boolean allWorn = true;
            for (k = 0; k < eq.size(); k++) {
                CharacterRow.Slot s = eq.get(k);
                eqSlot[k] = s.slot();
                eqItem[k] = s.id();
                eqAmount[k] = s.amount();
                eqNoted[k] = s.noted();
                worn[k] = s.wielded();
                allWorn &= s.wielded();
            }
            eqWorn = allWorn ? null : worn;
            List<CharacterRow.Slot> inv = r.inventory();
            int places = places(inv);
            invItem = new int[places];
            java.util.Arrays.fill(invItem, EMPTY);
            invAmount = new int[places];
            invNoted = new boolean[places];
            invWorn = new boolean[places];
            for (CharacterRow.Slot s : inv) {
                invItem[s.slot()] = s.id();
                invAmount[s.slot()] = s.amount();
                invNoted[s.slot()] = s.noted();
                invWorn[s.slot()] = s.wielded();
            }
            skillCur = r.level().clone();
            skillMax = r.maxLevel().clone();
            skillXp = r.xp().clone();
        }

        /** Every array from {@code cache_key} to {@code skill_xp}, bound from {@code i}; the next index. */
        int bindArrays(Connection c, PreparedStatement p, int i) throws SQLException {
            p.setObject(i++, cacheKey);
            p.setObject(i++, cacheType);
            p.setArray(i++, c.createArrayOf("text", cacheValue));
            p.setObject(i++, questId);
            p.setObject(i++, questStage);
            p.setObject(i++, killNpc);
            p.setObject(i++, killCount);
            p.setObject(i++, eqSlot);
            p.setObject(i++, eqItem);
            p.setObject(i++, eqAmount);
            p.setObject(i++, eqNoted);
            if (eqWorn == null) {
                p.setNull(i++, Types.ARRAY);
            } else {
                p.setObject(i++, eqWorn);
            }
            p.setObject(i++, invItem);
            p.setObject(i++, invAmount);
            p.setObject(i++, invNoted);
            p.setObject(i++, invWorn);
            p.setObject(i++, skillCur);
            p.setObject(i++, skillMax);
            p.setObject(i++, skillXp);
            return i;
        }
    }

    // ---- a save: only what differs from the image ----

    /**
     * The writes of any number of characters' saves, gathered: the characters' updates in one batch, then each kind of
     * dependent row in one batch. Each character's update writes where its holder and save sequence are the image's
     * (docs/schema.md §2.3); its dependents are written only once that update has.
     */
    static final class Batch {
        private final CacheKeys keys;
        private final List<Object[]> characters = new ArrayList<>();
        private final List<Long> characterIds = new ArrayList<>();
        private final List<Object[]> banks = new ArrayList<>();
        private final List<Long> bankIds = new ArrayList<>();
        private final List<Object[]> presets = new ArrayList<>();
        private final List<Object[]> presetsGone = new ArrayList<>();
        private final List<Object[]> presetsAllGone = new ArrayList<>();
        private final List<Object[]> friends = new ArrayList<>();
        private final List<Object[]> friendsNew = new ArrayList<>();
        private final List<Object[]> friendsGone = new ArrayList<>();
        private final List<Object[]> ignoresGone = new ArrayList<>();
        private final List<Object[]> ignoresKept = new ArrayList<>();
        private final List<Object[]> ignoresPlaced = new ArrayList<>();
        private final List<Object[]> privacy = new ArrayList<>();
        /** The character each dependent row is of, so a character whose update wrote nothing has none written. */
        private final List<Long> presetsOf = new ArrayList<>();
        private final List<Long> presetsGoneOf = new ArrayList<>();
        private final List<Long> presetsAllGoneOf = new ArrayList<>();
        private final List<Long> friendsOf = new ArrayList<>();
        private final List<Long> friendsNewOf = new ArrayList<>();
        private final List<Long> friendsGoneOf = new ArrayList<>();
        private final List<Long> ignoresGoneOf = new ArrayList<>();
        private final List<Long> ignoresKeptOf = new ArrayList<>();
        private final List<Long> ignoresPlacedOf = new ArrayList<>();
        private final List<Long> privacyOf = new ArrayList<>();
        private final List<Ordered> ordered = new ArrayList<>();

        /** A save's socials where the bus orders them: written whole over the account's stored ones of an earlier place. */
        private record Ordered(long of, long account, long at, int[] privacy, String delayed, List<CharacterRow.Friend> friends,
                List<CharacterRow.Ignore> ignores) {}

        Batch(CacheKeys keys) {
            this.keys = keys;
        }

        /** The cache keys {@code next}'s rows name, which must be in the dictionary before the rows are written. */
        static Set<String> keysOf(CharacterRow next) {
            return characterCache(next.cache()).keySet();
        }

        /**
         * The save of the character {@code next.id()} of {@code account}, against {@code before} as stored at save
         * sequence {@code seq} under the holder {@code epoch}; with {@code release} its holder set to 0.
         */
        void add(long account, long epoch, long seq, boolean release, CharacterRow before, CharacterRow next) {
            long id = next.id();
            Map<String, Object> cacheBefore = characterCache(before.cache());
            Map<String, Object> cacheNext = characterCache(next.cache());
            Encoded e = new Encoded(next, cacheNext, keys);
            boolean cache = !sameCache(cacheBefore, cacheNext);
            boolean quests = !new ArrayList<>(before.quests().entrySet()).equals(new ArrayList<>(next.quests().entrySet()));
            boolean kills = !new ArrayList<>(before.kills().entrySet()).equals(new ArrayList<>(next.kills().entrySet()));
            boolean equipment = !before.equipment().equals(next.equipment());
            boolean inventory = !before.inventory().equals(next.inventory());
            boolean skills = !Arrays.equals(before.level(), next.level()) || !Arrays.equals(before.maxLevel(), next.maxLevel())
                    || !Arrays.equals(before.xp(), next.xp());
            boolean caps = next.expCaps() != null && !Arrays.equals(before.expCaps(), next.expCaps());
            CharacterRow.Appearance a = next.appearance();
            CharacterRow.Settings s = next.settings();
            CharacterRow.IronMan m = next.ironMan();
            characters.add(new Object[] {release, next.lastLogin(), next.lastIp(), a.hairColour(), a.topColour(), a.trouserColour(),
                    a.skinColour(), a.headSprite(), a.bodySprite(), a.male(), s.blockChat(), s.blockPrivate(), s.blockTrade(),
                    s.blockDuel(), s.cameraAuto(), s.oneMouse(), s.soundOff(), m == null ? null : m.mode(),
                    m == null ? null : m.restriction(), m == null ? null : m.hcDeath(), caps, caps ? expCaps(next.expCaps()) : null,
                    cache, cache ? e.cacheKey : null, cache ? e.cacheType : null, cache ? e.cacheValue : null, quests,
                    quests ? e.questId : null, quests ? e.questStage : null, kills, kills ? e.killNpc : null, kills ? e.killCount : null,
                    equipment, equipment ? e.eqSlot : null, equipment ? e.eqItem : null, equipment ? e.eqAmount : null,
                    equipment ? e.eqNoted : null, equipment ? e.eqWorn : null, inventory, inventory ? e.invItem : null,
                    inventory ? e.invAmount : null, inventory ? e.invNoted : null, inventory ? e.invWorn : null, skills,
                    skills ? e.skillCur : null, skills ? e.skillMax : null, skills ? e.skillXp : null, next.questPoints(),
                    next.counts().pkKills(), next.counts().pkDeaths(), next.counts().npcKills(), next.combatStyle(), next.fatigue(),
                    next.x(), next.y(), id, epoch, seq});
            characterIds.add(id);
            if (!before.bank().equals(next.bank())) {
                banks.add(new Object[] {next.bank(), id});
                bankIds.add(id);
            }
            if (next.presets() != null) {
                presets(id, before.presets(), next.presets());
            }
            switch (next.socials()) {
                case fastrsc.server.persist.SocialsAt.Kept _ -> {
                    return;
                }
                case fastrsc.server.persist.SocialsAt.At(long at) -> {
                    String delayed = next.cache().get(fastrsc.server.persist.Socials.DELAYED_IGNORES_KEPT) instanceof String kept
                            ? kept : "";
                    ordered.add(new Ordered(id, account, at, new int[] {s.blockChat(), s.blockPrivate(), s.blockTrade(), s.blockDuel()},
                            delayed, List.copyOf(next.friends()), List.copyOf(next.ignores())));
                    return;
                }
                case fastrsc.server.persist.SocialsAt.Unordered _ -> {}
            }
            socials(id, account, before.friends(), next.friends(), before.ignores(), next.ignores());
            if (s.blockChat() != before.settings().blockChat() || s.blockPrivate() != before.settings().blockPrivate()
                    || s.blockTrade() != before.settings().blockTrade() || s.blockDuel() != before.settings().blockDuel()) {
                privacy.add(new Object[] {s.blockChat(), s.blockPrivate(), s.blockTrade(), s.blockDuel(), account});
                privacyOf.add(id);
            }
        }

        private static boolean sameCache(Map<String, Object> a, Map<String, Object> b) {
            if (!a.keySet().equals(b.keySet())) {
                return false;
            }
            for (Map.Entry<String, Object> e : b.entrySet()) {
                Object was = a.get(e.getKey());
                if (type(was) != type(e.getValue()) || !String.valueOf(was).equals(String.valueOf(e.getValue()))) {
                    return false;
                }
            }
            return true;
        }

        /** Each preset that differs from {@code before}'s, written whole or deleted when empty; every one when unknown. */
        void presets(long id, List<CharacterRow.Preset> before, List<CharacterRow.Preset> next) {
            if (before == null) {
                presetsAllGone.add(new Object[] {id});
                presetsAllGoneOf.add(id);
            }
            for (int k = 0; k < next.size(); k++) {
                CharacterRow.Preset n = next.get(k);
                CharacterRow.Preset b = before == null || k >= before.size() ? CharacterRow.Preset.EMPTY : before.get(k);
                if (before != null && n.equals(b)) {
                    continue;
                }
                if (n.inventory().isEmpty() && n.equipment().isEmpty()) {
                    if (before != null) {
                        presetsGone.add(new Object[] {id, (short) k});
                        presetsGoneOf.add(id);
                    }
                    continue;
                }
                presets.add(new Object[] {id, (short) k, n});
                presetsOf.add(id);
            }
            if (before != null) {
                for (int k = next.size(); k < before.size(); k++) {
                    presetsGone.add(new Object[] {id, (short) k});
                    presetsGoneOf.add(id);
                }
            }
        }

        /**
         * The friend and ignore entries that differ by position or content: a friend, keyed by the other's hash, new to
         * the list is inserted, one gone deleted, one kept but moved or changed updated where it still stands, so an
         * entry a rename elsewhere moved to another hash is not put back; the ignores as {@link #ignoreEntries} writes
         * them.
         */
        void socials(long id, long account, List<CharacterRow.Friend> beforeFriends, List<CharacterRow.Friend> nextFriends,
                List<CharacterRow.Ignore> beforeIgnores, List<CharacterRow.Ignore> nextIgnores) {
            Map<Long, Integer> was = new LinkedHashMap<>();
            Map<Long, CharacterRow.Friend> wasFriend = new LinkedHashMap<>();
            for (int k = 0; k < beforeFriends.size(); k++) {
                was.putIfAbsent(beforeFriends.get(k).hash(), k);
                wasFriend.putIfAbsent(beforeFriends.get(k).hash(), beforeFriends.get(k));
            }
            Set<Long> seen = new HashSet<>();
            int ord = 0;
            for (CharacterRow.Friend f : nextFriends) {
                if (!seen.add(f.hash())) {
                    continue;
                }
                String former = f.formerName() == null ? "" : f.formerName();
                Integer at = was.remove(f.hash());
                if (at == null) {
                    friendsNew.add(new Object[] {account, f.hash(), ord, f.name(), former});
                    friendsNewOf.add(id);
                } else if (at != ord || !f.equals(wasFriend.get(f.hash()))) {
                    friends.add(new Object[] {ord, f.name(), former, account, f.hash()});
                    friendsOf.add(id);
                }
                ord++;
            }
            for (long hash : was.keySet()) {
                friendsGone.add(new Object[] {account, hash});
                friendsGoneOf.add(id);
            }
            ignoreEntries(id, account, beforeIgnores, nextIgnores);
        }

        /**
         * The ignore entries that differ, each keyed by the other's hash and which of the list's entries of that hash
         * it is. The entries the list kept, matched in order, are not written but for a key or former hash that
         * changed, so an entry a rename elsewhere moved to another hash keeps its place and is never put back. An entry
         * gone is deleted. An entry added goes after every other; one whose key is already stored is the entry a rename
         * moved under its hash, which a lister following the rename has moved to its list's end
         * (UsernameChange.java:64-70), and is moved there rather than added twice. A kept entry after an added one,
         * which no change to a player's list makes, goes after it in turn, so the stored order is the list's.
         */
        void ignoreEntries(long id, long account, List<CharacterRow.Ignore> before, List<CharacterRow.Ignore> next) {
            if (before.equals(next)) {
                return;
            }
            int[] beforeNth = nths(before);
            int[] nextNth = nths(next);
            int[] keptFrom = new int[next.size()];
            boolean[] kept = new boolean[before.size()];
            int from = 0;
            for (int j = 0; j < next.size(); j++) {
                keptFrom[j] = -1;
                for (int i = from; i < before.size(); i++) {
                    if (before.get(i).hash() == next.get(j).hash()) {
                        keptFrom[j] = i;
                        kept[i] = true;
                        from = i + 1;
                        break;
                    }
                }
            }
            for (int i = 0; i < before.size(); i++) {
                if (!kept[i]) {
                    ignoresGone.add(new Object[] {account, before.get(i).hash(), (short) beforeNth[i]});
                    ignoresGoneOf.add(id);
                }
            }
            // A kept entry is never written back from memory, so a list that names a renamed player twice loads the new name twice, where upstream's save writes back the old name memory kept: a deliberate deviation (design §2, D-ignores-by-entry).
            // A kept entry's nth only falls, and they are written in the list's order, so each one's new key is free.
            for (int j = 0; j < next.size(); j++) {
                CharacterRow.Ignore g = next.get(j);
                int i = keptFrom[j];
                if (i >= 0 && (beforeNth[i] != nextNth[j] || g.formerHash() != before.get(i).formerHash())) {
                    ignoresKept.add(new Object[] {(short) nextNth[j], g.formerHash(), account, g.hash(), (short) beforeNth[i]});
                    ignoresKeptOf.add(id);
                }
            }
            boolean placing = false;
            for (int j = 0; j < next.size(); j++) {
                CharacterRow.Ignore g = next.get(j);
                boolean added = keptFrom[j] < 0;
                placing |= added;
                if (placing) {
                    short nth = (short) nextNth[j];
                    ignoresPlaced.add(new Object[] {account, g.formerHash(), account, g.hash(), nth, account, g.hash(), nth, g.formerHash(),
                            added});
                    ignoresPlacedOf.add(id);
                }
            }
        }

        /** Which of the list's entries of its hash each entry is, from 0. */
        private static int[] nths(List<CharacterRow.Ignore> list) {
            int[] out = new int[list.size()];
            Map<Long, Integer> seen = new HashMap<>();
            for (int k = 0; k < list.size(); k++) {
                out[k] = seen.merge(list.get(k).hash(), 1, Integer::sum) - 1;
            }
            return out;
        }

        /** Whether any character's update was added. */
        boolean any() {
            return !characters.isEmpty();
        }

        /**
         * The characters' updates, in one batch: each character's id whose update wrote nothing, its holder or its save
         * sequence not the image's.
         */
        Set<Long> flushCharacters(Connection c) throws SQLException {
            Set<Long> missed = new HashSet<>();
            if (characters.isEmpty()) {
                return missed;
            }
            try (PreparedStatement p = c.prepareStatement("UPDATE characters SET holder = CASE WHEN ? THEN 0 ELSE holder END,"
                    + " last_login_ws = ?, last_ip = ?, hair_colour = ?, top_colour = ?, trouser_colour = ?, skin_colour = ?,"
                    + " head_sprite = ?, body_sprite = ?, male = ?, block_chat = ?, block_private = ?, block_trade = ?,"
                    + " block_duel = ?, camera_auto = ?, one_mouse = ?, sound_off = ?, iron_mode = coalesce(?, iron_mode),"
                    + " iron_restriction = coalesce(?, iron_restriction), iron_hc_death = coalesce(?, iron_hc_death),"
                    + " exp_capped = CASE WHEN ? THEN ?::bigint[] ELSE exp_capped END,"
                    + " cache_key = CASE WHEN ? THEN ?::smallint[] ELSE cache_key END,"
                    + " cache_type = CASE WHEN ? THEN ?::smallint[] ELSE cache_type END,"
                    + " cache_value = CASE WHEN ? THEN ?::text[] ELSE cache_value END,"
                    + " quest_id = CASE WHEN ? THEN ?::integer[] ELSE quest_id END,"
                    + " quest_stage = CASE WHEN ? THEN ?::integer[] ELSE quest_stage END,"
                    + " kill_npc = CASE WHEN ? THEN ?::integer[] ELSE kill_npc END,"
                    + " kill_count = CASE WHEN ? THEN ?::integer[] ELSE kill_count END,"
                    + " eq_slot = CASE WHEN ? THEN ?::integer[] ELSE eq_slot END,"
                    + " eq_item = CASE WHEN ? THEN ?::integer[] ELSE eq_item END,"
                    + " eq_amount = CASE WHEN ? THEN ?::integer[] ELSE eq_amount END,"
                    + " eq_noted = CASE WHEN ? THEN ?::boolean[] ELSE eq_noted END,"
                    + " eq_worn = CASE WHEN ? THEN ?::boolean[] ELSE eq_worn END,"
                    + " inv_item = CASE WHEN ? THEN ?::integer[] ELSE inv_item END,"
                    + " inv_amount = CASE WHEN ? THEN ?::integer[] ELSE inv_amount END,"
                    + " inv_noted = CASE WHEN ? THEN ?::boolean[] ELSE inv_noted END,"
                    + " inv_worn = CASE WHEN ? THEN ?::boolean[] ELSE inv_worn END,"
                    + " skill_cur = CASE WHEN ? THEN ?::integer[] ELSE skill_cur END,"
                    + " skill_max = CASE WHEN ? THEN ?::integer[] ELSE skill_max END,"
                    + " skill_xp = CASE WHEN ? THEN ?::bigint[] ELSE skill_xp END,"
                    + " quest_points = ?, pk_kills = ?, pk_deaths = ?, npc_kills = ?, combat_style = ?, fatigue = ?, x = ?, y = ?,"
                    + " save_seq = save_seq + 1, saved_at = now() WHERE id = ? AND holder = ? AND save_seq = ?")) {
                for (Object[] r : characters) {
                    int i = 1;
                    int k = 0;
                    p.setBoolean(i++, (Boolean) r[k++]);
                    p.setLong(i++, (Long) r[k++]);
                    p.setString(i++, (String) r[k++]);
                    for (int n = 0; n < 6; n++) {
                        p.setInt(i++, (Integer) r[k++]);
                    }
                    p.setBoolean(i++, (Boolean) r[k++]);
                    for (int n = 0; n < 4; n++) {
                        p.setInt(i++, (Integer) r[k++]);
                    }
                    for (int n = 0; n < 3; n++) {
                        p.setBoolean(i++, (Boolean) r[k++]);
                    }
                    for (int n = 0; n < 3; n++) {
                        setIntOrNull(p, i++, (Integer) r[k++]);
                    }
                    boolean caps = (Boolean) r[k++];
                    p.setBoolean(i++, caps);
                    setLongsOrNull(p, i++, (long[]) r[k++]);
                    i = group(c, p, i, r, k, 3);
                    k += 4;
                    i = group(c, p, i, r, k, 2);
                    k += 3;
                    i = group(c, p, i, r, k, 2);
                    k += 3;
                    i = group(c, p, i, r, k, 5);
                    k += 6;
                    i = group(c, p, i, r, k, 4);
                    k += 5;
                    i = group(c, p, i, r, k, 3);
                    k += 4;
                    for (int n = 0; n < 8; n++) {
                        p.setInt(i++, (Integer) r[k++]);
                    }
                    p.setLong(i++, (Long) r[k++]);
                    p.setLong(i++, (Long) r[k++]);
                    p.setLong(i, (Long) r[k]);
                    p.addBatch();
                }
                int[] counts = p.executeBatch();
                for (int n = 0; n < counts.length; n++) {
                    if (counts[n] == 0) {
                        missed.add(characterIds.get(n));
                    }
                }
            }
            return missed;
        }

        /** A group of {@code columns} arrays at {@code r[k]}: its changed flag, then each column's flag and value. */
        private static int group(Connection c, PreparedStatement p, int i, Object[] r, int k, int columns) throws SQLException {
            boolean changed = (Boolean) r[k];
            for (int n = 1; n <= columns; n++) {
                p.setBoolean(i++, changed);
                Object v = r[k + n];
                if (v instanceof String[] strings) {
                    p.setArray(i++, c.createArrayOf("text", strings));
                } else if (v == null) {
                    p.setNull(i++, Types.ARRAY);
                } else {
                    p.setObject(i++, v);
                }
            }
            return i;
        }

        /** Every dependent row of the characters not in {@code skip}, each kind in one batch. */
        void flushDependents(Connection c, Set<Long> skip) throws SQLException {
            if (!banks.isEmpty()) {
                try (PreparedStatement p = c.prepareStatement(
                        "UPDATE character_banks SET item = ?, amount = ?, noted = ?, worn = ? WHERE character_id = ?")) {
                    int n = 0;
                    for (int k = 0; k < banks.size(); k++) {
                        if (skip.contains(bankIds.get(k))) {
                            continue;
                        }
                        @SuppressWarnings("unchecked")
                        List<CharacterRow.Slot> bank = (List<CharacterRow.Slot>) banks.get(k)[0];
                        bindBank(p, 1, bank);
                        p.setLong(5, (Long) banks.get(k)[1]);
                        p.addBatch();
                        n++;
                    }
                    if (n > 0) {
                        p.executeBatch();
                    }
                }
            }
            run(c, "DELETE FROM character_presets WHERE character_id = ?", presetsAllGone, presetsAllGoneOf, skip);
            run(c, "DELETE FROM character_presets WHERE character_id = ? AND preset = ?", presetsGone, presetsGoneOf, skip);
            if (!presets.isEmpty()) {
                try (PreparedStatement p = c.prepareStatement("INSERT INTO character_presets (character_id, preset, inv_slot, inv_item,"
                        + " inv_amount, inv_noted, eq_slot, eq_item, eq_amount, eq_noted) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"
                        + " ON CONFLICT (character_id, preset) DO UPDATE SET inv_slot = EXCLUDED.inv_slot, inv_item = EXCLUDED.inv_item,"
                        + " inv_amount = EXCLUDED.inv_amount, inv_noted = EXCLUDED.inv_noted, eq_slot = EXCLUDED.eq_slot,"
                        + " eq_item = EXCLUDED.eq_item, eq_amount = EXCLUDED.eq_amount, eq_noted = EXCLUDED.eq_noted")) {
                    int n = 0;
                    for (int k = 0; k < presets.size(); k++) {
                        if (skip.contains(presetsOf.get(k))) {
                            continue;
                        }
                        Object[] r = presets.get(k);
                        CharacterRow.Preset preset = (CharacterRow.Preset) r[2];
                        p.setLong(1, (Long) r[0]);
                        p.setShort(2, (Short) r[1]);
                        bindPresetSlots(p, 3, preset.inventory());
                        bindPresetSlots(p, 7, preset.equipment());
                        p.addBatch();
                        n++;
                    }
                    if (n > 0) {
                        p.executeBatch();
                    }
                }
            }
            // The four stored privacy settings are the account's, a deliberate deviation (design §2, D-socials-every-realm).
            run(c, "UPDATE accounts SET block_chat = ?, block_private = ?, block_trade = ?, block_duel = ? WHERE id = ?", privacy,
                    privacyOf, skip);
            flushOrdered(c, skip);
            run(c, "DELETE FROM account_friends WHERE account_id = ? AND hash = ?", friendsGone, friendsGoneOf, skip);
            run(c, "UPDATE account_friends SET ord = ?, name = ?, former_name = ? WHERE account_id = ? AND hash = ?", friends, friendsOf, skip);
            run(c, "INSERT INTO account_friends (account_id, hash, ord, name, former_name) VALUES (?, ?, ?, ?, ?) ON CONFLICT (account_id, hash)"
                    + " DO UPDATE SET ord = EXCLUDED.ord, name = EXCLUDED.name, former_name = EXCLUDED.former_name", friendsNew, friendsNewOf, skip);
            run(c, "DELETE FROM account_ignores WHERE account_id = ? AND hash = ? AND nth = ?", ignoresGone, ignoresGoneOf, skip);
            run(c, "UPDATE account_ignores SET nth = ?, former_hash = ? WHERE account_id = ? AND hash = ? AND nth = ?", ignoresKept,
                    ignoresKeptOf, skip);
            // An entry a statement, in the list's order, each after every entry stored before it: the stored entry of its
            // key moved there, else, for an entry added, inserted there.
            run(c, "WITH e AS (SELECT coalesce(max(ord) + 1, 0) o FROM account_ignores WHERE account_id = ?),"
                    + " m AS (UPDATE account_ignores SET ord = (SELECT o FROM e), former_hash = ? WHERE account_id = ? AND hash = ? AND nth = ?"
                    + " RETURNING 1)"
                    + " INSERT INTO account_ignores (account_id, hash, nth, ord, former_hash) SELECT ?, ?, ?, o, ? FROM e"
                    + " WHERE ? AND NOT EXISTS (SELECT 1 FROM m)", ignoresPlaced, ignoresPlacedOf, skip);
        }

        /**
         * Each account's socials where the bus orders them, written whole where the stored ones are of an earlier place on
         * the bus, and none where they are of the same or a later one, which hold every change these do:
         * a deliberate deviation (design §2, D-socials-every-realm). The accounts are locked in the order of their ids, so
         * two batches of saves never wait on each other's.
         */
        private void flushOrdered(Connection c, Set<Long> skip) throws SQLException {
            List<Ordered> of = new ArrayList<>();
            for (Ordered o : ordered) {
                if (!skip.contains(o.of())) {
                    of.add(o);
                }
            }
            if (of.isEmpty()) {
                return;
            }
            // One write an account, its latest: two would both pass the version test and insert its lists twice.
            of.sort(java.util.Comparator.comparingLong(Ordered::account).thenComparing(java.util.Comparator.comparingLong(Ordered::at).reversed()));
            for (int i = of.size() - 1; i > 0; i--) {
                if (of.get(i).account() == of.get(i - 1).account()) {
                    of.remove(i);
                }
            }
            int[] counts;
            try (PreparedStatement p = c.prepareStatement("UPDATE accounts SET socials_version = ?, block_chat = ?, block_private = ?,"
                    + " block_trade = ?, block_duel = ?, delayed_ignores = ? WHERE id = ? AND socials_version < ?")) {
                for (Ordered o : of) {
                    p.setLong(1, o.at());
                    p.setInt(2, o.privacy()[0]);
                    p.setInt(3, o.privacy()[1]);
                    p.setInt(4, o.privacy()[2]);
                    p.setInt(5, o.privacy()[3]);
                    p.setString(6, o.delayed());
                    p.setLong(7, o.account());
                    p.setLong(8, o.at());
                    p.addBatch();
                }
                counts = p.executeBatch();
            }
            List<Ordered> won = new ArrayList<>();
            for (int k = 0; k < of.size(); k++) {
                if (counts[k] > 0) {
                    won.add(of.get(k));
                }
            }
            if (won.isEmpty()) {
                return;
            }
            for (String table : new String[] {"account_friends", "account_ignores"}) {
                try (PreparedStatement p = c.prepareStatement("DELETE FROM " + table + " WHERE account_id = ?")) {
                    for (Ordered o : won) {
                        p.setLong(1, o.account());
                        p.addBatch();
                    }
                    p.executeBatch();
                }
            }
            try (PreparedStatement f = c.prepareStatement("INSERT INTO account_friends (account_id, hash, ord, name, former_name)"
                    + " VALUES (?, ?, ?, ?, ?)");
                    PreparedStatement g = c.prepareStatement("INSERT INTO account_ignores (account_id, hash, nth, ord, former_hash)"
                            + " VALUES (?, ?, ?, ?, ?)")) {
                int friendRows = 0;
                int ignoreRows = 0;
                for (Ordered o : won) {
                    for (int ord = 0; ord < o.friends().size(); ord++) {
                        CharacterRow.Friend x = o.friends().get(ord);
                        f.setLong(1, o.account());
                        f.setLong(2, x.hash());
                        f.setInt(3, ord);
                        f.setString(4, x.name());
                        f.setString(5, x.formerName() == null ? "" : x.formerName());
                        f.addBatch();
                        friendRows++;
                    }
                    int[] nth = nths(o.ignores());
                    for (int ord = 0; ord < o.ignores().size(); ord++) {
                        CharacterRow.Ignore x = o.ignores().get(ord);
                        g.setLong(1, o.account());
                        g.setLong(2, x.hash());
                        g.setShort(3, (short) nth[ord]);
                        g.setInt(4, ord);
                        g.setLong(5, x.formerHash());
                        g.addBatch();
                        ignoreRows++;
                    }
                }
                if (friendRows > 0) {
                    f.executeBatch();
                }
                if (ignoreRows > 0) {
                    g.executeBatch();
                }
            }
        }

        private static void bindPresetSlots(PreparedStatement p, int at, List<CharacterRow.Slot> slots) throws SQLException {
            int[] slot = new int[slots.size()];
            int[] item = new int[slots.size()];
            int[] amount = new int[slots.size()];
            boolean[] noted = new boolean[slots.size()];
            for (int k = 0; k < slots.size(); k++) {
                CharacterRow.Slot s = slots.get(k);
                slot[k] = s.slot();
                item[k] = s.id();
                amount[k] = s.amount();
                noted[k] = s.noted();
            }
            p.setObject(at, slot);
            p.setObject(at + 1, item);
            p.setObject(at + 2, amount);
            p.setObject(at + 3, noted);
        }

        private static void run(Connection c, String sql, List<Object[]> rows, List<Long> of, Set<Long> skip) throws SQLException {
            if (rows.isEmpty()) {
                return;
            }
            try (PreparedStatement p = c.prepareStatement(sql)) {
                int n = 0;
                for (int k = 0; k < rows.size(); k++) {
                    if (skip.contains(of.get(k))) {
                        continue;
                    }
                    Object[] r = rows.get(k);
                    for (int i = 0; i < r.length; i++) {
                        p.setObject(i + 1, r[i]);
                    }
                    p.addBatch();
                    n++;
                }
                if (n > 0) {
                    p.executeBatch();
                }
            }
        }
    }

}
