package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.backbone.Pg;
import java.nio.file.Path;
import java.time.Duration;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A lazy autosave a crash of Postgres loses (docs/item-integrity.md §14.2): a commit that did not wait for the log is
 * answered before the log holds it, so it is no commit of the giver's until the log does. The world is in a JVM of its
 * own on a Postgres of the test's own, which the test crashes. Needs {@code -Dfastrsc.dataRoot} and the jar of
 * {@code :backbone:fatJar}.
 */
class LazyAutosaveCrashTest {

    private static final int X = 120;
    private static final int Y = 648;
    /** Past the 64 s a drop is its dropper's alone (GroundItem.java:129, :165), so the dropper's autosave comes after it. */
    private static final int AUTOSAVE_MS = 80_000;

    private static String character(String name) {
        return "(SELECT c.id FROM characters c JOIN accounts i ON i.id = c.account_id WHERE lower(i.username) = '" + name + "')";
    }

    /**
     * The giver drops its pickaxe and is autosaved without it, lazily; Postgres crashes before the log holds that commit,
     * so the giver is stored with the pickaxe again. Once the database is back the taker takes it and logs out, and the
     * world is killed before the giver's next save. The taker is linked to the giver, its final save the giver's too,
     * a deliberate deviation (design §2, D-handovers-saved-together): the pickaxe is stored once.
     */
    @Test
    void a_drop_taken_after_a_crash_lost_the_droppers_lazy_autosave_is_stored_once(@TempDir Path dir) throws Exception {
        try (OwnPostgres pg = new OwnPostgres(dir.resolve("pg"), Map.of("wal_writer_delay", "10s"))) {
            String url = pg.fresh("crash");
            Deployed.accountsOf(url, Deployed.dataRoot(), KilledWorld.URANIUM.conf(), KilledWorld.URANIUM.realm(), "giver", "taker");
            try (KilledWorld w = KilledWorld.on(url, 1, dir.resolve("one"), KilledWorld.URANIUM).overriding("auto_save=" + AUTOSAVE_MS)) {
                w.give("giver", KilledWorld.BRONZE_PICKAXE, 1).at("giver", X, Y).at("taker", X, Y).boot();
                Client giver = w.logIn("giver");
                Client taker = w.logIn("taker");
                w.pass(Duration.ofSeconds(4));
                // The login's stamp is written by now, and nothing else of the giver's is until its autosave.
                long stamped = Pg.one(url, "SELECT save_seq FROM characters WHERE id = " + character("giver"));
                w.drop(giver, 0);
                w.pass(Duration.ofSeconds(60));
                pg.holdTheLog();
                w.until(() -> Pg.one(url, "SELECT save_seq FROM characters WHERE id = " + character("giver")) > stamped,
                        "the giver's autosave");
                pg.crash();
                assertEquals(stamped, Pg.one(url, "SELECT save_seq FROM characters WHERE id = " + character("giver")),
                        "the crash lost the giver's lazy autosave");
                assertEquals(1, w.stored("giver", KilledWorld.BRONZE_PICKAXE), "the giver stored with the pickaxe again");
                w.takeUntilTaken(taker, X, Y, KilledWorld.BRONZE_PICKAXE);
                w.logOut(taker, "taker");
                assertEquals(1, w.stored("taker", KilledWorld.BRONZE_PICKAXE), "the taker's final save holds the pickaxe");
                w.kill();
                assertEquals(0, w.stored("giver", KilledWorld.BRONZE_PICKAXE), "the giver was saved without it with the taker");
                assertEquals(1, w.stored(KilledWorld.BRONZE_PICKAXE), "stored once");
            }
        }
    }
}
