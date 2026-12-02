package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.Rows;
import fastrsc.backbone.TcpProxy;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.Message;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.SessionLost;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

/**
 * A world cut off from the database (design §8): it cannot write while partitioned; once its heartbeat is stale another
 * world reaps it and takes its players' sessions; when the partition heals it still cannot write, so nothing it held
 * in memory overwrites what the new holder saved.
 */
class PartitionTest {

    @Test
    void a_partitioned_world_can_no_longer_write() throws Exception {
        String url = Pg.fresh();
        String database = url.substring(url.lastIndexOf('/') + 1);
        try (TcpProxy proxy = new TcpProxy(Pg.server().getPort());
                Deployment far = Fixtures.pg(Pg.url(proxy.port(), database), "far", Endpoint.Mode.STEPPED);
                Deployment near = Fixtures.pg(url, "near", Endpoint.Mode.STEPPED)) {
            WorldNode one = far.register(1, "One", Fixtures.AUTHENTIC, false);
            WorldNode two = near.register(2, "Two", Fixtures.AUTHENTIC, false);
            PgCharacterStore a = new PgCharacterStore(one, Fixtures.defaults(), 2);
            PgCharacterStore b = new PgCharacterStore(two, Fixtures.defaults(), 2);
            CharacterRow held = a.claim(a.create(Fixtures.registration("Alice", "pw")).join()).join().orElseThrow();
            CharacterRow saved = Fixtures.played(held, 1);
            a.save(saved).join();

            proxy.partition();
            CompletionException e = assertThrows(CompletionException.class, () -> a.save(Fixtures.played(held, 2)).join());
            assertTrue(Database.connectionLost(e), e.toString());
            assertThrows(RuntimeException.class, one::heartbeat);
            assertTrue(b.claim(b.load("Alice").join().orElseThrow()).join().isEmpty());

            Pg.exec(url, "UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = 1");
            assertEquals(List.of(1), two.heartbeat());
            CharacterRow taken = b.claim(b.load("Alice").join().orElseThrow()).join().orElseThrow();
            assertEquals(Rows.describe(saved), Rows.describe(taken));
            CharacterRow later = Fixtures.played(taken, 3);
            b.save(later).join();

            proxy.heal();
            CompletionException lost = assertThrows(CompletionException.class, () -> a.save(Fixtures.played(held, 2)).join());
            assertInstanceOf(SessionLost.class, lost.getCause());
            assertFalse(one.fenced());
            assertEquals(List.of(), one.heartbeat());
            assertTrue(one.fenced());
            one.endpoint().post(Message.of(Message.EVERY_WORLD, 9, new byte[] {1}));
            one.endpoint().flush().join();
            assertTrue(one.endpoint().fenced());
            assertEquals(0, Pg.one(url, "SELECT count(*) FROM bus_messages WHERE kind = 9"));
            assertEquals(Rows.describe(later), Rows.describe(b.load("Alice").join().orElseThrow()));

            a.close();
            b.close();
            one.close();
            two.close();
        }
    }

