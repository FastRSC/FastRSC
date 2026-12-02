package fastrsc.backbone.importer;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.List;
import java.util.Properties;
import org.junit.jupiter.api.Assumptions;

/**
 * An upstream-schema SQLite database as the reference creates one at boot (SqliteGameDatabaseConnection.java: the whole
 * of database/sqlite/core.sqlite in one statement batch), then upstream's SQLite patches with an empty table prefix and
 * its add-ons, and a handful of accounts written the way upstream writes them.
 */
public final class UpstreamFixture {

    private UpstreamFixture() {}

    /** The reference's database directory (server/database), from the build; the test is skipped without it. */
    static Path schemaDir() {
        String dir = System.getProperty("backbone.upstreamDatabase");
        Assumptions.assumeTrue(dir != null && Files.isDirectory(Path.of(dir, "sqlite")), "needs -Pbackbone.upstreamDatabase");
        return Path.of(dir);
    }

    /** The SQLite database at {@code file}. */
    public record Sqlite(Path file) implements UpstreamDb {
        @Override
        public void exec(String... sql) throws SQLException {
            try (Connection c = connect(file); Statement s = c.createStatement()) {
                for (String q : sql) {
                    s.executeUpdate(q);
                }
            }
        }

        @Override
        public UpstreamSchema open() throws SQLException {
            return UpstreamSchema.sqlite(file);
        }
    }

    /** A new database at {@code file}: the schema, its patches and add-ons, and no accounts. */
    public static Sqlite create(Path file, boolean addons) throws IOException, SQLException {
        Path dir = schemaDir();
        try (Connection c = connect(file); Statement s = c.createStatement()) {
            s.executeUpdate(Files.readString(dir.resolve("sqlite/core.sqlite"), StandardCharsets.UTF_8));
            for (String patch : List.of("2021_05_11_add_db_patches.sql", "2023_02_01_former_names.sql")) {
                s.executeUpdate(Files.readString(dir.resolve("sqlite/patches/" + patch), StandardCharsets.UTF_8).replace("_PREFIX_", ""));
            }
            if (addons) {
                for (String addon : List.of("add_auctionhouse.sqlite", "add_bank_presets.sqlite", "add_clans.sqlite",
                        "add_equipment_tab.sqlite", "add_npc_kill_counting.sqlite")) {
                    s.executeUpdate(Files.readString(dir.resolve("sqlite/addons/" + addon), StandardCharsets.UTF_8));
                }
            }
        }
        return new Sqlite(file);
    }

    static Connection connect(Path file) throws SQLException {
        return new org.sqlite.JDBC().connect("jdbc:sqlite:" + file.toAbsolutePath(), new Properties());
    }

    /**
     * An account as upstream's registration and saves leave it (GameDatabase.java:352-400, PlayerService.savePlayer): the
     * players row, its three skills rows, then whatever {@code rows} adds. Registration writes each skill's start over
     * the schema's defaults, which differ: hits' experience is 4,616 on SQLite and 0 on MySQL once
     * 2021_03_14_xp_rollover.sql has run, and registration writes 4,000 (GameDatabase.java:388).
     */
    public static void account(UpstreamDb db, int id, String username, String extraColumns, String extraValues, String... rows)
            throws SQLException {
        String[] sql = new String[rows.length + 5];
        sql[0] = "INSERT INTO players (id, username, pass, creation_date, creation_ip" + extraColumns + ") VALUES (" + id + ", '"
                + username + "', '$2y$10$abcdefghijklmnopqrstuuJ5hU8eQ0UO4yWm2b1x0b5Zf6wJ6wX4e', 1600000000, '10.9.8.7'"
                + extraValues + ")";
        sql[1] = "INSERT INTO curstats (playerID) VALUES (" + id + ")";
        sql[2] = "INSERT INTO maxstats (playerID) VALUES (" + id + ")";
        sql[3] = "INSERT INTO experience (playerID) VALUES (" + id + ")";
        sql[4] = "UPDATE experience SET hits = 4000 WHERE playerID = " + id;
        System.arraycopy(rows, 0, sql, 5, rows.length);
        db.exec(sql);
    }
}
