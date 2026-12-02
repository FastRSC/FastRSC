package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;

import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.NewCharacter;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import org.junit.jupiter.api.Test;

/**
 * Scratch databases, what every replay's world keeps its rows in: the schema whole, every sequence fresh, so a replay
 * gives its characters the ids its recording's did whatever ran before it on the server; made at once by several
 * worlds; gone once dropped.
 */
class ScratchTest {

    private static final NewCharacter ALICE = new NewCharacter("Alice", "pw", "10.0.0.1", "0.0.0.0", 10, 216, 451, 1_000, 0,
            new int[18], new int[18]);
    private static final NewCharacter BOB = new NewCharacter("Bob", "pw", "10.0.0.1", "0.0.0.0", 10, 216, 451, 1_000, 0,
            new int[18], new int[18]);

    /** The first characters of every scratch database take ids 1 and 2, as a recording's fresh store gave them. */
    @Test
    void every_scratch_database_starts_its_ids_afresh() {
        for (int round = 0; round < 3; round++) {
            Database.Config db = TestPostgres.scratch("scratch");
            try (OneWorld.Offline world = OneWorld.offline(db)) {
                CharacterRow a = world.store().create(ALICE).join();
                CharacterRow b = world.store().create(BOB).join();
                assertEquals(List.of(1L, 2L), List.of(a.id(), b.id()));
                assertEquals(1, world.store().addRecoveryAttempt("Alice", 2_000, "10.0.0.1").join());
                assertEquals(1, world.node().instance(), "the world's first instance");
            } finally {
                Database.dropScratch(TestPostgres.config(TestPostgres.url(), "scratch"), db);
            }
        }
    }

    /** Worlds booting together each get a database of their own from the one template. */
    @Test
    void several_worlds_make_theirs_at_once() throws Exception {
        List<Callable<String>> makes = new ArrayList<>();
        for (int i = 0; i < 6; i++) {
            makes.add(() -> {
                Database.Config db = TestPostgres.scratch("together");
                try (OneWorld.Offline world = OneWorld.offline(db)) {
                    return world.store().create(ALICE).join().id() + " " + db.url();
                }
            });
        }
        List<String> made = new ArrayList<>();
        try (ExecutorService pool = Executors.newFixedThreadPool(6)) {
            for (Future<String> f : pool.invokeAll(makes)) {
                made.add(f.get());
            }
        }
        assertEquals(6, made.stream().map(m -> m.substring(m.indexOf(' '))).distinct().count(), made.toString());
        made.forEach(m -> assertEquals("1", m.substring(0, m.indexOf(' ')), m));
    }

    /** A dropped scratch database is gone from the server; the template stays for the next. */
    @Test
    void a_dropped_scratch_database_is_gone() {
        Database.Config server = TestPostgres.config(TestPostgres.url(), "scratch");
        Database.Config db = Database.scratch(server, "dropped");
        String name = Database.databaseOf(db.url());
        assertNotEquals(Database.databaseOf(server.url()), name);
        assertEquals(1, Pg.one(server.url(), "SELECT count(*) FROM pg_database WHERE datname = '" + name + "'"));
        Database.dropScratch(server, db);
        assertEquals(0, Pg.one(server.url(), "SELECT count(*) FROM pg_database WHERE datname = '" + name + "'"));
        assertEquals(1, Pg.one(server.url(), "SELECT count(*) FROM pg_database WHERE datname = '" + Database.templateName()
                + "' AND datistemplate AND NOT datallowconn"));
    }
}
