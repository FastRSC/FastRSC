package fastrsc.backbone;

import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.time.Instant;
import java.time.LocalDate;
import java.time.YearMonth;
import java.time.ZoneOffset;
import java.time.format.DateTimeFormatter;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.OptionalInt;
import java.util.Set;
import java.util.TreeMap;
import java.util.function.Consumer;

/**
 * The partitions of the logs and records (docs/schema.md §2.2, §2.4): {@code game_log_chunks} one a day of wall time
 * (the UTC day of its lines' wall seconds), {@code staff_actions} and {@code handovers} one a month of the database's
 * clock (UTC), {@code game_session_log} and {@code login_refusals} one a month of wall ms (UTC). A pass makes today's and
 * tomorrow's day and this month's and next month's, packs each closed day's lines again into chunks of up to a thousand
 * and gives it its GINs on the chunks' actors and targets, and with a retention drops each day whose every line is older
 * than it, never deleting a row; with the login history's, each month of it whose every row is older. A day still being written has GINs of its own on its actors and targets
 * ({@code _open_actor}, {@code _open_target}), with {@code fastupdate}, so a staff read of what a character did today
 * finds its chunks without reading the whole day (docs/schema.md §3.5); the closed day's replace them, built once over
 * the packed chunks. It also closes the login history's sessions of instances no longer up that their going down did
 * not close: those a world's writer wrote after its instance was reaped.
 * Each table's default partition (V1__schema.sql, V5__game_log_packed.sql, V6__login_history.sql) takes a row no
 * partition covers, so no write waits for a pass; while it holds rows of a range, that range's partition cannot be made,
 * which a pass logs as an ALERT and passes over.
 */
public final class Partitions {

    /** The advisory lock a pass holds, so that one world's runs at a time; a world finding it held skips its pass. */
    static final long LOCK = 0x6661_7374_7273_6370L;
    static final long DAY = 86_400;
    private static final List<String> MONTHLY = List.of("staff_actions", "handovers");
    /** The tables partitioned by a month of wall ms. */
    private static final List<String> MONTHLY_MS = List.of("game_session_log", "login_refusals");
    private static final String DAILY = "game_log_chunks";
    /** A closed day's GINs' names after its own. */
    private static final String ACTOR = "_actor";
    private static final String TARGET = "_target";
    /**
     * A day's chunks' storage (V5__game_log_packed.sql): any chunk of more than a few lines goes to TOAST, compressed,
     * so a day's heap holds little more than the chunks' bounds and TOAST pointers.
     */
    private static final String DAY_STORAGE = "toast_tuple_target = 128";
    /**
     * A closed day's chunk's lines at most: a drain's chunks of a second each are packed again into runs this long, a
     * day under half the size of its drains' chunks on the stress deployment's lines (docs/schema.md §3.5).
     */
    private static final int CHUNK = 1_000;
    private static final DateTimeFormatter DAY_NAME = DateTimeFormatter.ofPattern("yyyyMMdd");
    private static final DateTimeFormatter MONTH_NAME = DateTimeFormatter.ofPattern("yyyyMM");
    /**
     * How long a pass's DDL waits for its table's lock before it gives up until the next pass: making or dropping a
     * partition locks the whole table, and the log's inserts queue behind the wait.
     */
    private static final String LOCK_TIMEOUT = "5s";
    /**
     * How long a closed day's packing and index are waited for, which read the whole day; any other statement waits the
     * pool's.
     */
    private static final int INDEX_TIMEOUT_MS = 30 * 60_000;

    private Partitions() {}

    /**
     * What a pass did, by partition and index name, and how many login sessions it closed; {@code ran} false when another
     * world's pass held the lock.
     */
    public record Pass(boolean ran, List<String> made, List<String> indexed, List<String> dropped, int closed) {}