    /**
     * A world up but stale, not yet reaped, with a linked pair: a claim of one of them on another world reaps the stale
     * world first, so its group save of the two then commits neither, where without the reap it would commit the one it
     * still held and leave the pair split. The claim of a login that read the character just before, and of one that
     * did not.
     */
    @ParameterizedTest
    @ValueSource(booleans = {true, false})
    void a_claim_from_a_stale_world_reaps_it_and_its_group_save_commits_no_member(boolean readJustBefore) {
        String url = Pg.fresh();
        try (Deployment d = Fixtures.pg(url, "stale", Endpoint.Mode.STEPPED)) {
            WorldNode one = d.register(1, "One", Fixtures.AUTHENTIC, false);
            WorldNode two = d.register(2, "Two", Fixtures.AUTHENTIC, false);
            try (PgCharacterStore a = new PgCharacterStore(one, Fixtures.defaults(), 2);
                    PgCharacterStore b = new PgCharacterStore(two, Fixtures.defaults(), 2)) {
                CharacterRow alice = a.claim(a.create(Fixtures.registration("Alice", "pw")).join()).join().orElseThrow();
                CharacterRow bob = a.claim(a.create(Fixtures.registration("Bob", "pw")).join()).join().orElseThrow();
                a.saveAll(List.of(new CharacterStore.ToSave(Fixtures.played(alice, 1), false, false, 0, List.of(), 0),
                        new CharacterStore.ToSave(Fixtures.played(bob, 1), false, false, 0, List.of(), 0)))
                        .saves().forEach(CompletableFuture::join);

                Pg.exec(url, "UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = 1");
                CharacterRow read = b.load("Alice").join().orElseThrow();
                if (!readJustBefore) {
                    b.load("Bob").join();
                }
                CharacterRow taken = b.claim(read).join().orElseThrow();
                assertEquals(Rows.describe(Fixtures.played(alice, 1)), Rows.describe(taken));
                assertEquals(0, Pg.one(url, "SELECT count(*) FROM worlds WHERE number = 1 AND up"), "the stale world reaped");
                assertEquals(0, Pg.one(url, "SELECT count(*) FROM characters WHERE holder <> 0 AND id = " + bob.id()),
                        "every character it held let go");
                long bobWritten = Pg.one(url, "SELECT xmin::text::bigint FROM characters WHERE id = " + bob.id());

                // A trade's two sides, saved together by the stale world.
                List<CompletableFuture<Void>> pair = a.saveAll(List.of(new CharacterStore.ToSave(Fixtures.played(alice, 2), false, false, 7,
                        List.of(), 0), new CharacterStore.ToSave(Fixtures.played(bob, 2), false, false, 7, List.of(), 0))).saves();
                for (CompletableFuture<Void> f : pair) {
                    assertInstanceOf(SessionLost.class, assertThrows(CompletionException.class, f::join).getCause());
                }
                assertEquals(bobWritten, Pg.one(url, "SELECT xmin::text::bigint FROM characters WHERE id = " + bob.id()), "no member written");
                assertEquals(Rows.describe(Fixtures.played(bob, 1)), Rows.describe(b.load("Bob").join().orElseThrow()));
                assertEquals(Rows.describe(Fixtures.played(alice, 1)), Rows.describe(b.load("Alice").join().orElseThrow()));
                assertEquals(List.of(), one.heartbeat());
                assertTrue(one.fenced());
            } finally {
                one.close();
                two.close();
            }
        }
    }

    /** A claim of a session whose holder beats on time is refused, and the holder is never reaped by it. */
    @Test
    void a_claim_never_reaps_a_fresh_holder() {
        String url = Pg.fresh();
        try (Deployment d = Fixtures.pg(url, "fresh", Endpoint.Mode.STEPPED)) {
            WorldNode one = d.register(1, "One", Fixtures.AUTHENTIC, false);
            WorldNode two = d.register(2, "Two", Fixtures.AUTHENTIC, false);
            try (PgCharacterStore a = new PgCharacterStore(one, Fixtures.defaults(), 2);
                    PgCharacterStore b = new PgCharacterStore(two, Fixtures.defaults(), 2)) {
                CharacterRow alice = a.claim(a.create(Fixtures.registration("Alice", "pw")).join()).join().orElseThrow();
                one.heartbeat();
                assertTrue(b.claim(b.load("Alice").join().orElseThrow()).join().isEmpty(), "already logged in");
                assertEquals(1, Pg.one(url, "SELECT count(*) FROM worlds WHERE number = 1 AND up"));
                a.save(Fixtures.played(alice, 1)).join();
                assertFalse(one.fenced());
                assertEquals(List.of(), one.heartbeat());
                assertFalse(one.fenced());
            } finally {
                one.close();
                two.close();
            }
        }
    }

