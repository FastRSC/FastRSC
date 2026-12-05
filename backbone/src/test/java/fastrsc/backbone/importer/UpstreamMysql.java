package fastrsc.backbone.importer;

import fastrsc.backbone.MariaDb;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;

/**
 * An upstream MySQL database on {@link MariaDb}, made the way upstream's own deployment makes one:
 * <ol>
 *   <li>the database with the server's default character set ({@code make create-mariadb}, Makefile:121-123), which is
 *       latin1 on MariaDB 11.4, so the tables core.sql gives no character set ({@code ironman}, {@code db_patches}) are
 *       latin1;
 *   <li>core.sql and the add-ons through the server's client ({@code make import-custom-mariadb}, Makefile:139-148);
 *   <li>then what the server's boot does (Server.java:379-387): each patch in date order with {@code _PREFIX_} replaced
 *       by the table prefix (PatchApplier.java:49-64, JDBCPatchApplier.java:90-104), run as a script that stops at its
 *       first error, and each recorded in {@code db_patches} with the day it ran (JDBCPatchApplier.java:48-63).
 * </ol>
 * The prefix is upstream's default, none (connections.conf:7). core.sql names its tables without one, and leaves a
 * table named {@code _PREFIX_ironman} (core.sql:562-569) beside the {@code ironman} its patch then makes.
 */
public final class UpstreamMysql implements UpstreamDb {

    static final List<String> ADDONS = List.of("add_auctionhouse.sql", "add_bank_presets.sql", "add_clans.sql", "add_equipment_tab.sql",
            "add_harvesting.sql", "add_npc_kill_counting.sql", "add_runecraft.sql");

    /** The day the patches are recorded as run, as markPatchExecuted writes {@code LocalDate.now()}. */
    static final String PATCHED_ON = "2026-11-14";

    final String database;
    final String prefix;

    private UpstreamMysql(String database, String prefix) {
        this.database = database;
        this.prefix = prefix;
    }

    /** A new database: the schema, its add-ons and patches, and no accounts. */
    public static UpstreamMysql create() {
        String name = MariaDb.fresh(null);
        Path dir = UpstreamFixture.schemaDir().resolve("mysql");
        MariaDb.source(name, read(dir.resolve("core.sql")));
        for (String addon : ADDONS) {
            MariaDb.source(name, read(dir.resolve("addons").resolve(addon)));
        }
        List<String> patches;
        try (Stream<Path> files = Files.list(dir.resolve("patches"))) {
            patches = files.map(f -> f.getFileName().toString()).filter(n -> n.length() > 10 && n.contains(".sql")).sorted().toList();
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        for (String patch : patches) {
            MariaDb.source(name, read(dir.resolve("patches").resolve(patch)).replace("_PREFIX_", ""));
        }
        UpstreamMysql db = new UpstreamMysql(name, "");
        try {
            for (String patch : patches) {
                db.exec("INSERT INTO db_patches VALUES ('" + patch + "', '" + PATCHED_ON + "')");
            }
        } catch (SQLException e) {
            throw new IllegalStateException(e);
        }
        return db;
    }

    private static String read(Path file) {
        try {
            return Files.readString(file, StandardCharsets.UTF_8);
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    /**
     * This database's tables renamed with {@code prefix}, as a server whose {@code db_table_prefix} names them so reads
     * them (MySqlQueries.java:43): every table, the one core.sql already calls {@code _PREFIX_ironman} too.
     */
    public UpstreamMysql prefixed(String to) throws SQLException {
        List<String> tables = new ArrayList<>();
        try (Connection c = MariaDb.connect(database); Statement s = c.createStatement();
                ResultSet rs = s.executeQuery("SHOW TABLES")) {
            while (rs.next()) {
                tables.add(rs.getString(1));
            }
        }
        List<String> renames = new ArrayList<>();
        for (String t : tables) {
            renames.add("RENAME TABLE `" + t + "` TO `" + to + t.substring(prefix.length()) + "`");
        }
        exec(renames.toArray(String[]::new));
        return new UpstreamMysql(database, to);
    }

    /** The JDBC URL as an upstream server's conf names it (MySQLDatabaseConnection.java:40-41). */
    public String url() {
        return MariaDb.url(database) + "&autoReconnect=true&rewriteBatchedStatements=true";
    }

    @Override
    public void exec(String... sql) throws SQLException {
        try (Connection c = MariaDb.connect(database); Statement s = c.createStatement()) {
            for (String q : sql) {
                s.executeUpdate(q);
            }
        }
    }

    @Override
    public UpstreamSchema open() throws SQLException {
        return UpstreamSchema.mysql(url(), MariaDb.USER, "", prefix);
    }
}
