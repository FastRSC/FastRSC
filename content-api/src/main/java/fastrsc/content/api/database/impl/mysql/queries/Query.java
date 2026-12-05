package fastrsc.content.api.database.impl.mysql.queries;

import fastrsc.server.persist.GameLogRow;

/**
 * Upstream's {@code Query} (com/openrsc/server/database/impl/mysql/queries/Query.java): a log row, stamped in wall seconds
 * as it is made (Query.java:10-13), which {@code MySqlGameLogger} hands to the world's writer.
 */
public abstract class Query {

    protected final long time;

    protected Query(long time) {
        this.time = time;
    }

    /** The row its statement inserts ({@code prepareStatement}). */
    public abstract GameLogRow row();
}
