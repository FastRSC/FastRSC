package fastrsc.load;

import fastrsc.backbone.Database;
import fastrsc.backbone.store.CacheKeys;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.login.Logins;
import fastrsc.server.persist.CharacterRow;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.function.UnaryOperator;

/**
 * fastrsc's store writes one at a time on an embedded Postgres configured as the bench's, autovacuum off and the tables
 * vacuumed after the first save so that each measure is the save's own: what one save costs in
 * statements, rows, WAL bytes and time, by what changed, for a bank of {@code --bank} slots. Each save is one transaction
 * as a lane's transaction of one character is ({@code PgCharacterStore.saveOne}): the character's row where its holder and
 * save sequence are the image's, the bank's row where the bank differs from the image as last written, then the commit.
 */
final class PersistMicro {

    private PersistMicro() {}

    static void run(Map<String, String> opts) throws Exception {
        Path out = Path.of(opts.get("out")).toAbsolutePath();
        Files.createDirectories(out);
        int bank = Integer.parseInt(opts.getOrDefault("bank", "1200"));
        int reps = Integer.parseInt(opts.getOrDefault("reps", "200"));
        Path scratch = Path.of(opts.getOrDefault("scratch", System.getProperty("user.home") + "/projects/openrsc/fastrsc-data/scratch/load-persist/db"))
                .resolve(out.getFileName().toString());
        Files.createDirectories(scratch);
        StringBuilder b = new StringBuilder("# One save on fastrsc's store, bank of " + bank + " slots, " + reps + " saves each\n\n");
        try (var pg = io.zonky.test.db.postgres.embedded.EmbeddedPostgres.builder()
                .setDataDirectory(scratch.resolve("pg")).setCleanDataDirectory(true)
                .setPort(Integer.parseInt(opts.getOrDefault("db-port", "43346")))
                .setServerConfig("shared_buffers", "256MB")
                .setServerConfig("synchronous_commit", "on")
                .setServerConfig("fsync", "on")
                .setServerConfig("full_page_writes", "on")
                .setServerConfig("shared_preload_libraries", "pg_stat_statements")
                .setServerConfig("pg_stat_statements.track", "all")
                .setServerConfig("pg_stat_statements.track_utility", "on")
                .setServerConfig("autovacuum", "off")
                .start()) {
            String url = pg.getJdbcUrl("postgres", "postgres");
            // The store's own connection settings (Database.properties): batches as multi-row inserts, statements prepared
            // on the server after three uses.
            java.util.Properties props = new java.util.Properties();
            props.setProperty("user", "postgres");
            props.setProperty("password", "");
            props.setProperty("prepareThreshold", "3");
            props.setProperty("reWriteBatchedInserts", "true");
            try (Database db = Database.open(Database.Config.of(url, "postgres", "", "micro"));
                    Connection c = new org.postgresql.Driver().connect(url, props)) {
                CacheKeys keys = new CacheKeys(db);
                // Every key the rows hold, in the dictionary before any save, so no measure holds a key's first write.
                keys.add(row("micro", 0).cache().keySet());
                try (Statement s = c.createStatement()) {
                    s.execute("CREATE EXTENSION IF NOT EXISTS pg_stat_statements");
                    s.execute("INSERT INTO realms (name) VALUES ('authentic') ON CONFLICT DO NOTHING");
                }
                short realm = PgCharacterStore.realmId(c, "authentic");
                c.setAutoCommit(false);
                b.append("| Save | Statements | Rows | WAL bytes | ms (mean) | What it wrote |\n|---|---|---|---|---|---|\n");
                List<long[]> ids = new ArrayList<>();
                for (int i = 0; i < reps; i++) {
                    ids.add(insert(c, realm, "micro" + i, keys));
                }
                c.commit();
                List<CharacterRow> rows = new ArrayList<>();
                for (int i = 0; i < reps; i++) {
                    rows.add(PersistAccounts.withId(row("micro" + i, bank), ids.get(i)[1]));
                }
                List<CharacterRow> stored = new ArrayList<>();
                for (int i = 0; i < reps; i++) {
                    stored.add(blank(rows.get(i)));
                }
                measure(b, c, keys, "the first save (everything new)", ids, stored, rows);
                stored = rows;
                c.setAutoCommit(true);
                try (Statement s = c.createStatement()) {
                    s.execute("VACUUM ANALYZE");
                }
                c.setAutoCommit(false);
                measure(b, c, keys, "nothing changed", ids, stored, stored);
                measure(b, c, keys, "the tile only", ids, stored, map(stored, r -> withTile(r, r.x() + 1)));
                stored = map(stored, r -> withTile(r, r.x() + 1));
                measure(b, c, keys, "one bank slot's amount", ids, stored, map(stored, r -> withBank(r, bank / 2)));
                stored = map(stored, r -> withBank(r, bank / 2));
                measure(b, c, keys, "one inventory slot's amount", ids, stored, map(stored, PersistMicro::withInventory));
                stored = map(stored, PersistMicro::withInventory);
                measure(b, c, keys, "one skill's experience", ids, stored, map(stored, PersistMicro::withXp));
                stored = map(stored, PersistMicro::withXp);
                measure(b, c, keys, "one cache key", ids, stored, map(stored, PersistMicro::withCache));
                stored = map(stored, PersistMicro::withCache);
                measure(b, c, keys, "a deposit (10 inventory slots out, 10 bank amounts up)", ids, stored, map(stored, PersistMicro::withDeposit));
                stored = map(stored, PersistMicro::withDeposit);
                measure(b, c, keys, "a refill (10 inventory slots in)", ids, stored, map(stored, PersistMicro::withRefill));
                stored = map(stored, PersistMicro::withRefill);
                read(b, c, keys, "the login's read (one statement)", reps);

                b.append("\n## The same saves without the bank's and presets' foreign keys\n\n");
                b.append("| Save | Statements | Rows | WAL bytes | ms (mean) | What it wrote |\n|---|---|---|---|---|---|\n");
                try (Statement s = c.createStatement()) {
                    for (String t : List.of("character_banks", "character_presets")) {
                        s.execute("ALTER TABLE " + t + " DROP CONSTRAINT " + t + "_character_id_fkey");
                    }
                }
                List<long[]> ids2 = new ArrayList<>();
                for (int i = 0; i < reps; i++) {
                    ids2.add(insert(c, realm, "nofk" + i, keys));
                }
                c.commit();
                List<CharacterRow> rows2 = new ArrayList<>();
                for (int i = 0; i < reps; i++) {
                    rows2.add(PersistAccounts.withId(row("nofk" + i, bank), ids2.get(i)[1]));
                }
                List<CharacterRow> stored2 = map(rows2, PersistMicro::blank);
                measure(b, c, keys, "the first save (everything new)", ids2, stored2, rows2);
                stored2 = rows2;
                vacuum(c);
                measure(b, c, keys, "one bank slot's amount", ids2, stored2, map(stored2, r -> withBank(r, bank / 2)));
                stored2 = map(stored2, r -> withBank(r, bank / 2));
                measure(b, c, keys, "a deposit (10 inventory slots out, 10 bank amounts up)", ids2, stored2, map(stored2, PersistMicro::withDeposit));
                stored2 = map(stored2, PersistMicro::withDeposit);
                measure(b, c, keys, "a refill (10 inventory slots in)", ids2, stored2, map(stored2, PersistMicro::withRefill));

                b.append("\n## Containers as one row each (a bytea of 13 bytes a slot), the containers' writes alone\n\n");
                b.append("| Save | Statements | Rows | WAL bytes | ms (mean) | What it wrote |\n|---|---|---|---|---|---|\n");
                try (Statement s = c.createStatement()) {
                    s.execute("CREATE TABLE micro_containers (character_id bigint NOT NULL REFERENCES characters ON DELETE CASCADE,"
                            + " container smallint NOT NULL, slots bytea NOT NULL, PRIMARY KEY (character_id, container))");
                }
                c.commit();
                List<CharacterRow> none = map(rows, PersistMicro::blank);
                containers(b, c, "the first save (every container new)", rows, none, rows);
                vacuum(c);
                List<CharacterRow> base = rows;
                containers(b, c, "one bank slot's amount", rows, base, map(base, r -> withBank(r, bank / 2)));
                base = map(base, r -> withBank(r, bank / 2));
                containers(b, c, "one inventory slot's amount", rows, base, map(base, PersistMicro::withInventory));
                base = map(base, PersistMicro::withInventory);
                containers(b, c, "a deposit (10 inventory slots out, 10 bank amounts up)", rows, base, map(base, PersistMicro::withDeposit));
                base = map(base, PersistMicro::withDeposit);
                containers(b, c, "a refill (10 inventory slots in)", rows, base, map(base, PersistMicro::withRefill));
                containersRead(b, c, "the containers' read (one statement)", rows);
            }
        }
        Files.writeString(out.resolve("report.md"), b.toString());
        System.out.println(b);
    }