    /**
     * One pass on a connection of its own, under the advisory lock; skipped while another world's holds it. A step the
     * database refuses is logged and the pass goes on to the next.
     *
     * @param wallSeconds the world's wall clock; null while it has none, when only the monthly tables are kept
     * @param retentionDays {@code game_log_retention_days}: how many days before today a day is kept; empty keeps every day
     */
    public static Pass upkeep(Database db, Long wallSeconds, OptionalInt retentionDays, Consumer<String> log) throws SQLException {
        return upkeep(db, wallSeconds, retentionDays, OptionalInt.empty(), log);
    }

    /**
     * {@link #upkeep(Database, Long, OptionalInt, Consumer)}, the login history's months dropped too once their every row is
     * older than {@code loginRetentionDays} ({@code login_history_retention_days}; empty keeps every month).
     */
    public static Pass upkeep(Database db, Long wallSeconds, OptionalInt retentionDays, OptionalInt loginRetentionDays,
            Consumer<String> log) throws SQLException {
        // The lock is the session's, so the connection's close releases it, a pass that fails midway included. A pass
        // that ends releases it first: the close ends the session only once its backend has exited, after the close
        // returns, and the next pass would find the lock still held until then.
        try (Connection c = db.dedicated("partitions"); Statement s = c.createStatement()) {
            try (ResultSet rs = s.executeQuery("SELECT pg_try_advisory_lock(" + LOCK + ")")) {
                rs.next();
                if (!rs.getBoolean(1)) {
                    return new Pass(false, List.of(), List.of(), List.of(), 0);
                }
            }
            s.execute("SET lock_timeout = '" + LOCK_TIMEOUT + "'");
            Pass pass = pass(s, wallSeconds, retentionDays, loginRetentionDays, log);
            s.execute("SELECT pg_advisory_unlock(" + LOCK + ")");
            return pass;
        }
    }

