package fastrsc.backbone;

import fastrsc.embeddedpg.PostgresPort;
import io.zonky.test.db.postgres.embedded.EmbeddedPostgres;
import java.io.IOException;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.SQLException;
import java.sql.Statement;
import java.time.Duration;

/**
 * An embedded Postgres of a test's own, on one data directory and one port held for it throughout ({@link PostgresPort}),
 * that the test stops and starts again under the worlds using it: an outage of the database itself, every client's
 * connection lost at once.
 */
public final class RestartablePostgres implements AutoCloseable {

    private final Path data;
    private final PostgresPort port = PostgresPort.take();
    private EmbeddedPostgres server;

    public RestartablePostgres(Path data) throws IOException {
        this.data = data;
        start();
    }

    public synchronized void start() throws IOException {
        server = port.start(EmbeddedPostgres.builder()
                .setCleanDataDirectory(false)
                .setServerConfig("shared_buffers", "16MB")
                .setServerConfig("max_connections", "60")
                .setServerConfig("fsync", "off")
                .setServerConfig("synchronous_commit", "off")
                .setServerConfig("autovacuum", "off")
                .setPGStartupWait(Duration.ofSeconds(60)),
                data, ProcessHandle.current().pid() + "-" + port.number());
    }

    /** A fast shutdown: every connection is cut, and nothing answers on the port until {@link #start}. */
    public synchronized void stop() throws IOException {
        server.close();
        server = null;
    }

    /** A new empty database on the server: its JDBC URL. */
    public String fresh(String name) {
        try (Connection c = server.getPostgresDatabase().getConnection(); Statement s = c.createStatement()) {
            s.execute("CREATE DATABASE " + name);
        } catch (SQLException e) {
            throw new IllegalStateException(e);
        }
        return Pg.url(port.number(), name);
    }

    @Override
    public synchronized void close() throws IOException {
        try {
            if (server != null) {
                server.close();
            }
        } finally {
            port.close();
        }
    }
}
