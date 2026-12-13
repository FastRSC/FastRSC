package fastrsc.embeddedpg;

import io.zonky.test.db.postgres.embedded.EmbeddedPostgres;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;

/**
 * A TCP port for an embedded Postgres that no other embedded Postgres on this machine is given while it is held.
 *
 * <p>zonky's own choice of port binds port 0 and lets go of it, and the server binds it only after its {@code initdb},
 * seconds later: two JVMs starting at once can be given the same one. The second server then fails to start, and zonky,
 * which does not read {@code pg_ctl}'s status, takes the first one's answer for its own; that JVM's tests run on the
 * other's server until the other JVM stops it.
 *
 * <p>Here the port is a {@link HeldPort}, which no other JVM here is given while it is held. A server stopped and started
 * again keeps its port, so no other one starts on it in between. {@link #start} refuses a server that answers on the port
 * from another data directory than its own.
 */
public final class PostgresPort implements AutoCloseable {

    /** Where a test task's JVMs append their servers' logs, one file each: {@code -Dfastrsc.postgresLogs}. */
    public static final String LOGS_PROPERTY = "fastrsc.postgresLogs";

    private final HeldPort held;
    private final int port;

    private PostgresPort(HeldPort held) {
        this.held = held;
        this.port = held.number();
    }

    /**
     * A port held until {@link #close}, or until the JVM ends while it is still reachable: a lock's file the collector
     * takes lets go of it.
     */
    public static PostgresPort take() {
        return new PostgresPort(HeldPort.take());
    }

    public int number() {
        return port;
    }

    /**
     * {@code builder}'s server started on this port with its data in {@code data}, its log appended to
     * {@code <-Dfastrsc.postgresLogs>/<log>.log} when the property is set.
     *
     * @throws IllegalStateException when the server that answers on the port is not the one on {@code data}, which is
     *     then stopped
     */
    public EmbeddedPostgres start(EmbeddedPostgres.Builder builder, Path data, String log) throws IOException {
        String logs = System.getProperty(LOGS_PROPERTY);
        if (logs != null) {
            Path file = Files.createDirectories(Path.of(logs)).resolve(log + ".log");
            builder.setOutputRedirector(ProcessBuilder.Redirect.appendTo(file.toFile()))
                    .setErrorRedirector(ProcessBuilder.Redirect.appendTo(file.toFile()))
                    // Passed through pg_ctl's shell: no space, bracket or bar.
                    .setServerConfig("log_line_prefix", "%m:%p:");
        }
        EmbeddedPostgres server = builder.setPort(port).setDataDirectory(data).start();
        String answering;
        try (Connection c = server.getPostgresDatabase().getConnection(); Statement s = c.createStatement();
                ResultSet rs = s.executeQuery("SHOW data_directory")) {
            rs.next();
            answering = rs.getString(1);
        } catch (SQLException e) {
            server.close();
            throw new IllegalStateException("the Postgres on port " + port + " does not answer", e);
        }
        if (!Files.isSameFile(Path.of(answering), data)) {
            server.close();
            throw new IllegalStateException("the Postgres answering on port " + port + " runs on " + answering + ", not on "
                    + data + ": another server holds the port");
        }
        return server;
    }

    /** Lets go of the port, for another server to take once this one is stopped. */
    @Override
    public void close() {
        held.close();
    }
}