    private static Pass pass(Statement s, Long wallSeconds, OptionalInt retentionDays, OptionalInt loginRetentionDays, Consumer<String> log)
            throws SQLException {
        List<String> made = new ArrayList<>();
        List<String> indexed = new ArrayList<>();
        List<String> dropped = new ArrayList<>();
        long nowMs;
        try (ResultSet rs = s.executeQuery("SELECT (extract(epoch FROM now()) * 1000)::bigint")) {
            rs.next();
            nowMs = rs.getLong(1);
        }
        YearMonth month = YearMonth.from(Instant.ofEpochMilli(nowMs).atOffset(ZoneOffset.UTC));
        for (String table : MONTHLY) {
            List<String> have = partitions(s, table).keySet().stream().toList();
            for (YearMonth m : List.of(month, month.plusMonths(1))) {
                String name = table + "_" + m.format(MONTH_NAME);
                if (!have.contains(name)) {
                    make(s, table, name, "", "'" + m.atDay(1) + " 00:00:00+00'", "'" + m.plusMonths(1).atDay(1) + " 00:00:00+00'",
                            "", m + " (UTC)", made, log);
                }
            }
        }
        YearMonth wallMonth = wallSeconds == null ? month
                : YearMonth.from(Instant.ofEpochSecond(wallSeconds).atOffset(ZoneOffset.UTC));
        long wallMs = wallSeconds == null ? nowMs : wallSeconds * 1000;
        for (String table : MONTHLY_MS) {
            List<String> have = partitions(s, table).keySet().stream().toList();
            for (YearMonth m : List.of(wallMonth, wallMonth.plusMonths(1))) {
                String name = table + "_" + m.format(MONTH_NAME);
                if (!have.contains(name)) {
                    long from = m.atDay(1).atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli();
                    long to = m.plusMonths(1).atDay(1).atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli();
                    make(s, table, name, "", Long.toString(from), Long.toString(to), "", m + " (UTC, wall ms)", made, log);
                }
            }
            if (loginRetentionDays.isPresent()) {
                for (String name : have) {
                    YearMonth m = month(table, name);
                    if (m != null && m.plusMonths(1).atDay(1).atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli()
                            <= wallMs - loginRetentionDays.getAsInt() * DAY * 1000) {
                        if (run(s, "DROP TABLE " + name, name + " not dropped", log)) {
                            dropped.add(name);
                        }
                    }
                }
            }
        }
        int closed = closeOrphans(s, log);
        if (wallSeconds == null) {
            return new Pass(true, made, indexed, dropped, closed);
        }
        long today = Math.floorDiv(wallSeconds, DAY);
        Map<String, Boolean> days = partitions(s, DAILY);
        for (long d = today; d <= today + 1; d++) {
            String name = dayName(d);
            if (!days.containsKey(name)) {
                make(s, DAILY, name, " (CHECK (to_ws < " + (d + 1) * DAY + "))", Long.toString(d * DAY), Long.toString((d + 1) * DAY),
                        " WITH (" + DAY_STORAGE + ")", "wall seconds " + d * DAY + " to " + (d + 1) * DAY, made, log);
            }
        }
        Map<String, Set<String>> indexes = indexes(s, DAILY);
        for (Map.Entry<String, Set<String>> e : indexes.entrySet()) {
            Long d = day(e.getKey());
            if (d == null || d < today || e.getValue().contains(e.getKey() + ACTOR)) {
                continue;
            }
            for (String column : List.of("actor", "target")) {
                String index = e.getKey() + "_open_" + column;
                if (e.getValue().contains(index)) {
                    continue;
                }
                String create = "INDEX IF NOT EXISTS " + index + " ON " + e.getKey() + " USING gin (" + column + ")";
                if (made.contains(e.getKey())) {
                    if (run(s, "CREATE " + create, index + " not made", log)) {
                        indexed.add(index);
                    }
                } else if (concurrently(s, index, create, log)) {
                    indexed.add(index);
                }
            }
        }
        for (Map.Entry<String, Boolean> e : days.entrySet()) {
            Long d = day(e.getKey());
            if (d == null) {
                continue;
            }
            if (retentionDays.isPresent() && (d + 1) * DAY <= wallSeconds - retentionDays.getAsInt() * DAY) {
                if (run(s, "DROP TABLE " + e.getKey(), e.getKey() + " not dropped", log)) {
                    dropped.add(e.getKey());
                }
            } else if (d < today && (!e.getValue() || !indexes.getOrDefault(e.getKey(), Set.of()).contains(e.getKey() + TARGET))) {
                String index = e.getKey() + ACTOR;
                String target = e.getKey() + TARGET;
                Connection c = s.getConnection();
                int timeout = c.getNetworkTimeout();
                c.setNetworkTimeout(Runnable::run, INDEX_TIMEOUT_MS);
                try {
                    if (!e.getValue()) {
                        if (close(s, e.getKey(), index, target, log)) {
                            indexed.add(index);
                            indexed.add(target);
                        }
                    } else if (run(s, "CREATE INDEX IF NOT EXISTS " + target + " ON " + e.getKey() + " USING gin (target)", target + " not made", log)) {
                        // a day closed before its targets were indexed
                        indexed.add(target);
                    }
                } finally {
                    c.setNetworkTimeout(Runnable::run, timeout);
                }
            }
        }
        return new Pass(true, made, indexed, dropped, closed);
    }

    /**
     * The login history's sessions still open of an instance that is not its world's up instance: written by a world's
     * writer after its instance went down (a partition, a reap), which the going down did not see. Closed as the going
     * down closes them ({@code Deployment.closeHistory}), at the database's now.
     */
    private static int closeOrphans(Statement s, Consumer<String> log) {
        try {
            return s.executeUpdate("UPDATE game_session_log l SET logout_ms = greatest(l.login_ms,"
                    + " (extract(epoch FROM now()) * 1000)::bigint), logout_reason = 'server_stop', logout_estimated = true"
                    + " WHERE l.logout_ms IS NULL AND NOT EXISTS (SELECT 1 FROM worlds w WHERE w.number = l.world"
                    + " AND w.instance = l.instance AND w.up)");
        } catch (SQLException e) {
            log.accept("partitions: the login history's orphaned sessions not closed, trying again at the next pass: "
                    + e.getMessage());
            return 0;
        }
    }

