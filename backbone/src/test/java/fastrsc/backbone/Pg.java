package fastrsc.backbone;

import fastrsc.backbone.testing.TestPostgres;
import io.zonky.test.db.postgres.embedded.EmbeddedPostgres;
import java.sql.Connection;
import java.sql.SQLException;
import java.sql.Statement;
import java.time.Duration;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * The test JVM's embedded Postgres ({@link TestPostgres}), and a fresh empty database per test on it, migrated by
 * {@link Database#open}.
 */
public final class Pg {

    private static final AtomicInteger SEQ = new AtomicInteger();

    private Pg() {}

    public static EmbeddedPostgres server() {
        return TestPostgres.server();
    }

    /** A new empty database on the server: its JDBC URL. */
    public static String fresh() {
        String name = "t" + ProcessHandle.current().pid() + "_" + SEQ.incrementAndGet();
        try (Connection c = server().getPostgresDatabase().getConnection(); Statement s = c.createStatement()) {
            s.execute("CREATE DATABASE " + name);
        } catch (SQLException e) {
            throw new IllegalStateException(e);
        }
        return url(server().getPort(), name);
    }

    public static String url(int port, String database) {
        return "jdbc:postgresql://localhost:" + port + "/" + database;
    }

    /** The database at {@code url}, migrated, with a small pool that gives up on a lost server within seconds. */
    public static Database open(String url, String name) {
        return Database.open(Database.Config.of(url, "postgres", null, name).withPool(4)
                .withTimeouts(Duration.ofSeconds(2), Duration.ofSeconds(10)));
    }

    /** Runs {@code sql} on {@code url} as the test, outside any world. */
    public static void exec(String url, String sql) {
        try (Connection c = new org.postgresql.Driver().connect(url, props()); Statement s = c.createStatement()) {
            s.execute(sql);
        } catch (SQLException e) {
            throw new IllegalStateException(e);
        }
    }

    /** The first column of the first row of {@code sql}, as a long. */
    public static long one(String url, String sql) {
        try (Connection c = new org.postgresql.Driver().connect(url, props()); Statement s = c.createStatement();
                var rs = s.executeQuery(sql)) {
            if (!rs.next()) {
                throw new IllegalStateException("no row: " + sql);
            }
            return rs.getLong(1);
        } catch (SQLException e) {
            throw new IllegalStateException(e);
        }
    }

    /** The first column of the first row of {@code sql}, as text; null for SQL's null. */
    public static String text(String url, String sql) {
        try (Connection c = new org.postgresql.Driver().connect(url, props()); Statement s = c.createStatement();
                var rs = s.executeQuery(sql)) {
            if (!rs.next()) {
                throw new IllegalStateException("no row: " + sql);
            }
            return rs.getString(1);
        } catch (SQLException e) {
            throw new IllegalStateException(e);
        }
    }

    private static java.util.Properties props() {
        java.util.Properties p = new java.util.Properties();
        p.setProperty("user", "postgres");
        return p;
    }
}