    /**
     * An account change asked while the database is out of reach waits for it, says so once, and is made once it
     * answers (docs/account-changes.md §4.7).
     */
    @Test
    void an_account_change_waits_out_an_outage_and_says_so_once() throws Exception {
        String url = Pg.fresh();
        String database = url.substring(url.lastIndexOf('/') + 1);
        try (TcpProxy proxy = new TcpProxy(Pg.server().getPort());
                Deployment far = Fixtures.pg(Pg.url(proxy.port(), database), "far", Endpoint.Mode.STEPPED)) {
            WorldNode one = far.register(1, "One", Fixtures.AUTHENTIC, false);
            try (PgCharacterStore a = new PgCharacterStore(one, Fixtures.defaults(), 2)) {
                a.create(Fixtures.registration("Alice", "pw")).join();
                proxy.partition();
                java.util.concurrent.atomic.AtomicInteger told = new java.util.concurrent.atomic.AtomicInteger();
                CompletableFuture<CharacterStore.ChangeOutcome> change = a.changeAccount(new CharacterStore.AccountChange("Alice", 4, null,
                        List.of(), false, "Staff", "setgroup", null, null), told::incrementAndGet);
                long deadline = System.nanoTime() + java.util.concurrent.TimeUnit.SECONDS.toNanos(30);
                while (told.get() == 0) {
                    assertTrue(System.nanoTime() < deadline, "told the database is out of reach");
                    Thread.sleep(50);
                }
                assertFalse(change.isDone());
                Thread.sleep(2500);
                proxy.heal();
                assertEquals(CharacterStore.Changed.MADE, change.get(60, java.util.concurrent.TimeUnit.SECONDS).changed());
                assertEquals(1, told.get(), "once");
                assertEquals(4, Pg.one(url, "SELECT u.rank FROM accounts a JOIN users u ON u.id = a.user_id WHERE a.username = 'Alice'"));
            } finally {
                one.close();
            }
        }
    }

    /**
     * A rename asked while the database is out of reach waits for it as an account change does, says so once, and is
     * made once it answers (docs/account-changes.md §4.7, §8 decision 5).
     */
    @Test
    void a_rename_waits_out_an_outage_and_says_so_once() throws Exception {
        String url = Pg.fresh();
        String database = url.substring(url.lastIndexOf('/') + 1);
        try (TcpProxy proxy = new TcpProxy(Pg.server().getPort());
                Deployment far = Fixtures.pg(Pg.url(proxy.port(), database), "far", Endpoint.Mode.STEPPED)) {
            WorldNode one = far.register(1, "One", Fixtures.AUTHENTIC, false);
            try (PgCharacterStore a = new PgCharacterStore(one, Fixtures.defaults(), 2)) {
                CharacterRow alice = a.create(Fixtures.registration("Alice", "pw")).join();
                proxy.partition();
                java.util.concurrent.atomic.AtomicInteger told = new java.util.concurrent.atomic.AtomicInteger();
                CompletableFuture<CharacterStore.Renamed> rename = a.rename(new CharacterStore.Rename(alice.id(), "Alice", "Alicia", "Alice",
                        fastrsc.server.login.Logins.usernameToHash("Alice"), 0, 0, "Staff", ""), CharacterStore.Renaming.offline(),
                        told::incrementAndGet);
                long deadline = System.nanoTime() + java.util.concurrent.TimeUnit.SECONDS.toNanos(30);
                while (told.get() == 0) {
                    assertTrue(System.nanoTime() < deadline, "told the database is out of reach");
                    Thread.sleep(50);
                }
                assertFalse(rename.isDone());
                Thread.sleep(2500);
                proxy.heal();
                assertEquals(CharacterStore.Renamed.MADE, rename.get(60, java.util.concurrent.TimeUnit.SECONDS));
                assertEquals(1, told.get(), "once");
                assertEquals(1, Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Alicia'"));
                assertEquals(1, Pg.one(url, "SELECT count(*) FROM account_former_names"), "made once");
            } finally {
                one.close();
            }
        }
    }
}
