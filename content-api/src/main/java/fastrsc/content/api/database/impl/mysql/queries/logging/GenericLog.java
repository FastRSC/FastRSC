package fastrsc.content.api.database.impl.mysql.queries.logging;

import fastrsc.content.api.database.impl.mysql.queries.Query;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import fastrsc.server.persist.GameLogRow;

/**
 * Upstream's {@code GenericLog} (database/impl/mysql/queries/logging/GenericLog.java): a {@code generic_logs} row, its
 * message as upstream writes it. A line about a player names its character as the row's actor, so a lookup by
 * character finds it; upstream's table holds the message alone (core.sql:182-190).
 */
public final class GenericLog extends Query {

    private final String message;
    private final long actor;

    public GenericLog(World world, String message) {
        this(world, null, message);
    }

    /** A line about {@code player}, null for none. */
    public GenericLog(World world, Player player, String message) {
        super(world.getServer().wallTime() / 1000);
        this.message = message;
        this.actor = player == null ? 0 : player.engine().databaseId;
    }

    /** GenericLog.java:19-25. */
    @Override
    public GameLogRow row() {
        return GameLogRow.of(GameLogRow.Table.GENERIC_LOGS, time, actor, 0, message);
    }
}
