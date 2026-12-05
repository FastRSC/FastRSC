package fastrsc.backbone.testing;

import fastrsc.backbone.Database;
import fastrsc.embeddedpg.PostgresPort;
import fastrsc.server.embed.Embedded;
import io.zonky.test.db.postgres.embedded.EmbeddedPostgres;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.time.Duration;

/**
 * One embedded Postgres per test JVM, kept small (the box's memory is shared), on a port of its own ({@link PostgresPort}),
 * started at first use and stopped as the JVM exits; and scratch databases on it, each the schema's template cloned
 * ({@link Database#scratch}).
 */
public final class TestPostgres {

    public static final String USER = "postgres";

    private static EmbeddedPostgres server;
    /** Held until the JVM ends: unreachable, its lock would go with the file it is on. */
    private static PostgresPort port;

    private TestPostgres() {}

    public static synchronized EmbeddedPostgres server() {
        if (server == null) {
            port = PostgresPort.take();
            try {
                // deploy/postgresql.conf's checkpoint_timeout; its shared_buffers and max_wal_size kept small, and its lz4
                // left out: zonky's binaries have only pglz, already TOAST's default, and with full_page_writes off few
                // page images are left to compress.
                server = port.start(EmbeddedPostgres.builder()
                        .setServerConfig("shared_buffers", "16MB")
                        .setServerConfig("max_connections", "80")
                        .setServerConfig("work_mem", "1MB")
                        .setServerConfig("maintenance_work_mem", "8MB")
                        .setServerConfig("fsync", "off")
                        .setServerConfig("synchronous_commit", "off")
                        .setServerConfig("full_page_writes", "off")
                        .setServerConfig("max_wal_size", "64MB")
                        .setServerConfig("checkpoint_timeout", "15min")
                        .setServerConfig("autovacuum", "off")
                        .setPGStartupWait(Duration.ofSeconds(60)),
                        Files.createTempDirectory("epg"), ProcessHandle.current().pid() + "-" + port.number());
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
            EmbeddedPostgres s = server;
            Runtime.getRuntime().addShutdownHook(new Thread(() -> {
                try {
                    s.close();
                } catch (IOException ignored) {
                    // the JVM is going anyway
                }
            }));
        }
        return server;
    }

    /** The server's host and port. */
    public static String host() {
        return "localhost:" + server().getPort();
    }

    /** The server's own {@code postgres} database, which scratch databases are made from. */
    public static String url() {
        return "jdbc:postgresql://" + host() + "/postgres";
    }

    /** {@code db}'s name on the server, what a world on its own's {@code store_database} names. */
    public static String name(Database.Config db) {
        return db.url().substring(db.url().lastIndexOf('/') + 1);
    }

    public static Database.Config config(String url, String name) {
        return Database.Config.of(url, USER, null, name).withPool(4).withTimeouts(Duration.ofSeconds(2), Duration.ofSeconds(10));
    }

    /** A new database holding the schema and nothing else. */
    public static Database.Config scratch(String name) {
        return Database.scratch(config(url(), name), "test");
    }

    /** Points every world {@link Embedded#start} boots at this server. */
    public static void forEmbedded() {
        System.setProperty(Embedded.STORE_PROPERTY, host());
        System.setProperty(Embedded.STORE_USER_PROPERTY, USER);
    }
}
