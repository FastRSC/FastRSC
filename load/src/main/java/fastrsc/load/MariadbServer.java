package fastrsc.load;

import ch.vorburger.exec.ManagedProcessException;
import ch.vorburger.mariadb4j.DB;
import ch.vorburger.mariadb4j.DBConfigurationBuilder;
import java.io.IOException;
import java.nio.channels.FileChannel;
import java.nio.channels.FileLock;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.TreeMap;
import java.util.stream.Stream;

/**
 * A MariaDB 11.4 server (MariaDB4j's binaries) configured as upstream's deployment runs one: {@code server/inc/my.cnf}
 * and {@code innodb.cnf} (skip-name-resolve, binary log off, {@code innodb_flush_method=littlesync}, native AIO off,
 * a 1 GB packet limit) and docker-compose.yml's {@code wait_timeout}; MariaDB's defaults otherwise, durable commits
 * ({@code innodb_flush_log_at_trx_commit=1}) among them. The buffer pool is set to {@code bufferPool}, which upstream's
 * deployment leaves at the default 128 MB.
 *
 * <p>The binaries are unpacked once under {@code $FASTRSC_DATA/mariadb}, beside and under the same lock as the backbone
 * tests' copy; with no FASTRSC_DATA, in the server's own directory.
 */
final class MariadbServer implements AutoCloseable {

    static final String USER = "root";
    private static final String VERSION = "11.4.5";

    private final DB db;
    final int port;
    final Path data;
    private final Path pidFile;

    private MariadbServer(DB db, int port, Path data, Path pidFile) {
        this.db = db;
        this.port = port;
        this.data = data;
        this.pidFile = pidFile;
    }

    static MariadbServer start(Path dir, int port, String bufferPool) throws IOException, ManagedProcessException {
        String volume = System.getenv("FASTRSC_DATA");
        Path root = volume == null || volume.isEmpty() ? dir.resolve("mariadb-binaries") : Path.of(volume, "mariadb");
        Files.createDirectories(root);
        Path base = root.resolve("base-" + VERSION);
        Path data = dir.resolve("mariadb-data");
        Path tmp = dir.resolve("mariadb-tmp");
        Files.createDirectories(tmp);
        Path pid = dir.resolve("mariadbd.pid");
        DBConfigurationBuilder b = DBConfigurationBuilder.newBuilder()
                .setPort(port)
                .setBaseDir(base.toFile())
                .setDataDir(data.toFile())
                .setTmpDir(tmp.toString())
                .setSocket(dir.resolve("mariadb.sock").toString())
                .setDeletingTemporaryBaseAndDataDirsOnShutdown(false)
                .addArg("--pid-file=" + pid)
                .addArg("--skip-name-resolve")
                .addArg("--skip-log-bin")
                .addArg("--innodb-flush-method=littlesync")
                .addArg("--innodb-use-native-aio=OFF")
                .addArg("--innodb-data-file-path=ibdata1:10M:autoextend")
                .addArg("--max-allowed-packet=1024M")
                .addArg("--wait-timeout=360000")
                .addArg("--innodb-buffer-pool-size=" + bufferPool)
                .addArg("--max-connections=64");
        DB db;
        try (FileChannel lock = FileChannel.open(root.resolve("unpack.lock"), StandardOpenOption.CREATE, StandardOpenOption.WRITE)) {
            FileLock held = lock.lock();
            try {
                b.setUnpackingFromClasspath(!Files.isExecutable(base.resolve("bin/mariadbd")));
                db = DB.newEmbeddedDB(b.build());
                db.start();
            } finally {
                held.release();
            }
        }
        return new MariadbServer(db, port, data, pid);
    }

    long pid() {
        try {
            return Long.parseLong(Files.readString(pidFile).trim());
        } catch (IOException | NumberFormatException e) {
            return -1;
        }
    }

    String url(String database) {
        return "jdbc:mysql://127.0.0.1:" + port + "/" + database + "?useSSL=false&serverTimezone=UTC&rewriteBatchedStatements=true";
    }

    Connection connect(String database) throws SQLException {
        Properties p = new Properties();
        p.setProperty("user", USER);
        p.setProperty("password", "");
        return new com.mysql.cj.jdbc.Driver().connect(url(database), p);
    }

    /** Runs {@code script} through the server's own client, as {@code make import-custom-mariadb} does. */
    void source(String database, String script) throws ManagedProcessException {
        db.run(script, USER, null, database);
    }

    /**
     * Upstream's schema in a new database, as its deployment makes one (Makefile:121-123, :139-148): the database in the
     * server's default character set, core.sql and the seven add-ons, then what the server's boot does
     * (Server.java:379-387): each patch in date order with {@code _PREFIX_} gone (no prefix, connections.conf:7), each
     * recorded in {@code db_patches} (JDBCPatchApplier.java:48-63, :90-104), so the server's own boot finds them run.
     */
    void createUpstreamSchema(String database, Path schemaDir) throws Exception {
        try (Connection c = connect(""); Statement s = c.createStatement()) {
            s.execute("CREATE DATABASE `" + database + "`");
        }
        Path mysql = schemaDir.resolve("mysql");
        source(database, read(mysql.resolve("core.sql")));
        for (String addon : List.of("add_auctionhouse.sql", "add_bank_presets.sql", "add_clans.sql", "add_equipment_tab.sql",
                "add_harvesting.sql", "add_npc_kill_counting.sql", "add_runecraft.sql")) {
            source(database, read(mysql.resolve("addons").resolve(addon)));
        }
        List<String> patches;
        try (Stream<Path> files = Files.list(mysql.resolve("patches"))) {
            patches = files.map(f -> f.getFileName().toString()).filter(n -> n.length() > 10 && n.endsWith(".sql")).sorted().toList();
        }
        for (String patch : patches) {
            source(database, read(mysql.resolve("patches").resolve(patch)).replace("_PREFIX_", ""));
        }
        try (Connection c = connect(database); Statement s = c.createStatement()) {
            for (String patch : patches) {
                s.executeUpdate("INSERT INTO db_patches VALUES ('" + patch + "', CURRENT_DATE)");
            }
        }
    }

    private static String read(Path f) throws IOException {
        return Files.readString(f, StandardCharsets.UTF_8);
    }

    /** {@code SHOW GLOBAL STATUS}, the numeric ones. */
    Map<String, Long> status() throws SQLException {
        Map<String, Long> out = new TreeMap<>();
        try (Connection c = connect(""); Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SHOW GLOBAL STATUS")) {
            while (rs.next()) {
                try {
                    out.put(rs.getString(1), Long.parseLong(rs.getString(2)));
                } catch (NumberFormatException e) {
                    // not a counter
                }
            }
        }
        return out;
    }

    @Override
    public void close() throws ManagedProcessException {
        db.stop();
    }
}
