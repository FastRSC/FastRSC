package fastrsc.embeddedpg;

import io.zonky.test.db.postgres.embedded.EmbeddedPostgres;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.nio.channels.FileChannel;
import java.nio.channels.FileLock;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ThreadLocalRandom;

/**
 * A TCP port for an embedded Postgres that no other embedded Postgres on this machine is given while it is held.
 *
 * <p>zonky's own choice of port binds port 0 and lets go of it, and the server binds it only after its {@code initdb},
 * seconds later: two JVMs starting at once can be given the same one. The second server then fails to start, and zonky,
 * which does not read {@code pg_ctl}'s status, takes the first one's answer for its own; that JVM's tests run on the
 * other's server until the other JVM stops it.
 *
 * <p>Here the ports come from below Linux's ephemeral range (32768 and up by default), where no port the kernel hands
 * out for {@code bind(0)} or an outgoing connection lands, and each is held by a lock on a file of its own in a
 * directory every JVM here shares, which the system lets go of when the JVM ends, however it ends. A port something
 * else listens on is passed over. A server stopped and started again keeps its port, so no other one starts on it in
 * between. {@link #start} refuses a server that answers on the port from another data directory than its own.
 */
public final class PostgresPort implements AutoCloseable {

    /** Where a test task's JVMs append their servers' logs, one file each: {@code -Dfastrsc.postgresLogs}. */
    public static final String LOGS_PROPERTY = "fastrsc.postgresLogs";

    private static final int FIRST = 20000;
    private static final int COUNT = 12000;

    /** This JVM's ports: a second channel on a lock file this JVM holds would let go of its lock when closed. */
    private static final Set<Integer> HELD = ConcurrentHashMap.newKeySet();

    private final int port;
    private final FileChannel channel;
    private final FileLock lock;

    private PostgresPort(int port, FileChannel channel, FileLock lock) {
        this.port = port;
        this.channel = channel;
        this.lock = lock;
    }

    /**
     * A port held until {@link #close}, or until the JVM ends while it is still reachable: a lock's file the collector
     * takes lets go of it. The search starts from a random port, so that JVMs starting together do not queue.
     */
    public static PostgresPort take() {
        Path dir = Path.of(System.getProperty("java.io.tmpdir"), "fastrsc-postgres-ports");
        try {
            Files.createDirectories(dir);
            int start = ThreadLocalRandom.current().nextInt(COUNT);
            for (int i = 0; i < COUNT; i++) {
                int port = FIRST + (start + i) % COUNT;
                if (!HELD.add(port)) {
                    continue;
                }
                PostgresPort held = hold(dir, port);
                if (held != null) {
                    return held;
                }
                HELD.remove(port);
            }
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        throw new IllegalStateException("no port free for a Postgres in " + FIRST + " to " + (FIRST + COUNT - 1));
    }

    private static PostgresPort hold(Path dir, int port) throws IOException {
        FileChannel channel = FileChannel.open(dir.resolve(port + ".lock"), StandardOpenOption.CREATE, StandardOpenOption.WRITE);
        FileLock lock;
        try {
            lock = channel.tryLock();
        } catch (IOException | RuntimeException e) {
            channel.close();
            throw e;
        }
        if (lock == null) {
            channel.close();
            return null;
        }
        if (!free(port)) {
            lock.release();
            channel.close();
            return null;
        }
        return new PostgresPort(port, channel, lock);
    }

    /** Whether nothing listens on the port, on any address: Postgres binds it on {@code localhost}'s, as here reused. */
    private static boolean free(int port) {
        try (ServerSocket s = new ServerSocket()) {
            s.setReuseAddress(true);
            s.bind(new InetSocketAddress(port));
            return true;
        } catch (IOException e) {
            return false;
        }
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
        try {
            lock.release();
            channel.close();
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        } finally {
            HELD.remove(port);
        }
    }
}
