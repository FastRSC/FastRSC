package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.Rows;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.SessionLost;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.concurrent.CountDownLatch;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * Saves asked for together commit in one transaction a lane (design §8's guarantees kept): each character's write still
 * checks its epoch, the holder on its row (docs/schema.md §2.3), a character whose session was lost is left out while the
 * others commit, and a transaction cut short leaves every character at its last committed save.
 */
class BatchTest {

    private String url;
    private Deployment deployment;
    private WorldNode one;
    private WorldNode two;
    private PgCharacterStore a;
    private PgCharacterStore b;

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "batch test", Endpoint.Mode.STEPPED);
        one = deployment.register(1, "One", Fixtures.RADIUM, false);
        two = deployment.register(2, "Two", Fixtures.RADIUM, false);
        a = new PgCharacterStore(one, Fixtures.defaults(), 1);
        b = new PgCharacterStore(two, Fixtures.defaults(), 1);
    }

    @AfterEach
    void down() {
        a.close();
        b.close();
        one.close();
        two.close();
        deployment.close();
    }

    private CharacterRow held(PgCharacterStore s, String name) {
        return s.claim(s.create(Fixtures.registration(name, "pw")).join()).join().orElseThrow();
    }

    private void stale(int world) {
        Pg.exec(url, "UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = " + world);
    }

    private void fresh(int world) {
        Pg.exec(url, "UPDATE worlds SET heartbeat = now() WHERE number = " + world);
    }

    /** The transaction that last wrote the character's head row. */
    private long writer(String name) {
        return Pg.one(url, "SELECT c.xmin::text::bigint FROM characters c JOIN accounts i ON i.id = c.account_id"
                + " WHERE lower(i.username) = lower('" + name + "')");
    }

    /** Every row the character has, with the transaction that wrote it: what "nothing written" is checked against. */
    private long rowsWritten(String name) {
        String c = "(SELECT c.id FROM characters c JOIN accounts i ON i.id = c.account_id WHERE lower(i.username) = lower('" + name + "'))";
        String a = "(SELECT c.account_id FROM characters c JOIN accounts i ON i.id = c.account_id WHERE lower(i.username) = lower('" + name + "'))";
        return Pg.one(url, "SELECT sum(x) FROM (SELECT xmin::text::bigint AS x FROM characters WHERE id = " + c
                + " UNION ALL SELECT xmin::text::bigint FROM character_banks WHERE character_id = " + c
                + " UNION ALL SELECT xmin::text::bigint FROM character_presets WHERE character_id = " + c
                + " UNION ALL SELECT xmin::text::bigint FROM account_friends WHERE account_id = " + a
                + " UNION ALL SELECT xmin::text::bigint FROM account_ignores WHERE account_id = " + a + ") t");
    }

    private static Throwable failure(CompletableFuture<?> f) {
        return assertThrows(CompletionException.class, f::join).getCause();
    }

    /** Three characters saved at once: one transaction writes all three, each as saved. */
    @Test
    void saves_asked_for_together_commit_in_one_transaction() {
        CharacterRow alice = held(a, "Alice");
        CharacterRow bob = held(a, "Bob");
        CharacterRow carol = held(a, "Carol");
        List<CharacterRow> saved = List.of(Fixtures.played(alice, 1), Fixtures.played(bob, 2), Fixtures.played(carol, 3));
        List<CompletableFuture<Void>> done = a.saveAll(saved.stream().map(r -> new CharacterStore.ToSave(r, false, false, 0, List.of(), 0)).toList()).saves();
        done.forEach(CompletableFuture::join);
        assertEquals(writer("Alice"), writer("Bob"));
        assertEquals(writer("Bob"), writer("Carol"));
        for (CharacterRow r : saved) {
            assertEquals(Rows.describe(r), Rows.describe(a.load(r.username()).join().orElseThrow()));
        }
    }

    /**
     * One stale epoch in a batch: that character's writes are refused with {@link SessionLost} and none of its rows
     * written, while the others in the same transaction commit.
     */
    @Test
    void one_stale_epoch_in_a_batch_skips_only_that_character() {
        CharacterRow alice = held(a, "Alice");
        CharacterRow bob = held(a, "Bob");
        CharacterRow carol = held(a, "Carol");
        a.save(Fixtures.played(alice, 1)).join();
        Pg.exec(url, "UPDATE game_sessions SET epoch = epoch + 1 WHERE account_id = (SELECT id FROM accounts WHERE username = 'Alice')");
        // The epoch a claim takes is the character's holder too (docs/schema.md §2.3): another world's claim moves both.
        Pg.exec(url, "UPDATE characters SET holder = holder + 1 WHERE account_id = (SELECT id FROM accounts WHERE username = 'Alice')");
        long aliceRows = rowsWritten("Alice");
        List<CompletableFuture<Void>> done = a.saveAll(List.of(new CharacterStore.ToSave(Fixtures.played(alice, 2), false, false, 0, List.of(), 0),
                new CharacterStore.ToSave(Fixtures.played(bob, 2), false, false, 0, List.of(), 0), new CharacterStore.ToSave(Fixtures.played(carol, 3), true, false, 0, List.of(), 0))).saves();
        assertInstanceOf(SessionLost.class, failure(done.get(0)));
        done.get(1).join();
        done.get(2).join();
        assertEquals(aliceRows, rowsWritten("Alice"));
        assertEquals(writer("Bob"), writer("Carol"));
        assertEquals(121, a.load("Alice").join().orElseThrow().x());
        assertEquals(122, a.load("Bob").join().orElseThrow().x());
        assertEquals(123, a.load("Carol").join().orElseThrow().x());
        assertEquals(0, Pg.one(url, "SELECT count(*) FROM game_sessions s JOIN accounts i ON i.id = s.account_id"
                + " WHERE i.username = 'Carol' AND s.world IS NOT NULL"), "Carol's final save released her session");
        assertEquals(0, a.epochOf(fastrsc.server.login.Logins.usernameToHash("Alice")));
        assertInstanceOf(SessionLost.class, failure(a.stampLogin(alice.id(), 1, "10.0.0.1")));
    }

    /**
     * A claim that moves the holder while a save is in flight, its update waiting on the character row's lock, refuses
     * that save with {@link SessionLost} once the claim commits: the update tests the holder again on the row the claim
     * wrote.
     */
    @Test
    void a_holder_moved_under_a_save_in_flight_refuses_it() throws Exception {
        CharacterRow alice = held(a, "Alice");
        a.save(Fixtures.played(alice, 1)).join();
        java.util.Properties props = new java.util.Properties();
        props.setProperty("user", "postgres");
        try (java.sql.Connection claim = new org.postgresql.Driver().connect(url, props)) {
            claim.setAutoCommit(false);
            try (java.sql.Statement s = claim.createStatement()) {
                // Another world's claim, in the claims' lock order: the session, then the character's row.
                s.execute("UPDATE game_sessions SET epoch = epoch + 1, world = 2 WHERE account_id = (SELECT id FROM accounts WHERE username = 'Alice')");
                s.execute("UPDATE characters SET holder = holder + 1 WHERE account_id = (SELECT id FROM accounts WHERE username = 'Alice')");
            }
            CompletableFuture<Void> inFlight = a.save(Fixtures.played(alice, 2));
            long deadline = System.nanoTime() + 10_000_000_000L;
            while (Pg.one(url, "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'") == 0) {
                assertTrue(System.nanoTime() < deadline, "the save waits on the claim's lock");
                assertFalse(inFlight.isDone(), "the save waits on the claim's lock");
                Thread.sleep(20);
            }
            claim.commit();
            assertInstanceOf(SessionLost.class, failure(inFlight));
        }
        assertEquals(121, a.load("Alice").join().orElseThrow().x(), "the character as its last committed save");
    }

    /**
     * A world that lost its session writes nothing of the character in any write a batch can carry: a save, a final
     * save, the maximum, the login stamp, the cache; another world's claim then reads what the holder last saved. The
     * claim reaped the stale holder, so nothing of the other characters it held is written either.
     */
    @Test
    void a_world_that_lost_its_session_cannot_write() {
        CharacterRow onOne = held(a, "Alice");
        CharacterRow bob = held(a, "Bob");
        CharacterRow saved = Fixtures.played(onOne, 1);
        a.save(saved).join();
        stale(1);
        CharacterRow onTwo = b.claim(b.load("Alice").join().orElseThrow()).join().orElseThrow();
        assertEquals(Rows.describe(saved), Rows.describe(onTwo));
        fresh(1);
        long before = rowsWritten("Alice");
        long bobBefore = rowsWritten("Bob");
        List<CompletableFuture<Void>> done = new ArrayList<>(a.saveAll(List.of(new CharacterStore.ToSave(Fixtures.played(onOne, 5), false, false, 0, List.of(), 0),
                new CharacterStore.ToSave(Fixtures.played(bob, 5), false, false, 0, List.of(), 0))).saves());
        assertInstanceOf(SessionLost.class, failure(done.get(0)));
        assertInstanceOf(SessionLost.class, failure(done.get(1)));
        assertEquals(bobBefore, rowsWritten("Bob"));
        assertInstanceOf(SessionLost.class, failure(a.saveAndRelease(Fixtures.played(onOne, 6))));
        assertInstanceOf(SessionLost.class, failure(a.saveMaxSkill(onOne.id(), 0, 99)));
        assertInstanceOf(SessionLost.class, failure(a.saveCache(onOne.id(), java.util.Map.of("k", 1))));
        assertEquals(before, rowsWritten("Alice"));
        assertEquals(2, Pg.one(url, "SELECT world FROM game_sessions s JOIN accounts i ON i.id = s.account_id WHERE i.username = 'Alice'"));
        assertEquals(Rows.describe(saved), Rows.describe(b.load("Alice").join().orElseThrow()));
    }

    /**
     * Two worlds racing one identity: the holder, its heartbeat stale, saves the character in a batch with another at the
     * moment a second world claims it. Whichever commits first, the claim goes on with exactly what the holder had
     * committed and the holder's later writes are refused. The claim reaps the holder, so the other character of its
     * batch commits exactly when the claimed one does; the holder then boots again.
     */
    @Test
    void two_worlds_racing_one_identity() throws Exception {
        CharacterRow onOne = held(a, "Alice");
        CharacterRow bob = held(a, "Bob");
        for (int round = 1; round <= 12; round++) {
            CharacterRow committed = a.load("Alice").join().orElseThrow();
            CharacterRow bobCommitted = a.load("Bob").join().orElseThrow();
            stale(1);
            CharacterRow loaded = b.load("Alice").join().orElseThrow();
            CharacterRow mine = Fixtures.played(onOne, round);
            CharacterRow bobs = Fixtures.played(bob, round);
            CountDownLatch go = new CountDownLatch(1);
            CompletableFuture<List<CompletableFuture<Void>>> saves = CompletableFuture.supplyAsync(() -> {
                await(go);
                return a.saveAll(List.of(new CharacterStore.ToSave(mine, false, false, 0, List.of(), 0), new CharacterStore.ToSave(bobs, false, false, 0, List.of(), 0))).saves();
            }, Thread::startVirtualThread);
            CompletableFuture<CharacterRow> claim = CompletableFuture.supplyAsync(() -> {
                await(go);
                return b.claim(loaded).join().orElseThrow();
            }, Thread::startVirtualThread);
            go.countDown();
            List<CompletableFuture<Void>> done = saves.join();
            CharacterRow claimed = claim.join();
            for (CompletableFuture<Void> f : done) {
                f.handle((v, t) -> null).join();
            }
            boolean landed = !done.get(0).isCompletedExceptionally();
            if (landed) {
                done.get(1).join();
            } else {
                assertInstanceOf(SessionLost.class, failure(done.get(0)));
                assertInstanceOf(SessionLost.class, failure(done.get(1)));
            }
            assertEquals(Rows.describe(landed ? mine : committed), Rows.describe(claimed), "round " + round);
            assertEquals(Rows.describe(landed ? bobs : bobCommitted), Rows.describe(b.load("Bob").join().orElseThrow()), "round " + round);
            assertInstanceOf(SessionLost.class, failure(a.save(Fixtures.played(onOne, 100 + round))));
            assertEquals(Rows.describe(claimed), Rows.describe(b.load("Alice").join().orElseThrow()));
            b.saveAndRelease(claimed).join();
            a.close();
            one.close();
            one = deployment.register(1, "One", Fixtures.RADIUM, false);
            a = new PgCharacterStore(one, Fixtures.defaults(), 1);
            onOne = a.claim(a.load("Alice").join().orElseThrow()).join().orElseThrow();
            bob = a.claim(a.load("Bob").join().orElseThrow()).join().orElseThrow();
        }
    }

    private static void await(CountDownLatch go) {
        try {
            go.await();
        } catch (InterruptedException e) {
            throw new IllegalStateException(e);
        }
    }

    /**
     * A transaction cut short before its commit (its connection killed while one character's rows are being written):
     * every character of it stays at its last committed save, the store's image of each too, so the next save writes
     * what differs from the stored rows and the character loads as that save.
     */
    @Test
    void a_crash_mid_batch_leaves_each_character_at_its_last_committed_save() throws Exception {
        CharacterRow alice = held(a, "Alice");
        CharacterRow bob = held(a, "Bob");
        CharacterRow carol = held(a, "Carol");
        List<CharacterRow> first = List.of(Fixtures.played(alice, 1), Fixtures.played(bob, 1), Fixtures.played(carol, 1));
        a.saveAll(first.stream().map(r -> new CharacterStore.ToSave(r, false, false, 0, List.of(), 0)).toList()).saves().forEach(CompletableFuture::join);
        // A bank item no save has written yet stalls its write, long enough for the test to kill the backend.
        Pg.exec(url, "CREATE FUNCTION stall() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
                + " IF 4242 = ANY (NEW.item) THEN PERFORM pg_sleep(30); END IF; RETURN NEW; END $$");
        Pg.exec(url, "CREATE TRIGGER stall BEFORE INSERT OR UPDATE ON character_banks FOR EACH ROW EXECUTE FUNCTION stall()");
        List<CharacterRow> second = new ArrayList<>();
        for (CharacterRow r : first) {
            CharacterRow p = Fixtures.played(r, 2);
            List<CharacterRow.Slot> bank = new ArrayList<>(p.bank());
            if (r.username().equals("Bob")) {
                bank.set(3, new CharacterRow.Slot(3, 4242, 1, false, false));
            }
            second.add(new CharacterRow(p.id(), p.username(), p.password(), p.groupId(), p.x(), p.y(), p.createdAt(), p.lastLogin(),
                    p.lastIp(), p.fatigue(), p.combatStyle(), p.questPoints(), p.level(), p.maxLevel(), p.xp(), p.inventory(), p.equipment(),
                    bank, p.cache(), p.quests(), p.kills(), p.appearance(), p.counts(), p.settings(), p.ironMan(), p.friends(), p.ignores(),
                    p.presets()));
        }
        List<CompletableFuture<Void>> done = a.saveAll(second.stream().map(r -> new CharacterStore.ToSave(r, false, false, 0, List.of(), 0)).toList()).saves();
        long deadline = System.nanoTime() + 20_000_000_000L;
        while (Pg.one(url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep'") == 0) {
            assertTrue(System.nanoTime() < deadline, "the batch never reached the stalled row");
            Thread.sleep(20);
        }
        Pg.exec(url, "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE wait_event = 'PgSleep'");
        for (CompletableFuture<Void> f : done) {
            assertThrows(CompletionException.class, f::join);
        }
        Pg.exec(url, "DROP TRIGGER stall ON character_banks");
        for (CharacterRow r : first) {
            assertEquals(Rows.describe(r), Rows.describe(a.load(r.username()).join().orElseThrow()), r.username());
        }
        List<CharacterRow> third = List.of(Fixtures.played(alice, 3), Fixtures.played(bob, 3), Fixtures.played(carol, 3));
        a.saveAll(third.stream().map(r -> new CharacterStore.ToSave(r, false, false, 0, List.of(), 0)).toList()).saves().forEach(CompletableFuture::join);
        for (CharacterRow r : third) {
            assertEquals(Rows.describe(r), Rows.describe(a.load(r.username()).join().orElseThrow()), r.username());
        }
        assertNotEquals(0, writer("Alice"));
    }
}
