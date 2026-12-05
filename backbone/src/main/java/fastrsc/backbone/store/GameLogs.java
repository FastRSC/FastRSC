package fastrsc.backbone.store;

import fastrsc.server.persist.GameLogRow;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.SQLException;
import java.sql.Statement;
import java.sql.Types;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Where a world's game log rows go (docs/schema.md §2.2, Logs and records): upstream's lossy logs (chat, private
 * messages, trades, generic lines, the live feed, NPCs' drops) into {@code game_log_chunks}, a row a kind and UTC day of
 * the batch holding its lines' columns as arrays in the batch's order, all of a batch in one statement ({@code game_log}
 * is the view of them a line a row); staff rows into {@code staff_actions} and abuse reports into {@code abuse_reports},
 * which are records. A batch of lossy rows alone commits without waiting for the log's flush; one with a record waits
 * for it.
 *
 * <p>A row's characters are its {@code actor} and {@code target}; a name the row's character stands for is left out of
 * {@code detail}, and one with no character (a typed name not online, {@code Global$}) is kept there under its
 * column's name. No row is refused for what it holds (docs/schema.md §2.1, rule 5): text loses its NUL characters,
 * which Postgres's text and jsonb cannot hold, to U+FFFD, and a column of a type the value is not takes its text or NULL.
 */
final class GameLogs {

    /**
     * The UTC day a line's wall second is of, which its chunk is of: a day's partition of {@code game_log_chunks} holds
     * only that day's lines (V5__game_log_packed.sql), so a drain across midnight writes a chunk each side.
     */
    private static final long DAY = 86_400;

    private GameLogs() {}

    /**
     * {@code rows} written by {@code world} in {@code c}'s transaction, on a connection whose transactions commit without
     * waiting for the flush ({@code synchronous_commit = off}, the session's): one holding a record waits for it.
     */
    static void write(Connection c, int world, List<GameLogRow> rows) throws SQLException {
        List<GameLogRow> lossy = new ArrayList<>();
        List<GameLogRow> staff = new ArrayList<>();
        List<GameLogRow> reports = new ArrayList<>();
        for (GameLogRow r : rows) {
            switch (r.table()) {
                case STAFF_LOGS, STAFF_COMMANDS -> staff.add(r);
                case GAME_REPORTS -> reports.add(r);
                default -> lossy.add(r);
            }
        }
        if (!staff.isEmpty() || !reports.isEmpty()) {
            try (Statement s = c.createStatement()) {
                s.execute("SET LOCAL synchronous_commit = on");
            }
        }
        if (!lossy.isEmpty()) {
            lossy(c, world, lossy);
        }
        if (!staff.isEmpty()) {
            staff(c, world, staff);
        }
        if (!reports.isEmpty()) {
            reports(c, world, reports);
        }
    }

    private static void lossy(Connection c, int world, List<GameLogRow> rows) throws SQLException {
        Map<Chunk.Key, Chunk> chunks = new LinkedHashMap<>();
        for (GameLogRow r : rows) {
            List<Object> v = r.values();
            String kind;
            String message = null;
            Json d = new Json();
            switch (r.table()) {
                case CHAT_LOGS -> {
                    kind = "chat";
                    message = text(v.get(1));
                    d.nameUnless(r.actor(), "sender", v.get(0));
                }
                case PRIVATE_MESSAGE_LOGS -> {
                    kind = "private";
                    message = text(v.get(1));
                    d.nameUnless(r.actor(), "sender", v.get(0));
                    d.nameUnless(r.target(), "receiver", v.get(2));
                }
                case TRADE_LOGS -> {
                    kind = "trade";
                    d.nameUnless(r.actor(), "player1", v.get(0));
                    d.nameUnless(r.target(), "player2", v.get(1));
                    d.put("player1_items", v.get(2));
                    d.put("player2_items", v.get(3));
                    d.put("player1_ip", v.get(4));
                    d.put("player2_ip", v.get(5));
                }
                case GENERIC_LOGS -> {
                    kind = "generic";
                    message = text(v.get(0));
                }
                case LIVE_FEEDS -> {
                    kind = "live_feed";
                    message = text(v.get(1));
                    d.nameUnless(r.actor(), "username", v.get(0));
                }
                case DROPLOGS -> {
                    kind = "drop";
                    d.put("item", v.get(0));
                    d.put("amount", v.get(2));
                    d.put("npc", v.get(3));
                }
                default -> throw new IllegalStateException(r.table().name);
            }
            chunks.computeIfAbsent(new Chunk.Key(kind, Math.floorDiv(r.time(), DAY)), k -> new Chunk())
                    .add(r.time(), id(r.actor()), id(r.target()), message, d.orNull());
        }
        try (PreparedStatement p = c.prepareStatement("INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor,"
                + " target, message, detail) VALUES (?, ?, ?, ?::log_kind, ?::bigint[], ?::bigint[], ?::bigint[], ?::text[], ?::jsonb[])")) {
            for (Map.Entry<Chunk.Key, Chunk> e : chunks.entrySet()) {
                Chunk k = e.getValue();
                p.setLong(1, k.from);
                p.setLong(2, k.to);
                p.setInt(3, world);
                p.setString(4, e.getKey().kind());
                p.setArray(5, c.createArrayOf("bigint", k.at.toArray()));
                p.setObject(6, k.anyActor ? c.createArrayOf("bigint", k.actor.toArray()) : null, Types.ARRAY);
                p.setObject(7, k.anyTarget ? c.createArrayOf("bigint", k.target.toArray()) : null, Types.ARRAY);
                p.setObject(8, k.anyMessage ? c.createArrayOf("text", k.message.toArray()) : null, Types.ARRAY);
                p.setObject(9, k.anyDetail ? c.createArrayOf("text", k.detail.toArray()) : null, Types.ARRAY);
                p.addBatch();
            }
            p.executeBatch();
        }
    }

    /** One chunk's lines of a batch, in the batch's order; a column whose every line is NULL is written NULL. */
    private static final class Chunk {
        record Key(String kind, long day) {}

        long from = Long.MAX_VALUE;
        long to = Long.MIN_VALUE;
        final List<Long> at = new ArrayList<>();
        final List<Long> actor = new ArrayList<>();
        final List<Long> target = new ArrayList<>();
        final List<String> message = new ArrayList<>();
        final List<String> detail = new ArrayList<>();
        boolean anyActor;
        boolean anyTarget;
        boolean anyMessage;
        boolean anyDetail;

        void add(long time, Long actor, Long target, String message, String detail) {
            from = Math.min(from, time);
            to = Math.max(to, time);
            at.add(time);
            this.actor.add(actor);
            this.target.add(target);
            this.message.add(message);
            this.detail.add(detail);
            anyActor |= actor != null;
            anyTarget |= target != null;
            anyMessage |= message != null;
            anyDetail |= detail != null;
        }
    }

    /**
     * Upstream's staff_logs rows, and this server's staff command rows ({@code staff_command}), as staff rows: the issuer
     * the staff member's name and account, the account the affected player's, and the rest, the characters' ids and the
     * wall second among them, in {@code detail}.
     */
    private static void staff(Connection c, int world, List<GameLogRow> rows) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("INSERT INTO staff_actions (world, account_id, issuer, issuer_id, action, detail)"
                + " VALUES (?, (SELECT account_id FROM characters WHERE id = ?), ?, (SELECT account_id FROM characters WHERE id = ?), ?,"
                + " ?::jsonb)")) {
            for (GameLogRow r : rows) {
                List<Object> v = r.values();
                Json d = new Json();
                d.put("time_ws", r.time());
                d.put("staff_character", id(r.actor()));
                d.put("affected_character", id(r.target()));
                List<String> columns = r.table().columns;
                boolean command = r.table() == GameLogRow.Table.STAFF_COMMANDS;
                for (int k = command ? 1 : 2; k < columns.size(); k++) {
                    d.put(columns.get(k), v.get(k));
                }
                p.setInt(1, world);
                p.setObject(2, id(r.target()), Types.BIGINT);
                p.setString(3, text(v.get(0)));
                p.setObject(4, id(r.actor()), Types.BIGINT);
                p.setString(5, command ? "staff_command" : "staff_log " + text(v.get(1)));
                p.setString(6, d.orEmpty());
                p.addBatch();
            }
            p.executeBatch();
        }
    }

    /** Upstream's game_reports rows: the characters where the engine knew them, the names as typed beside them. */
    private static void reports(Connection c, int world, List<GameLogRow> rows) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("INSERT INTO abuse_reports (at_ws, world, reporter, reporter_name, reported,"
                + " reported_name, reason, chatlog, reporter_x, reporter_y, reported_x, reported_y, suggests_or_mutes, tried_apply_action)"
                + " VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, coalesce(?, 0), ?, ?, ?)")) {
            for (GameLogRow r : rows) {
                List<Object> v = r.values();
                p.setLong(1, r.time());
                p.setInt(2, world);
                p.setObject(3, id(r.actor()), Types.BIGINT);
                p.setString(4, nonNull(v.get(0)));
                p.setObject(5, id(r.target()), Types.BIGINT);
                p.setString(6, nonNull(v.get(1)));
                p.setObject(7, integer(v.get(2)) == null ? 0 : integer(v.get(2)), Types.INTEGER);
                p.setString(8, text(v.get(3)));
                p.setObject(9, integer(v.get(4)), Types.INTEGER);
                p.setObject(10, integer(v.get(5)), Types.INTEGER);
                p.setObject(11, integer(v.get(6)), Types.INTEGER);
                p.setObject(12, integer(v.get(7)), Types.INTEGER);
                p.setObject(13, bool(v.get(8)), Types.BOOLEAN);
                p.setObject(14, bool(v.get(9)), Types.BOOLEAN);
                p.addBatch();
            }
            p.executeBatch();
        }
    }

    /** A character's id, null for none. */
    private static Long id(long character) {
        return character == 0 ? null : character;
    }

    /** {@code v}'s text, its NUL characters U+FFFD; null for null. */
    static String text(Object v) {
        if (v == null) {
            return null;
        }
        String s = String.valueOf(v);
        return s.indexOf('\0') < 0 ? s : s.replace('\0', '�');
    }

    private static String nonNull(Object v) {
        return v == null ? "" : text(v);
    }

    private static Integer integer(Object v) {
        if (v instanceof Integer || v instanceof Short || v instanceof Byte) {
            return ((Number) v).intValue();
        }
        if (v instanceof Long l && l == l.intValue()) {
            return l.intValue();
        }
        if (v instanceof String s) {
            try {
                return Integer.parseInt(s.trim());
            } catch (NumberFormatException e) {
                return null;
            }
        }
        return null;
    }

    private static Boolean bool(Object v) {
        if (v instanceof Boolean b) {
            return b;
        }
        if (v instanceof Number n) {
            return n.longValue() != 0;
        }
        return v == null ? null : Boolean.parseBoolean(String.valueOf(v).trim());
    }

    /** A JSON object built field by field: a whole number or a boolean as itself, any other value as its text. */
    private static final class Json {
        private final StringBuilder b = new StringBuilder();

        /** {@code name}'s value, unless {@code character} is the one the value names. */
        void nameUnless(long character, String name, Object value) {
            if (character == 0) {
                put(name, value);
            }
        }

        void put(String name, Object value) {
            b.append(b.isEmpty() ? "{" : ", ");
            string(name);
            b.append(": ");
            if (value == null) {
                b.append("null");
            } else if (value instanceof Integer || value instanceof Long || value instanceof Short || value instanceof Byte
                    || value instanceof Boolean) {
                b.append(value);
            } else {
                string(String.valueOf(value));
            }
        }

        private void string(String s) {
            b.append('"');
            for (int i = 0; i < s.length(); i++) {
                char ch = s.charAt(i);
                switch (ch) {
                    case '"' -> b.append("\\\"");
                    case '\\' -> b.append("\\\\");
                    case '\0' -> b.append('�');
                    default -> {
                        if (ch < 0x20) {
                            b.append(String.format("\\u%04x", (int) ch));
                        } else {
                            b.append(ch);
                        }
                    }
                }
            }
            b.append('"');
        }

        /** The object, or null when it has no field. */
        String orNull() {
            return b.isEmpty() ? null : b + "}";
        }

        String orEmpty() {
            return b.isEmpty() ? "{}" : b + "}";
        }
    }
}
