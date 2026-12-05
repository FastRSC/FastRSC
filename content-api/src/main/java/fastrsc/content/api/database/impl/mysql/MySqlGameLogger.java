package fastrsc.content.api.database.impl.mysql;

import fastrsc.content.api.Server;
import fastrsc.content.api.database.GameLogger;
import fastrsc.content.api.database.impl.mysql.queries.Query;

/**
 * Upstream's {@code MySqlGameLogger} (com/openrsc/server/database/impl/mysql/MySqlGameLogger.java), the world's game log
 * writer ({@code GameLogWriter}): a bounded queue that never throws into the game, written by its own thread.
 */
public final class MySqlGameLogger extends GameLogger {

    private final Server server;

    public MySqlGameLogger(Server server) {
        this.server = server;
    }

    /** MySqlGameLogger.java:93-101: what is queued, written before this returns. */
    @Override
    public void run() {
        server.engineWorld().gameLogs.flush();
    }

    /** MySqlGameLogger.java:128-133: the row queued for the writer; a null query throws as the queue's {@code add} does. */
    public void addQuery(Query query) {
        server.engineWorld().gameLogs.add(query.row());
    }
}