    /**
     * Closes {@code day}: its open day's GINs dropped, its lines packed again a world and kind at a time, in their order,
     * into chunks of up to {@link #CHUNK} lines, then its GINs on actors and targets made, in one transaction, so a day
     * with its index on actors is one already packed. The day is locked first: a line of it still being written waits
     * for the commit and lands in the packed day.
     */
    private static boolean close(Statement s, String day, String index, String target, Consumer<String> log) {
        Connection c;
        try {
            c = s.getConnection();
            c.setAutoCommit(false);
        } catch (SQLException e) {
            log.accept("partitions: " + index + " not made, trying again at the next pass: " + e.getMessage());
            return false;
        }
        try {
            s.execute("LOCK TABLE " + day + " IN ACCESS EXCLUSIVE MODE");
            s.execute("CREATE TEMP TABLE game_log_repack ON COMMIT DROP AS"
                    + " SELECT world, kind, (n - 1) / " + CHUNK + " AS chunk, min(at_ws) AS from_ws, max(at_ws) AS to_ws,"
                    + " array_agg(at_ws ORDER BY n) AS at_ws,"
                    + " CASE WHEN count(actor) > 0 THEN array_agg(actor ORDER BY n) END AS actor,"
                    + " CASE WHEN count(target) > 0 THEN array_agg(target ORDER BY n) END AS target,"
                    + " CASE WHEN count(message) > 0 THEN array_agg(message ORDER BY n) END AS message,"
                    + " CASE WHEN count(detail) > 0 THEN array_agg(detail ORDER BY n) END AS detail"
                    + " FROM (SELECT c.world, c.kind, l.at_ws, l.actor, l.target, l.message, l.detail,"
                    + " row_number() OVER (PARTITION BY c.world, c.kind ORDER BY c.id, l.line) AS n FROM " + day + " c"
                    + " CROSS JOIN LATERAL unnest(c.at_ws, c.actor, c.target, c.message, c.detail) WITH ORDINALITY"
                    + " AS l (at_ws, actor, target, message, detail, line)) lines"
                    + " GROUP BY world, kind, (n - 1) / " + CHUNK);
            s.execute("TRUNCATE " + day);
            s.execute("DROP INDEX IF EXISTS " + day + "_open_actor, " + day + "_open_target");
            s.execute("INSERT INTO " + day + " (from_ws, to_ws, world, kind, at_ws, actor, target, message, detail)"
                    + " SELECT from_ws, to_ws, world, kind, at_ws, actor, target, message, detail FROM game_log_repack"
                    + " ORDER BY world, kind, chunk");
            s.execute("CREATE INDEX " + index + " ON " + day + " USING gin (actor)");
            s.execute("CREATE INDEX " + target + " ON " + day + " USING gin (target)");
            c.commit();
            return true;
        } catch (SQLException e) {
            try {
                c.rollback();
            } catch (SQLException ignored) {
                // the failure that caused the rollback is the one reported
            }
            log.accept("partitions: " + index + " not made, trying again at the next pass: " + e.getMessage());
            return false;
        } finally {
            try {
                c.setAutoCommit(true);
            } catch (SQLException ignored) {
                // a connection lost here is closed with the pass
            }
        }
    }

    /** {@code day}'s partition name: {@code game_log_chunks_} and its UTC date. */
    static String dayName(long day) {
        return DAILY + "_" + LocalDate.ofEpochDay(day).format(DAY_NAME);
    }

    /** The month a partition of {@code table}'s name is of, or null for a name a pass did not give. */
    private static YearMonth month(String table, String name) {
        if (!name.matches(table + "_\\d{6}")) {
            return null;
        }
        try {
            return YearMonth.parse(name.substring(table.length() + 1), MONTH_NAME);
        } catch (java.time.DateTimeException e) {
            return null;
        }
    }

