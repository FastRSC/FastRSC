package fastrsc.backbone;


import ch.vorburger.exec.ManagedProcessException;
import ch.vorburger.mariadb4j.DB;
import ch.vorburger.mariadb4j.DBConfiguration;
import ch.vorburger.mariadb4j.DBConfigurationBuilder;
import fastrsc.testing.TestInputs;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.channels.FileChannel;
import java.nio.channels.FileLock;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.sql.Connection;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.Comparator;
import java.util.Properties;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.stream.Stream;

/**
 * One embedded MariaDB per test JVM (MariaDB4j, the server's binaries from Maven Central), kept small as {@link Pg}'s
 * Postgres is, and a fresh database per test on it. Its files are under {@code backbone.mariadbDir}: the binaries,
 * unpacked by the first JVM that needs them and kept, and each JVM's data, removed when it exits. MariaDB4j's binaries
 * are linux-amd64 only; elsewhere {@code backbone.mariadbBase} names an installed MariaDB of the same version, laid out
 * as MariaDB4j runs one ({@code bin/mysqld}, {@code bin/mariadb-install-db}), and without one the tests skip.
 */
public final class MariaDb {

    private static final String VERSION = "11.4.5";
    private static final AtomicInteger SEQ = new AtomicInteger();
    private static DB server;
    private static int port;

    private MariaDb() {}

    private static Path root() {
        return Path.of(System.getProperty("backbone.mariadbDir"));
    }

