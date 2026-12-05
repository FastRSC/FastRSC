package fastrsc.backbone.importer;

import java.math.BigInteger;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.ResultSetMetaData;
import java.sql.SQLDataException;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Properties;
import java.util.Set;
import java.util.TreeMap;

/**
 * A reader of upstream's schema in one of its databases, MySQL or SQLite (database/mysql/core.sql, database/sqlite/
 * core.sqlite at {@code 273e630b6}), with whichever patches and add-on tables it has: a table or column a database lacks
 * reads as absent, as on a server that never ran that patch or add-on. Read only.
 *
 * <p>Values read as upstream's server reads them (MySqlGameDatabase.java:555-597, :667-890): a NULL number is 0, as
 * {@code getInt} has it, and a flag is set only by 1. A value upstream's {@code getInt} could not hold, or one that does
 * not parse, makes the account {@link Unreadable}; a failure of the database itself is an {@code SQLException}.
 */
public final class UpstreamSchema implements AutoCloseable {

    /** An account whose rows the reader cannot make sense of: refused alone, the rest of the import going on. */
    public static final class Unreadable extends RuntimeException {
        Unreadable(String message, Throwable cause) {
            super(message, cause, false, false);
        }
    }

    /** The durability every item upstream makes holds (ItemStatus.java:15, Item.java:66). */
    static final int DURABILITY_MADE = 100;

    private final Connection c;
    private final String prefix;
    /** Each table's columns, lower-cased; an absent table maps to null. */
    private final Map<String, Set<String>> columns = new HashMap<>();

    private UpstreamSchema(Connection c, String prefix) throws SQLException {
        this.c = c;
        this.prefix = prefix;
        // Each account is read in one transaction, one snapshot of a database its server may still be writing.
        c.setAutoCommit(false);
    }

    /** Upstream's SQLite database in {@code file}, read only. */
    public static UpstreamSchema sqlite(Path file) throws SQLException {
        Properties p = new Properties();
        p.setProperty("open_mode", "1");
        // The driver directly: DriverManager looks drivers up by the caller's class loader.
        return new UpstreamSchema(new org.sqlite.JDBC().connect("jdbc:sqlite:" + file.toAbsolutePath(), p), "");
    }

    /** Upstream's MySQL or MariaDB database, its tables named with {@code db_table_prefix} (MySqlQueries.java:43). */
    public static UpstreamSchema mysql(String url, String user, String password, String prefix) throws SQLException {
        Properties p = new Properties();
        p.setProperty("user", user);
        p.setProperty("password", password);
        // Connector/J reads a TINYINT(1) as a Boolean by default, and upstream's flags, combat style and cache types are
        // TINYINT(1) holding 0 to 3 (core.sql:263-277, :307), which upstream reads with getInt (MySqlGameDatabase.java:559,
        // :881). A zero date, which no column of upstream's player tables holds, reads as NULL rather than failing.
        p.setProperty("tinyInt1isBit", "false");
        p.setProperty("zeroDateTimeBehavior", "CONVERT_TO_NULL");
        Connection c = new com.mysql.cj.jdbc.Driver().connect(url, p);
        c.setReadOnly(true);
        c.setTransactionIsolation(Connection.TRANSACTION_REPEATABLE_READ);
        return new UpstreamSchema(c, prefix);
    }

    private String table(String name) {
        return "`" + prefix + name + "`";
    }

