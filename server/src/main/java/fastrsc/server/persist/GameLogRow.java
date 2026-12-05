package fastrsc.server.persist;

import java.util.List;

/**
 * One row of upstream's game logs (mysql/core.sql), which upstream's logger thread inserts (MySqlGameLogger.java:93-120):
 * the table, the time upstream stamps as the query is made (Query.java:13-15, seconds, on the wall clock), the
 * characters it is about where the engine knows them, and upstream's columns in {@link Table#columns} order. The store
 * adds the world it was written on.
 *
 * @param actor the store's id of the character the row is by (the sender, the first trader, the staff member, the
 *     reporter, the player a line is about): its {@code databaseId}; 0 where no character is known
 * @param target likewise the character it is to or about (the receiver, the second trader, the affected or reported
 *     player); 0 where none is, or where a typed name names no character online here, whose name the values keep
 */
public record GameLogRow(Table table, long time, long actor, long target, List<Object> values) {

    /**
     * Upstream's tables and the columns its queries fill (queries/logging/*.java), each with the kind
     * {@code game_logs} names it by.
     */
    public enum Table {
        CHAT_LOGS("chat", "chat_logs", "sender", "message"),
        PRIVATE_MESSAGE_LOGS("private_messages", "private_message_logs", "sender", "message", "reciever"),
        TRADE_LOGS("trades", "trade_logs", "player1", "player2", "player1_items", "player2_items", "player1_ip", "player2_ip"),
        STAFF_LOGS("staff", "staff_logs", "staff_username", "action", "affected_player", "staff_x", "staff_y", "affected_x",
                "affected_y", "staff_ip", "affected_ip", "extra"),
        GENERIC_LOGS("generic", "generic_logs", "message"),
        LIVE_FEEDS("live_feed", "live_feeds", "username", "message"),
        DROPLOGS("drops", "droplogs", "itemID", "playerID", "dropAmount", "npcId"),
        GAME_REPORTS("reports", "game_reports", "reporter", "reported", "reason", "chatlog", "reporter_x", "reporter_y", "reported_x",
                "reported_y", "suggests_or_mutes", "tried_apply_action"),
        /**
         * Every staff command's use, a table of this server's ({@link fastrsc.server.staff.StaffAudit}), kept with upstream's
         * staff rows under their kind.
         */
        STAFF_COMMANDS("staff", "staff_commands", "staff_username", "group", "command", "arguments", "target", "staff_x", "staff_y",
                "result", "answer");

        public final String kind;
        public final String name;
        public final List<String> columns;

        Table(String kind, String name, String... columns) {
            this.kind = kind;
            this.name = name;
            this.columns = List.of(columns);
        }

        /** The tables of a {@code game_logs} kind, none for no kind. */
        public static java.util.Set<Table> ofKind(String kind) {
            java.util.Set<Table> out = java.util.EnumSet.noneOf(Table.class);
            for (Table t : values()) {
                if (t.kind.equals(kind)) {
                    out.add(t);
                }
            }
            return out;
        }
    }

    public GameLogRow {
        if (values.size() != table.columns.size()) {
            throw new IllegalArgumentException(table.name + " takes " + table.columns.size() + " values, not " + values.size());
        }
    }

    /** A row of the table at {@code time} seconds by and about the characters given (0 for none); a null value is the column's {@code NULL}. */
    public static GameLogRow of(Table table, long time, long actor, long target, Object... values) {
        return new GameLogRow(table, time, actor, target, java.util.Collections.unmodifiableList(java.util.Arrays.asList(values)));
    }
}
