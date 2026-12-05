package fastrsc.harness.deployment;

import fastrsc.embeddedpg.PostgresPort;
import io.zonky.test.db.postgres.embedded.EmbeddedPostgres;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.sql.Connection;
import java.sql.SQLException;
import java.sql.Statement;
import java.time.Duration;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * An embedded Postgres for replays and a deployment's recording, kept small (the box's memory is shared): durability
 * off, since nothing outlives the run. A deployment's run takes a fresh database on it, since its rows replay only from
 * an empty schema; a world replayed alone makes its own ({@link fastrsc.harness.replay.StoreServer}). Each on a port of its
 * own ({@link PostgresPort}).
 */
public final class LocalPostgres implements AutoCloseable {

    private static final AtomicInteger SEQ = new AtomicInteger();

    private final PostgresPort port;
    private final EmbeddedPostgres server;

    private LocalPostgres(PostgresPort port, EmbeddedPostgres server) {
        this.port = port;
        this.server = server;
    }

    public static LocalPostgres start() {
        PostgresPort port = PostgresPort.take();
        try {
            // deploy/postgresql.conf's checkpoint_timeout; its shared_buffers and max_wal_size kept small, and its lz4 left
            // out: zonky's binaries have only pglz, already TOAST's default, and with full_page_writes off few page images
            // are left to compress.
            return new LocalPostgres(port, port.start(EmbeddedPostgres.builder()
                    .setServerConfig("shared_buffers", "64MB")
                    .setServerConfig("max_connections", "100")
                    .setServerConfig("work_mem", "1MB")
                    .setServerConfig("maintenance_work_mem", "8MB")
                    .setServerConfig("fsync", "off")
                    .setServerConfig("synchronous_commit", "off")
                    .setServerConfig("full_page_writes", "off")
                    .setServerConfig("max_wal_size", "128MB")
                    .setServerConfig("checkpoint_timeout", "15min")
                    .setServerConfig("autovacuum", "off")
                    .setPGStartupWait(Duration.ofSeconds(60)),
                    Files.createTempDirectory("epg"), ProcessHandle.current().pid() + "-" + port.number()));
        } catch (IOException e) {
            port.close();
            throw new UncheckedIOException(e);
        } catch (RuntimeException e) {
            port.close();
            throw e;
        }
    }

    /** A new empty database: its JDBC URL, for the user {@link #user}. */
    public String fresh(String prefix) {
        String name = prefix + "_" + ProcessHandle.current().pid() + "_" + SEQ.incrementAndGet();
        try (Connection c = server.getPostgresDatabase().getConnection(); Statement s = c.createStatement()) {
            s.execute("CREATE DATABASE " + name);
        } catch (SQLException e) {
            throw new IllegalStateException(e);
        }
        return "jdbc:postgresql://localhost:" + server.getPort() + "/" + name;
    }

    /** The server's own {@code postgres} database. */
    public String url() {
        return "jdbc:postgresql://" + host() + "/postgres";
    }

    /** The server's host and port. */
    public String host() {
        return "localhost:" + server.getPort();
    }

    public String user() {
        return "postgres";
    }

    @Override
    public void close() {
        try {
            server.close();
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        } finally {
            port.close();
        }
    }
}