    /** The day a partition's name is of, or null for a name a pass did not give. */
    private static Long day(String name) {
        if (!name.matches(DAILY + "_\\d{8}")) {
            return null;
        }
        try {
            return LocalDate.parse(name.substring(DAILY.length() + 1), DAY_NAME).toEpochDay();
        } catch (java.time.DateTimeException e) {
            return null;
        }
    }

    /**
     * An open day's GIN made on a day already being written, which a plain build would hold its inserts back for: built
     * concurrently, outside any transaction (the pass's connection commits each statement), so the log's writers go on;
     * one a failed build left invalid is dropped first.
     */
    private static boolean concurrently(Statement s, String index, String create, Consumer<String> log) {
        try {
            Connection c = s.getConnection();
            int timeout = c.getNetworkTimeout();
            c.setNetworkTimeout(Runnable::run, INDEX_TIMEOUT_MS);
            try {
                return run(s, "DROP INDEX CONCURRENTLY IF EXISTS " + index, index + " not made", log)
                        && run(s, "CREATE " + create.replaceFirst("^INDEX ", "INDEX CONCURRENTLY "), index + " not made", log);
            } finally {
                c.setNetworkTimeout(Runnable::run, timeout);
            }
        } catch (SQLException e) {
            log.accept("partitions: " + index + " not made, trying again at the next pass: " + e.getMessage());
            return false;
        }
    }

    /** {@code table}'s partitions, each with the names of its valid indexes: one a failed concurrent build left is not. */
    private static Map<String, Set<String>> indexes(Statement s, String table) throws SQLException {
        Map<String, Set<String>> out = new TreeMap<>();
        try (ResultSet rs = s.executeQuery("SELECT c.relname, ic.relname FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid"
                + " LEFT JOIN pg_index x ON x.indrelid = c.oid AND x.indisvalid LEFT JOIN pg_class ic ON ic.oid = x.indexrelid"
                + " WHERE i.inhparent = '" + table + "'::regclass")) {
            while (rs.next()) {
                Set<String> names = out.computeIfAbsent(rs.getString(1), k -> new HashSet<>());
                if (rs.getString(2) != null) {
                    names.add(rs.getString(2));
                }
            }
        }
        return out;
    }

    /** {@code table}'s partitions, each with whether it has the closed day's index. */
    private static Map<String, Boolean> partitions(Statement s, String table) throws SQLException {
        Map<String, Boolean> out = new TreeMap<>();
        try (ResultSet rs = s.executeQuery("SELECT c.relname, EXISTS (SELECT 1 FROM pg_index x JOIN pg_class ic ON ic.oid = x.indexrelid"
                + " WHERE x.indrelid = c.oid AND ic.relname = c.relname || '_actor')"
                + " FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid WHERE i.inhparent = '" + table + "'::regclass")) {
            while (rs.next()) {
                out.put(rs.getString(1), rs.getBoolean(2));
            }
        }
        return out;
    }

    private static void make(Statement s, String table, String name, String constraint, String from, String to, String with,
            String range, List<String> made, Consumer<String> log) {
        try {
            s.execute("CREATE TABLE IF NOT EXISTS " + name + " PARTITION OF " + table + constraint + " FOR VALUES FROM (" + from + ") TO ("
                    + to + ")" + with);
            made.add(name);
        } catch (SQLException e) {
            if ("23514".equals(e.getSQLState())) {
                log.accept("ALERT partitions: " + name + " not made: " + table + "_default holds rows of its range, " + range
                        + ", which stay there; " + table + "'s rows of that range go there until they are moved out: " + e.getMessage());
            } else {
                log.accept("partitions: " + name + " not made, trying again at the next pass: " + e.getMessage());
            }
        }
    }

    private static boolean run(Statement s, String sql, String failure, Consumer<String> log) {
        try {
            s.execute(sql);
            return true;
        } catch (SQLException e) {
            log.accept("partitions: " + failure + ", trying again at the next pass: " + e.getMessage());
            return false;
        }
    }
}