    public static synchronized DB server() {
        if (server != null) {
            return server;
        }
        String installed = System.getProperty("backbone.mariadbBase", "");
        TestInputs.require("backbone.mariadbBase", !installed.isEmpty() || "amd64".equals(System.getProperty("os.arch")),
                "MariaDB4j ships linux-amd64 binaries only: give -Pbackbone.mariadbBase=<an installed MariaDB 11.4>");
        if (!installed.isEmpty() && !Files.isExecutable(Path.of(installed, "bin/mysqld"))) {
            throw new IllegalStateException("-Pbackbone.mariadbBase names " + installed + ", which holds no bin/mysqld");
        }
        Path root = root();
        long pid = ProcessHandle.current().pid();
        Path base = installed.isEmpty() ? root.resolve("base-" + VERSION) : Path.of(installed);
        Path data = root.resolve("data-" + pid);
        Path tmp = root.resolve("tmp-" + pid);
        try {
            Files.createDirectories(root);
            removeStale(root);
            DBConfigurationBuilder b = DBConfigurationBuilder.newBuilder()
                    .setPort(0)
                    .setBaseDir(base.toFile())
                    .setDataDir(data.toFile())
                    .setTmpDir(tmp.toString())
                    .setSocket(root.resolve("s-" + pid + ".sock").toString())
                    .setDeletingTemporaryBaseAndDataDirsOnShutdown(false)
                    // The box's memory is shared: a small buffer pool, nothing that only a busy server needs.
                    .addArg("--innodb-buffer-pool-size=64M")
                    .addArg("--innodb-log-file-size=16M")
                    .addArg("--innodb-flush-log-at-trx-commit=0")
                    .addArg("--performance-schema=OFF")
                    .addArg("--key-buffer-size=4M")
                    .addArg("--aria-pagecache-buffer-size=8M")
                    .addArg("--max-connections=32")
                    .addArg("--skip-log-bin")
                    .addArg("--skip-name-resolve")
                    // Without a certificate the server makes one at each start, an RSA key on its bundled wolfSSL: 1 to
                    // 17 s on a runner, a median of 5, and past MariaDB4j's 30 s start limit on a busier one. No
                    // connection here uses TLS, as upstream's do not (MySQLDatabaseConnection.java:40-41).
                    .addArg("--skip-ssl");
            try (FileChannel lock = FileChannel.open(root.resolve("unpack.lock"), StandardOpenOption.CREATE, StandardOpenOption.WRITE)) {
                FileLock held = lock.lock();
                try {
                    // Unpacked once: a JVM running the binaries holds them open, so they are never written again.
                    boolean unpacked = !installed.isEmpty() || Files.isExecutable(base.resolve("bin/mariadbd"));
                    b.setUnpackingFromClasspath(!unpacked);
                    DB db = DB.newEmbeddedDB(b.build());
                    db.start();
                    port = db.getConfiguration().getPort();
                    server = db;
                } finally {
                    held.release();
                }
            }
        } catch (ManagedProcessException e) {
            throw new IllegalStateException(e);
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        DB s = server;
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            try {
                s.stop();
            } catch (ManagedProcessException ignored) {
                // the JVM is going anyway
            }
            delete(data);
            delete(tmp);
        }));
        return server;
    }

    /** The data of JVMs that ended without their shutdown hook. */
    private static void removeStale(Path root) throws IOException {
        try (Stream<Path> dirs = Files.list(root)) {
            for (Path d : dirs.toList()) {
                String n = d.getFileName().toString();
                if (n.startsWith("data-") || n.startsWith("tmp-")) {
                    long pid = Long.parseLong(n.substring(n.indexOf('-') + 1));
                    if (ProcessHandle.of(pid).isEmpty()) {
                        delete(d);
                    }
                }
            }
        }
    }

    private static void delete(Path dir) {
        if (!Files.exists(dir)) {
            return;
        }
        try (Stream<Path> all = Files.walk(dir)) {
            for (Path p : all.sorted(Comparator.reverseOrder()).toList()) {
                Files.deleteIfExists(p);
            }
        } catch (IOException ignored) {
            // what is left is removed by the next JVM's start
        }
    }

    /** A new empty database whose default character set is {@code charset}, the server's for null: its name. */
    public static String fresh(String charset) {
        server();
        String name = "t" + ProcessHandle.current().pid() + "_" + SEQ.incrementAndGet();
        try (Connection c = connect(""); Statement s = c.createStatement()) {
            s.execute("CREATE DATABASE `" + name + "`" + (charset == null ? "" : " CHARACTER SET " + charset));
        } catch (SQLException e) {
            throw new IllegalStateException(e);
        }
        return name;
    }

    /** The JDBC URL of {@code database} as upstream connects (MySQLDatabaseConnection.java:40-41). */
    public static String url(String database) {
        server();
        return "jdbc:mysql://127.0.0.1:" + port + "/" + database + "?useSSL=false&serverTimezone=UTC";
    }

    /** The server's user: its grants are off, so any password does. */
    public static final String USER = "root";

    public static Connection connect(String database) throws SQLException {
        Properties p = new Properties();
        p.setProperty("user", USER);
        p.setProperty("password", "");
        return new com.mysql.cj.jdbc.Driver().connect(url(database), p);
    }

    /**
     * Runs {@code script} on {@code database} through the server's own client, stopping at the first error. Not through
     * {@link DB#run}: its client asks for TLS by default, which the server here does not offer.
     */
    public static void source(String database, String script) {
        DBConfiguration c = server().getConfiguration();
        Path in = null;
        try {
            in = Files.createTempFile(c.getTmpDir().toPath(), "source-", ".sql");
            Files.writeString(in, script, StandardCharsets.UTF_8);
            ProcessBuilder pb = new ProcessBuilder(c.getExecutable(DBConfiguration.Executable.Client).getPath(), "--no-defaults",
                    "--skip-ssl", "--default-character-set=utf8", "--socket=" + c.getSocket(), "-u", USER, "-D", database)
                    .redirectInput(in.toFile())
                    .redirectErrorStream(true);
            pb.environment().put(c.getOSLibraryEnvironmentVarName(), c.getLibDir().getPath());
            Process p = pb.start();
            String out = new String(p.getInputStream().readAllBytes(), StandardCharsets.UTF_8);
            if (p.waitFor() != 0) {
                throw new IllegalStateException("the client exited " + p.exitValue() + " on " + database + ": " + out);
            }
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IllegalStateException(e);
        } finally {
            if (in != null) {
                try {
                    Files.deleteIfExists(in);
                } catch (IOException ignored) {
                    // the JVM's tmp directory goes when it exits
                }
            }
        }
    }
}