    /** The table's columns, lower-cased; null when the database has no such table. */
    public Set<String> columns(String name) throws SQLException {
        if (columns.containsKey(name)) {
            return columns.get(name);
        }
        Set<String> out = null;
        try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT * FROM " + table(name) + " WHERE 1 = 0")) {
            ResultSetMetaData m = rs.getMetaData();
            out = new LinkedHashSet<>();
            for (int i = 1; i <= m.getColumnCount(); i++) {
                out.add(m.getColumnName(i).toLowerCase(Locale.ROOT));
            }
        } catch (SQLException e) {
            if (!noSuchTable(e)) {
                throw e;
            }
        }
        columns.put(name, out);
        return out;
    }

    /** The refusal of a table that is not there, MySQL's ER_NO_SUCH_TABLE or SQLite's; any other failure is the database's. */
    private static boolean noSuchTable(SQLException e) {
        return "42S02".equals(e.getSQLState()) || e.getErrorCode() == 1146
                || e.getMessage() != null && e.getMessage().contains("no such table");
    }

    private boolean has(String table) throws SQLException {
        return columns(table) != null;
    }

    private boolean has(String table, String column) throws SQLException {
        Set<String> cols = columns(table);
        return cols != null && cols.contains(column.toLowerCase(Locale.ROOT));
    }

    /**
     * Every account's id, in id order. Refuses a database from before upstream's 5.0.0 upgrade, whose skills columns
     * are {@code cur_attack} and {@code exp_attack} (upgrades/2_alter_redundant_columns_5.0.0.sql): read by name, every
     * skill would come over at its start.
     */
    public List<Long> accounts() throws SQLException {
        for (String t : List.of("curstats", "maxstats", "experience")) {
            Set<String> cols = columns(t);
            if (cols != null && cols.stream().anyMatch(k -> k.startsWith("cur_") || k.startsWith("exp_"))) {
                throw new IllegalStateException(prefix + t + " has the skills columns of a schema before upstream's 5.0.0 upgrade ("
                        + cols + "): run upstream's database/mysql/upgrades on it first");
            }
        }
        List<Long> out = new ArrayList<>();
        try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT `id` FROM " + table("players") + " ORDER BY `id`")) {
            while (rs.next()) {
                out.add(rs.getLong(1));
            }
        }
        c.commit();
        return out;
    }

    /** The account with {@code players.id} {@code id}, every table about it, read in one transaction. */
    public UpstreamAccount account(long id) throws SQLException {
        UpstreamAccount a;
        try {
            a = read(id);
        } catch (SQLException e) {
            rollback(e);
            // Class 22, a data exception: the value, not the database.
            if (e instanceof SQLDataException || e.getSQLState() != null && e.getSQLState().startsWith("22")) {
                throw new Unreadable("account " + id + ": " + e.getMessage(), e);
            }
            throw e;
        } catch (NumberFormatException | ArithmeticException e) {
            rollback(e);
            throw new Unreadable("account " + id + ": " + e.getMessage(), e);
        } catch (RuntimeException e) {
            rollback(e);
            throw e;
        }
        c.commit();
        return a;
    }

    private void rollback(Exception cause) {
        try {
            c.rollback();
        } catch (SQLException e) {
            cause.addSuppressed(e);
        }
    }

    private UpstreamAccount read(long id) throws SQLException {
        Map<String, Object> p = rows("players", "`id` = ?", "`id`", id).stream().findFirst()
                .orElseThrow(() -> new Unreadable("no players row " + id, null));
        Map<String, long[]> skills = skills(id);
        List<UpstreamAccount.Item> inventory = items("invitems", id, true);
        List<UpstreamAccount.Item> equipped = has("equipped") ? items("equipped", id, false) : List.of();
        List<UpstreamAccount.Item> bank = items("bank", id, true);
        List<UpstreamAccount.Cache> cache = new ArrayList<>();
        for (Map<String, Object> r : rows("player_cache", "`playerID` = ?", "`dbid`", id)) {
            cache.add(new UpstreamAccount.Cache(integer(r, "type", 1), string(r, "key", ""), string(r, "value", "")));
        }
        List<int[]> quests = new ArrayList<>();
        for (Map<String, Object> r : rows("quests", "`playerID` = ?", "`dbid`", id)) {
            quests.add(new int[] {integer(r, "id", 0), integer(r, "stage", 0)});
        }
        Map<Integer, Integer> kills = new TreeMap<>();
        if (has("npckills")) {
            for (Map<String, Object> r : rows("npckills", "`playerID` = ?", "`ID`", id)) {
                kills.merge(integer(r, "npcid", 0), integer(r, "killcount", 0), Integer::sum);
            }
        }
        List<UpstreamAccount.Friend> friends = new ArrayList<>();
        for (Map<String, Object> r : rows("friends", "`playerID` = ?", "`dbid`", id)) {
            friends.add(new UpstreamAccount.Friend(number(r, "friend"), string(r, "friendname", ""), string(r, "friendformername", "")));
        }
        List<UpstreamAccount.Ignore> ignores = new ArrayList<>();
        for (Map<String, Object> r : rows("ignores", "`playerID` = ?", "`dbid`", id)) {
            ignores.add(new UpstreamAccount.Ignore(number(r, "ignore"), number(r, "ignoreformer")));
        }
        UpstreamAccount.IronMan ironMan = null;
        if (has("ironman")) {
            for (Map<String, Object> r : rows("ironman", "`playerID` = ?", "`playerID`", id)) {
                ironMan = new UpstreamAccount.IronMan(integer(r, "iron_man", 0), integer(r, "iron_man_restriction", 1),
                        integer(r, "hc_ironman_death", 0));
            }
        } else if (has("players", "iron_man")) {
            // A database that never ran 2021_05_27_move_ironman_to_separate_table.sql keeps the mode in players.
            ironMan = new UpstreamAccount.IronMan(integer(p, "iron_man", 0), integer(p, "iron_man_restriction", 1),
                    integer(p, "hc_ironman_death", 0));
        }
        List<UpstreamAccount.FormerName> former = new ArrayList<>();
        if (has("former_names")) {
            for (Map<String, Object> r : rows("former_names", "`playerId` = ?", "`dbid`", id)) {
                former.add(new UpstreamAccount.FormerName(string(r, "formername", ""), integer(r, "changetype", 0), number(r, "time"),
                        string(r, "whochanged", ""), string(r, "reason", "")));
            }
        }
        List<Map<String, Object>> auctions = has("auctions") ? rows("auctions", "`seller` = ?", "`auctionID`", id) : List.of();
        List<Map<String, Object>> expired = has("expired_auctions") ? rows("expired_auctions", "`playerID` = ?", "`claim_id`", id)
                : List.of();
        Map<String, List<Map<String, Object>>> leftovers = new LinkedHashMap<>();
        if (has("capped_experience")) {
            // Registration makes every account's row (GameDatabase.java:360), each skill NULL until capped: an empty row says nothing.
            List<Map<String, Object>> r = rows("capped_experience", "`playerID` = ?", "`playerID`", id).stream()
                    .filter(row -> row.entrySet().stream().anyMatch(e -> !e.getKey().equals("playerid") && e.getValue() != null))
                    .toList();
            if (!r.isEmpty()) {
                leftovers.put("capped_experience", r);
            }
        }
        // Upstream's load applies the rows in the order the database returns them, a later one of a slot over an earlier
        // (MySqlGameDatabase.java:746-788, PlayerService.java:324-329): in id order, the order they were written in.
        List<Map<String, Object>> bankPresets = has("bankpresets", "id") ? rows("bankpresets", "`playerID` = ?", "`id`", id)
                : rows("bankpresets", "`playerID` = ?", "`slot`", id);
        if (has("clan_players")) {
            List<Map<String, Object>> r = rows("clan_players", "LOWER(`username`) = LOWER(?)", "`id`", string(p, "username", ""));
            if (!r.isEmpty()) {
                leftovers.put("clan_players", r);
            }
        }
        List<Map<String, Object>> durable = new ArrayList<>();
        for (List<UpstreamAccount.Item> container : List.of(inventory, equipped, bank)) {
            for (UpstreamAccount.Item it : container) {
                // Only upstream's saves read a durability (MySqlGameDatabase.java:1677, :1708, :2048, :2085,
                // SqliteGameDatabase.java:91), and a row an insert made holds the column's default, 0 (core.sql:557):
                // neither value says anything.
                if (it.durability() != 0 && it.durability() != DURABILITY_MADE) {
                    Map<String, Object> r = new LinkedHashMap<>();
                    r.put("catalogID", it.catalogId());
                    r.put("durability", it.durability());
                    durable.add(r);
                }
            }
        }
        if (!durable.isEmpty()) {
            leftovers.put("itemstatuses.durability", durable);
        }
        return new UpstreamAccount(id, string(p, "username", ""), string(p, "former_name", ""), string(p, "pass", ""),
                string(p, "salt", ""), integer(p, "group_id", 10), integer(p, "x", 216), integer(p, "y", 451), integer(p, "fatigue", 0),
                integer(p, "combatstyle", 0), integer(p, "block_chat", 0), integer(p, "block_private", 0), integer(p, "block_trade", 0),
                integer(p, "block_duel", 0), integer(p, "cameraauto", 1) == 1, integer(p, "onemouse", 0) == 1,
                integer(p, "soundoff", 0) == 1, integer(p, "haircolour", 2), integer(p, "topcolour", 8), integer(p, "trousercolour", 14),
                integer(p, "skincolour", 0), integer(p, "headsprite", 1), integer(p, "bodysprite", 2), integer(p, "male", 1) == 1,
                number(p, "creation_date"), string(p, "creation_ip", "0.0.0.0"), number(p, "login_date"),
                string(p, "login_ip", "0.0.0.0"), string(p, "banned", "0"), string(p, "muted", "0"), integer(p, "offences", 0),
                integer(p, "kills", 0), integer(p, "deaths", 0), integer(p, "npc_kills", 0), integer(p, "quest_points", 0), skills,
                inventory, equipped, bank, cache, quests, kills, friends, ignores, ironMan, former, auctions, expired, bankPresets,
                leftovers, security(id));
    }

    /**
     * The account's recovery questions, their pending change, contact details, recovery attempts and security change
     * rows, as upstream's server reads them (MySqlGameDatabase.java:1050-1085, :1145-1169): every column as stored, the
     * answers and the passwords before still hashed. {@code players.lastRecoveryTryId}, which nothing reads, is not.
     */
    private UpstreamAccount.Security security(long id) throws SQLException {
        UpstreamAccount.Recovery recovery = null;
        UpstreamAccount.Recovery pending = null;
        for (String t : List.of("player_recovery", "player_change_recovery")) {
            for (Map<String, Object> r : rows(t, "`playerID` = ?", "`playerID`", id)) {
                List<String> q = new ArrayList<>();
                List<String> a = new ArrayList<>();
                for (int k = 1; k <= 5; k++) {
                    q.add(string(r, "question" + k, ""));
                    a.add(string(r, "answer" + k, ""));
                }
                boolean change = t.equals("player_change_recovery");
                UpstreamAccount.Recovery made = new UpstreamAccount.Recovery(q, a, number(r, "date_set"), string(r, "ip_set", "0.0.0.0"),
                        change ? null : (String) r.get("previous_pass"), change ? null : (String) r.get("earlier_pass"));
                if (change) {
                    pending = made;
                } else {
                    recovery = made;
                }
            }
        }
        UpstreamAccount.ContactDetails contact = null;
        for (Map<String, Object> r : rows("player_contact_details", "`playerID` = ?", "`playerID`", id)) {
            contact = new UpstreamAccount.ContactDetails(string(r, "fullname", ""), string(r, "zipcode", ""), string(r, "country", ""),
                    (String) r.get("email"), number(r, "date_modified"), string(r, "ip", "0.0.0.0"));
        }
        List<UpstreamAccount.RecoveryAttempt> attempts = new ArrayList<>();
        for (Map<String, Object> r : rows("recovery_attempts", "`playerID` = ?", "`dbid`", id)) {
            attempts.add(new UpstreamAccount.RecoveryAttempt(string(r, "username", ""), number(r, "time"), string(r, "ip", "0.0.0.0")));
        }
        List<UpstreamAccount.SecurityChange> changes = new ArrayList<>();
        for (Map<String, Object> r : rows("player_security_changes", "`playerID` = ?", "`id`", id)) {
            changes.add(new UpstreamAccount.SecurityChange(string(r, "eventalias", ""), number(r, "date"), string(r, "ip", "0.0.0.0"),
                    string(r, "message", "")));
        }
        return new UpstreamAccount.Security(recovery, pending, contact, attempts, changes);
    }

    /** A skill a table has no row for. */
    static final long NO_SKILL_ROW = Long.MIN_VALUE;

    /**
     * {@code curstats}, {@code maxstats} and {@code experience}, by their shared column names; {@link #NO_SKILL_ROW} where a
     * table has no row, a value no int column holds.
     */
    private Map<String, long[]> skills(long id) throws SQLException {
        Map<String, long[]> out = new LinkedHashMap<>();
        String[] tables = {"curstats", "maxstats", "experience"};
        for (int t = 0; t < tables.length; t++) {
            for (Map<String, Object> r : rows(tables[t], "`playerID` = ?", "`playerID`", id)) {
                for (String k : r.keySet()) {
                    if (k.equals("playerid")) {
                        continue;
                    }
                    long[] v = out.computeIfAbsent(k, x -> new long[] {NO_SKILL_ROW, NO_SKILL_ROW, NO_SKILL_ROW});
                    v[t] = integer(r, k, 0);
                }
            }
        }
        return out;
    }

    /** A container's items through {@code itemstatuses}, in slot order where the container keeps one. */
    private List<UpstreamAccount.Item> items(String container, long id, boolean slotted) throws SQLException {
        List<UpstreamAccount.Item> out = new ArrayList<>();
        String sql = "SELECT s.`catalogID`, s.`amount`, s.`noted`, s.`wielded`, s.`durability` FROM " + table(container) + " i JOIN "
                + table("itemstatuses") + " s ON i.`itemID` = s.`itemID` WHERE i.`playerID` = ? ORDER BY "
                + (slotted ? "i.`slot`, " : "") + "i.`itemID`";
        try (PreparedStatement ps = c.prepareStatement(sql)) {
            ps.setLong(1, id);
            try (ResultSet rs = ps.executeQuery()) {
                while (rs.next()) {
                    out.add(new UpstreamAccount.Item(narrow(rs.getLong(1), "catalogID"), narrow(rs.getLong(2), "amount"), rs.getLong(3) == 1,
                            rs.getLong(4) == 1, narrow(rs.getLong(5), "durability")));
                }
            }
        }
        return out;
    }

    /** Every row of {@code table} matching {@code where}, each by lower-cased column name; none when the table is absent. */
    private List<Map<String, Object>> rows(String table, String where, String order, Object arg) throws SQLException {
        if (!has(table)) {
            return List.of();
        }
        List<Map<String, Object>> out = new ArrayList<>();
        try (PreparedStatement ps = c.prepareStatement("SELECT * FROM " + table(table) + " WHERE " + where + " ORDER BY " + order)) {
            ps.setObject(1, arg);
            try (ResultSet rs = ps.executeQuery()) {
                ResultSetMetaData m = rs.getMetaData();
                while (rs.next()) {
                    Map<String, Object> r = new LinkedHashMap<>();
                    for (int i = 1; i <= m.getColumnCount(); i++) {
                        r.put(m.getColumnName(i).toLowerCase(Locale.ROOT), rs.getObject(i));
                    }
                    out.add(r);
                }
            }
        }
        return out;
    }

    /** Text as the row holds it; NULL text reads as {@code absent} too, since fastrsc's columns hold none. */
    private static String string(Map<String, Object> r, String column, String absent) {
        Object v = r.get(column);
        return v == null ? absent : v.toString();
    }

    /** A number as {@code getInt} reads it: a NULL is 0. A column the database lacks reads as {@code absent}, its patch's default. */
    private static int integer(Map<String, Object> r, String column, int absent) {
        if (!r.containsKey(column)) {
            return absent;
        }
        Object v = r.get(column);
        if (v == null) {
            return 0;
        }
        long n = v instanceof Number x ? whole(x) : Long.parseLong(v.toString().trim());
        return narrow(n, column);
    }

    private static long number(Map<String, Object> r, String column) {
        Object v = r.get(column);
        if (v == null) {
            return 0;
        }
        return v instanceof Number n ? whole(n) : Long.parseLong(v.toString().trim());
    }

    /** A whole number, a BIGINT UNSIGNED's included, that fits a long. */
    private static long whole(Number n) {
        return n instanceof BigInteger b ? b.longValueExact() : n.longValue();
    }

    /** {@code v} as an int, which every number upstream reads with getInt is; past it, upstream's own load fails too. */
    private static int narrow(long v, String column) {
        if (v < Integer.MIN_VALUE || v > Integer.MAX_VALUE) {
            throw new ArithmeticException(column + " " + v + " is past an int");
        }
        return (int) v;
    }

    @Override
    public void close() throws SQLException {
        c.rollback();
        c.close();
    }
}
