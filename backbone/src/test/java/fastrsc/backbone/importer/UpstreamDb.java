package fastrsc.backbone.importer;

import java.sql.SQLException;

/**
 * An upstream database a test seeds and the importer reads: upstream's SQLite schema ({@link UpstreamFixture}) or its
 * MySQL schema on MariaDB ({@link UpstreamMysql}). Seeds are written once for both: identifiers upstream's MySQL
 * reserves ({@code key}, {@code ignore}) quoted with backticks, which SQLite takes as well.
 */
public interface UpstreamDb {

    /** Runs each statement in order. */
    void exec(String... sql) throws SQLException;

    /** The reader on this database. */
    UpstreamSchema open() throws SQLException;
}
