package fastrsc.load;

import fastrsc.backbone.Database;
import fastrsc.backbone.store.CacheKeys;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.login.Logins;
import fastrsc.server.persist.CharacterRow;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.PreparedStatement;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;

/**
 * The bench's accounts, made before the servers boot, into the deployment's Postgres as the importer writes them
 * (PgCharacterStore's inserts): each account with its free session and its character in its realm, holding the kit's
 * rows, logged in once already (so no appearance screen and no tutorial), last seen from 127.0.0.1.
 */
final class Seed {

    private Seed() {}

    /** One realm's accounts. */
    record Accounts(String realm, List<CharacterRow> rows) {}

    static void postgres(String url, String user, List<Accounts> realms, int threads) throws Exception {
        Properties props = new Properties();
        props.setProperty("user", user);
        props.setProperty("reWriteBatchedInserts", "true");
        Map<String, Short> realmIds = new LinkedHashMap<>();
        try (Connection c = DriverManager.getConnection(url, props);
                PreparedStatement p = c.prepareStatement("INSERT INTO realms (name) VALUES (?) ON CONFLICT DO NOTHING")) {
            for (Accounts a : realms) {
                p.setString(1, a.realm());
                p.executeUpdate();
                realmIds.put(a.realm(), PgCharacterStore.realmId(c, a.realm()));
            }
        }
        record Job(short realm, List<CharacterRow> rows) {}
        List<Job> jobs = new ArrayList<>();
        for (Accounts a : realms) {
            for (int from = 0; from < a.rows().size(); from += 250) {
                jobs.add(new Job(realmIds.get(a.realm()), a.rows().subList(from, Math.min(a.rows().size(), from + 250))));
            }
        }
        try (Database db = Database.open(Database.Config.of(url, user, null, "bench seed"));
                ExecutorService pool = Executors.newFixedThreadPool(threads)) {
            CacheKeys keys = new CacheKeys(db);
            List<Future<?>> done = new ArrayList<>();
            for (Job j : jobs) {
                done.add(pool.submit(() -> {
                    try (Connection c = DriverManager.getConnection(url, props)) {
                        c.setAutoCommit(false);
                        for (CharacterRow row : j.rows()) {
                            insert(c, j.realm(), row, keys);
                        }
                        c.commit();
                    }
                    return null;
                }));
            }
            for (Future<?> f : done) {
                f.get();
            }
        }
    }

    private static void insert(Connection c, short realm, CharacterRow row, CacheKeys keys) throws SQLException {
        long account = PgCharacterStore.insertAccount(c, row.username(), Logins.usernameToHash(row.username()), row.password(),
                row.groupId(), 0, "127.0.0.1");
        PgCharacterStore.insertCharacter(c, account, realm, row, "127.0.0.1", true, keys);
    }
}
