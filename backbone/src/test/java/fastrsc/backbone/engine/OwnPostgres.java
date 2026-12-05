package fastrsc.backbone.engine;

import fastrsc.backbone.Pg;
import fastrsc.embeddedpg.PostgresPort;
import io.zonky.test.db.postgres.embedded.EmbeddedPostgres;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.SQLException;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.TimeUnit;

/**
 * A Postgres of the test's own, as small as the test JVM's shared one ({@code TestPostgres}), its data kept in a
 * directory so that it can be restarted on the same port, held for it throughout ({@link PostgresPort}): a fast
 * shutdown, which ends every connection and rolls back every open transaction, then a start on the same data; or a
 * crash, which loses what of the log was not yet written.
 * For a test that restarts the database under a world without touching the other tests' databases. Commits wait for
 * the log as the deployment's do ({@code deploy/postgresql.conf}, {@code synchronous_commit = on}), so a crash loses what
 * it loses there: the transactions that commit without waiting (the lazy autosaves, the heartbeats). The log is not
 * synced to the disk ({@code fsync = off}): a crash of the server's processes still loses only what they had not
 * written.
 */
final class OwnPostgres implements AutoCloseable {

    private final Path data;
    private final Map<String, String> settings;
    private final PostgresPort port = PostgresPort.take();
    private EmbeddedPostgres server;

    OwnPostgres(Path data) throws IOException {
        this(data, Map.of());
    }

    /** @param settings server settings past this class's own, such as {@code wal_writer_delay} */
    OwnPostgres(Path data, Map<String, String> settings) throws IOException {
        this.data = data;
        this.settings = settings;
        start();
    }

    private void start() throws IOException {
        EmbeddedPostgres.Builder b = EmbeddedPostgres.builder()
                .setCleanDataDirectory(false)
                .setServerConfig("shared_buffers", "16MB")
                .setServerConfig("max_connections", "40")
                .setServerConfig("work_mem", "1MB")
                .setServerConfig("maintenance_work_mem", "8MB")
                .setServerConfig("fsync", "off")
                .setServerConfig("synchronous_commit", "on")
                .setServerConfig("full_page_writes", "off")
                .setServerConfig("max_wal_size", "64MB")
                .setServerConfig("checkpoint_timeout", "15min")
                .setServerConfig("autovacuum", "off")
                .setPGStartupWait(Duration.ofSeconds(60));
        settings.forEach(b::setServerConfig);
        server = port.start(b, data, ProcessHandle.current().pid() + "-" + port.number());
    }

    int port() {
        return port.number();
    }

    /** A new empty database: its JDBC URL. */
    String fresh(String name) {
        try (Connection c = server.getPostgresDatabase().getConnection(); Statement s = c.createStatement()) {
            s.execute("CREATE DATABASE " + name);
        } catch (SQLException e) {
            throw new IllegalStateException(e);
        }
        return Pg.url(port.number(), name);
    }

    /** Stopped fast and started again on the same port and data. */
    synchronized void restart() throws IOException {
        server.close();
        start();
    }

    /**
     * A crash: every process of the server killed at once ({@code SIGKILL}), so what of the log was still in its buffers
     * is lost, then a start on the same port and data, which recovers from the log on disk. The postmaster is stopped
     * first, so that it starts no process while its children are listed; each child leads a session of its own, so they
     * are killed one by one, not as the postmaster's process group.
     */
    synchronized void crash() throws IOException, InterruptedException {
        String postmaster = Files.readAllLines(data.resolve("postmaster.pid")).getFirst().trim();
        signal("STOP", postmaster);
        Process children = new ProcessBuilder("pgrep", "-P", postmaster).start();
        List<String> all = new ArrayList<>(List.of(new String(children.getInputStream().readAllBytes()).trim().split("\\s+")));
        children.waitFor();
        all.removeIf(String::isEmpty);
        all.add(postmaster);
        signal("KILL", all.toArray(String[]::new));
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(30);
        while (all.stream().anyMatch(OwnPostgres::running)) {
            if (System.nanoTime() > deadline) {
                throw new IllegalStateException("the server's processes outlived their SIGKILL by 30 s");
            }
            Thread.sleep(20);
        }
        // Its stop finds no server, and lets go of the data directory's lock.
        server.close();
        start();
    }

    /** Whether the process runs: a zombie has let go of everything, the shared memory too. */
    private static boolean running(String pid) {
        try {
            String stat = Files.readString(Path.of("/proc", pid, "stat"));
            return stat.charAt(stat.lastIndexOf(')') + 2) != 'Z';
        } catch (IOException gone) {
            return false;
        }
    }

    /**
     * The log's writer and the background writer stopped ({@code SIGSTOP}) until the next {@link #crash}: no commit that
     * does not wait for the log reaches it on its own, so the crash loses each one no commit that waits came after.
     */
    synchronized void holdTheLog() throws IOException, InterruptedException {
        for (String type : new String[] {"walwriter", "background writer"}) {
            long pid;
            try (Connection c = server.getPostgresDatabase().getConnection(); Statement s = c.createStatement();
                    var rs = s.executeQuery("SELECT pid FROM pg_stat_activity WHERE backend_type = '" + type + "'")) {
                if (!rs.next()) {
                    throw new IllegalStateException("no " + type + " process");
                }
                pid = rs.getLong(1);
            } catch (SQLException e) {
                throw new IllegalStateException(e);
            }
            signal("STOP", Long.toString(pid));
        }
    }

    private static void signal(String signal, String... targets) throws IOException, InterruptedException {
        List<String> command = new ArrayList<>(List.of("kill", "-" + signal, "--"));
        command.addAll(List.of(targets));
        Process kill = new ProcessBuilder(command).redirectErrorStream(true).start();
        String said = new String(kill.getInputStream().readAllBytes());
        if (kill.waitFor() != 0) {
            throw new IllegalStateException(String.join(" ", command) + ": " + said);
        }
    }

    @Override
    public synchronized void close() throws IOException {
        try {
            server.close();
        } finally {
            port.close();
        }
    }
}