    private static List<CharacterRow> map(List<CharacterRow> l, UnaryOperator<CharacterRow> f) {
        List<CharacterRow> out = new ArrayList<>(l.size());
        for (CharacterRow r : l) {
            out.add(f.apply(r));
        }
        return out;
    }

    /**
     * {account, character, save sequence}: the account, its free session, and a character with nothing in it but its head
     * ({@link #blank}), held by no world.
     */
    private static long[] insert(Connection c, short realm, String name, CacheKeys keys) throws SQLException {
        long account = PgCharacterStore.insertAccount(c, name, Logins.usernameToHash(name), "x", 10, 0, "127.0.0.1");
        long id = PgCharacterStore.insertCharacter(c, account, realm, blank(row(name, 0)), "127.0.0.1", false, keys);
        return new long[] {account, id, 0};
    }

    private static void measure(StringBuilder b, Connection c, CacheKeys keys, String what, List<long[]> ids,
            List<CharacterRow> before, List<CharacterRow> next) throws Exception {
        try (Statement s = c.createStatement()) {
            s.execute("SELECT pg_stat_statements_reset()");
        }
        c.commit();
        String lsn0 = lsn(c);
        long t0 = System.nanoTime();
        for (int i = 0; i < ids.size(); i++) {
            long[] id = ids.get(i);
            if (!PgCharacterStore.saveOne(c, id[0], 0, id[2], before.get(i), next.get(i), keys)) {
                throw new IllegalStateException("character " + id[1] + " not at save sequence " + id[2]);
            }
            c.commit();
            id[2]++;
        }
        long nanos = System.nanoTime() - t0;
        long walBytes;
        try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT pg_wal_lsn_diff(pg_current_wal_insert_lsn(), '"
                + lsn0 + "')")) {
            rs.next();
            walBytes = rs.getLong(1);
        }
        long calls = 0;
        long rows = 0;
        Map<String, long[]> by = new TreeMap<>();
        try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT calls, rows, wal_bytes, regexp_replace(query, '\\s+', ' ', 'g')"
                + " FROM pg_stat_statements WHERE query NOT LIKE '%pg_stat%' AND query NOT LIKE 'SELECT pg_%'")) {
            while (rs.next()) {
                String q = rs.getString(4);
                if (q.equals("COMMIT") || q.startsWith("BEGIN")) {
                    continue;
                }
                calls += rs.getLong(1);
                rows += rs.getLong(2);
                String key = q.length() > 60 ? q.substring(0, 60) : q;
                by.merge(key, new long[] {rs.getLong(1), rs.getLong(3)}, (x, y) -> new long[] {x[0] + y[0], x[1] + y[1]});
            }
        }
        c.commit();
        int n = ids.size();
        StringBuilder detail = new StringBuilder();
        for (Map.Entry<String, long[]> e : by.entrySet()) {
            detail.append(String.format("%s ×%.1f (%.0f B WAL); ", e.getKey().replace("|", "\\|"), (double) e.getValue()[0] / n,
                    (double) e.getValue()[1] / n));
        }
        b.append(String.format("| %s | %.1f | %.1f | %.0f | %.2f | %s |%n", what, (double) calls / n, (double) rows / n,
                (double) walBytes / n, nanos / 1e6 / n, detail));
    }

    private static void vacuum(Connection c) throws SQLException {
        c.commit();
        c.setAutoCommit(true);
        try (Statement s = c.createStatement()) {
            s.execute("VACUUM ANALYZE");
        }
        c.setAutoCommit(false);
    }

    /** The store's login read of every character, one statement each: time, rows and buffers a read. */
    private static void read(StringBuilder b, Connection c, CacheKeys keys, String what, int reps) throws Exception {
        try (Statement s = c.createStatement()) {
            s.execute("SELECT pg_stat_statements_reset()");
        }
        c.commit();
        c.setAutoCommit(true);
        long slots = 0;
        long t0 = System.nanoTime();
        for (int i = 0; i < reps; i++) {
            CharacterRow r = PgCharacterStore.readCharacter(c, "authentic", "micro" + i, keys);
            slots += r.inventory().size() + r.bank().size();
        }
        long nanos = System.nanoTime() - t0;
        c.setAutoCommit(false);
        long hits = 0;
        try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT sum(shared_blks_hit + shared_blks_read)"
                + " FROM pg_stat_statements WHERE query LIKE 'SELECT a.id, a.username%'")) {
            rs.next();
            hits = rs.getLong(1);
        }
        c.commit();
        b.append(String.format("| %s | 1.0 | %.0f item slots | 0 | %.2f | %.1f buffers a read |%n", what, (double) slots / reps,
                nanos / 1e6 / reps, (double) hits / reps));
    }

    /** {@code r}'s container {@code k} as one value: 13 bytes a slot, its index, item, amount and flags. */
    private static byte[] packed(List<CharacterRow.Slot> slots) {
        java.nio.ByteBuffer out = java.nio.ByteBuffer.allocate(slots.size() * 13);
        for (CharacterRow.Slot s : slots) {
            out.putInt(s.slot()).putInt(s.id()).putInt(s.amount()).put((byte) ((s.noted() ? 1 : 0) | (s.wielded() ? 2 : 0)));
        }
        return out.array();
    }

    private static List<List<CharacterRow.Slot>> containersOf(CharacterRow r) {
        return List.of(r.inventory(), r.equipment(), r.bank());
    }

    /** Each container that differs written whole as one row, one save a character, as a store of one row a container would. */
    private static void containers(StringBuilder b, Connection c, String what, List<CharacterRow> ids, List<CharacterRow> before,
            List<CharacterRow> next) throws Exception {
        try (Statement s = c.createStatement()) {
            s.execute("SELECT pg_stat_statements_reset()");
        }
        c.commit();
        String lsn0 = lsn(c);
        long t0 = System.nanoTime();
        long statements = 0;
        for (int i = 0; i < ids.size(); i++) {
            try (PreparedStatement p = c.prepareStatement("INSERT INTO micro_containers (character_id, container, slots) VALUES (?, ?, ?)"
                    + " ON CONFLICT (character_id, container) DO UPDATE SET slots = EXCLUDED.slots")) {
                int n = 0;
                for (int k = 0; k < 3; k++) {
                    List<CharacterRow.Slot> a = containersOf(before.get(i)).get(k);
                    List<CharacterRow.Slot> z = containersOf(next.get(i)).get(k);
                    if (a.equals(z)) {
                        continue;
                    }
                    p.setLong(1, ids.get(i).id());
                    p.setInt(2, k);
                    p.setBytes(3, packed(z));
                    p.addBatch();
                    n++;
                }
                if (n > 0) {
                    p.executeBatch();
                    statements++;
                }
            }
            c.commit();
        }
        long nanos = System.nanoTime() - t0;
        long walBytes;
        try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT pg_wal_lsn_diff(pg_current_wal_insert_lsn(), '"
                + lsn0 + "')")) {
            rs.next();
            walBytes = rs.getLong(1);
        }
        long rowsWritten = 0;
        try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT coalesce(sum(rows), 0) FROM pg_stat_statements"
                + " WHERE query LIKE 'INSERT INTO micro_containers%'")) {
            rs.next();
            rowsWritten = rs.getLong(1);
        }
        c.commit();
        int n = ids.size();
        b.append(String.format("| %s | %.1f | %.1f | %.0f | %.2f | the changed containers rewritten whole, commits included |%n", what,
                (double) statements / n, (double) rowsWritten / n, (double) walBytes / n, nanos / 1e6 / n));
    }

    private static void containersRead(StringBuilder b, Connection c, String what, List<CharacterRow> ids) throws Exception {
        c.commit();
        c.setAutoCommit(true);
        long t0 = System.nanoTime();
        long slots = 0;
        for (CharacterRow r : ids) {
            try (PreparedStatement p = c.prepareStatement("SELECT container, slots FROM micro_containers WHERE character_id = ?")) {
                p.setLong(1, r.id());
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        slots += rs.getBytes(2).length / 13;
                    }
                }
            }
        }
        long nanos = System.nanoTime() - t0;
        c.setAutoCommit(false);
        b.append(String.format("| %s | 1.0 | %.0f item slots | 0 | %.2f | the containers alone, not the rest of the character |%n", what,
                (double) slots / ids.size(), nanos / 1e6 / ids.size()));
    }

    /** The WAL's insert position: with autovacuum off and this the only connection, what lies between two is ours. */
    private static String lsn(Connection c) throws SQLException {
        try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT pg_current_wal_insert_lsn()")) {
            rs.next();
            return rs.getString(1);
        }
    }

    /** A played character: 18 skills, 30 inventory items, {@code bank} bank slots, 20 cache keys, 12 quests. */
    static CharacterRow row(String name, int bank) {
        int[] level = new int[18];
        long[] xp = new long[18];
        for (int i = 0; i < 18; i++) {
            level[i] = 40 + i;
            xp[i] = 40_000 + i * 1000;
        }
        List<CharacterRow.Slot> inv = new ArrayList<>();
        for (int i = 0; i < 30; i++) {
            inv.add(new CharacterRow.Slot(i, 100 + i, i == 0 ? 5000 : 1, false, i < 4));
        }
        List<CharacterRow.Slot> slots = new ArrayList<>();
        for (int i = 0; i < bank; i++) {
            slots.add(new CharacterRow.Slot(i, i, 1 + i * 7 % 5000, false, false));
        }
        Map<String, Object> cache = new TreeMap<>();
        for (int i = 0; i < 20; i++) {
            cache.put("micro_key_" + i, i);
        }
        Map<Integer, Integer> quests = new LinkedHashMap<>();
        for (int i = 0; i < 12; i++) {
            quests.put(i * 3, i % 4 == 0 ? 2 : -1);
        }
        Map<Integer, Integer> kills = new TreeMap<>();
        for (int i = 0; i < 6; i++) {
            kills.put(i * 11, 100 + i);
        }
        return new CharacterRow(0, name, "x", 10, 200, 500, 0, 1, "127.0.0.1", 0, 0, 12, level, level.clone(), xp, inv, List.of(), slots,
                cache, quests, kills, new CharacterRow.Appearance(2, 8, 14, 0, 1, 2, true), new CharacterRow.Counts(0, 0, 0),
                CharacterRow.Settings.DEFAULT, null, List.of(), List.of(), null);
    }

    /** {@code r} with nothing in it but its head: what {@link #insert} writes, and the first save's image before it. */
    private static CharacterRow blank(CharacterRow r) {
        int[] zero = new int[r.level().length];
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), zero, zero.clone(), new long[zero.length], List.of(), List.of(), List.of(), Map.of(),
                Map.of(), Map.of(), r.appearance(), r.counts(), CharacterRow.Settings.DEFAULT, null, List.of(), List.of(), null);
    }

    private static CharacterRow with(CharacterRow r, int x, List<CharacterRow.Slot> inv, List<CharacterRow.Slot> bank, long[] xp,
            Map<String, Object> cache) {
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), x, r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), xp, inv, r.equipment(), bank, cache, r.quests(),
                r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(), r.presets());
    }

    private static CharacterRow withTile(CharacterRow r, int x) {
        return with(r, x, r.inventory(), r.bank(), r.xp(), r.cache());
    }

    private static CharacterRow withBank(CharacterRow r, int slot) {
        List<CharacterRow.Slot> bank = new ArrayList<>(r.bank());
        CharacterRow.Slot s = bank.get(slot);
        bank.set(slot, new CharacterRow.Slot(s.slot(), s.id(), s.amount() + 1, s.noted(), s.wielded()));
        return with(r, r.x(), r.inventory(), bank, r.xp(), r.cache());
    }

    private static CharacterRow withInventory(CharacterRow r) {
        List<CharacterRow.Slot> inv = new ArrayList<>(r.inventory());
        CharacterRow.Slot s = inv.getFirst();
        inv.set(0, new CharacterRow.Slot(s.slot(), s.id(), s.amount() + 1, s.noted(), s.wielded()));
        return with(r, r.x(), inv, r.bank(), r.xp(), r.cache());
    }

    /** Ten inventory slots, the last, gone into the bank: its first ten slots' amounts up by one each. */
    private static CharacterRow withDeposit(CharacterRow r) {
        List<CharacterRow.Slot> inv = new ArrayList<>(r.inventory().subList(0, Math.max(0, r.inventory().size() - 10)));
        List<CharacterRow.Slot> bank = new ArrayList<>(r.bank());
        for (int i = 0; i < Math.min(10, bank.size()); i++) {
            CharacterRow.Slot s = bank.get(i);
            bank.set(i, new CharacterRow.Slot(s.slot(), s.id(), s.amount() + 1, s.noted(), s.wielded()));
        }
        return with(r, r.x(), inv, bank, r.xp(), r.cache());
    }

    /** Ten new inventory slots at its end, as a trip's gathering fills it again. */
    private static CharacterRow withRefill(CharacterRow r) {
        List<CharacterRow.Slot> inv = new ArrayList<>(r.inventory());
        for (int i = 0; i < 10; i++) {
            inv.add(new CharacterRow.Slot(inv.size(), 400 + i, 1, false, false));
        }
        return with(r, r.x(), inv, r.bank(), r.xp(), r.cache());
    }

    private static CharacterRow withXp(CharacterRow r) {
        long[] xp = r.xp().clone();
        xp[14] += 70;
        return with(r, r.x(), r.inventory(), r.bank(), xp, r.cache());
    }

    private static CharacterRow withCache(CharacterRow r) {
        Map<String, Object> cache = new TreeMap<>(r.cache());
        cache.put("micro_key_3", ((Integer) cache.get("micro_key_3")) + 1);
        return with(r, r.x(), r.inventory(), r.bank(), r.xp(), cache);
    }
}
