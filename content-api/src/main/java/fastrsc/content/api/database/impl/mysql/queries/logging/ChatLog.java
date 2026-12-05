package fastrsc.content.api.database.impl.mysql.queries.logging;

import fastrsc.content.api.database.impl.mysql.queries.Query;
import fastrsc.content.api.model.world.World;
import fastrsc.server.persist.GameLogRow;

/**
 * Upstream's {@code ChatLog} (database/impl/mysql/queries/logging/ChatLog.java): a {@code chat_logs} row. A null world
 * throws, as upstream's read of its config does (ChatLog.java:14-15).
 */
public final class ChatLog extends Query {

    private final String sender;
    private final String message;
    /** The sender's character where a player by the name is online here, else 0 and the name alone. */
    private final long senderId;

    public ChatLog(World world, String sender, String message) {
        super(world.getServer().wallTime() / 1000);
        this.sender = sender;
        this.message = message;
        fastrsc.server.model.player.Player online = world.engine().onlineByName(sender);
        this.senderId = online == null ? 0 : online.databaseId;
    }

    /** ChatLog.java:21-28. */
    @Override
    public GameLogRow row() {
        return GameLogRow.of(GameLogRow.Table.CHAT_LOGS, time, senderId, 0, sender, message);
    }
}
