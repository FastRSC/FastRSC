package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assertions.fail;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.SessionLost;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * A store lane under a spam of a held character's writes alone, its lane held up by the character's row locked
 * elsewhere: the queued write alone of a kind takes on each later one of that kind asked before the character's next
 * other task, so the lane holds a write alone a kind however many are asked; each is answered as the write that took
 * it on, and what is stored is what every write leaves in the order it was asked, across a save between them, the
 * final save, a session taken by another world, and the store's close.
 */
class StoreLanesTest {

    /** How many of each kind a spam asks. */
    private static final int SPAM = 2000;

    /** The most tasks a held-up lane holds under the spam: the write in flight aside, one write alone a kind. */
    private static final int MOST_QUEUED = 8;

    private String url;
    private Deployment deployment;
    private WorldNode one;
    private PgCharacterStore store;

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "store lanes test", Endpoint.Mode.STEPPED);
        one = deployment.register(1, "One", Fixtures.RADIUM, false);
        store = new PgCharacterStore(one, Fixtures.defaults(), 1);
    }

    @AfterEach
    void down() {
        store.close();
        one.close();
        deployment.close();
    }

    private CharacterRow held(String name) {
        return store.claim(store.create(Fixtures.registration(name, "pw")).join()).join().orElseThrow();
    }

    private static Map<String, Object> cache(int n) {
        return Map.of("spam", n);
    }

    private static String ip(int n) {
        return "10.0." + n / 256 + "." + n % 256;
    }

    /** The character's row locked by a transaction of the test's until {@code release} counts down; then {@code then}. */
    private Thread locked(long id, CountDownLatch release, String then) throws InterruptedException {
        CountDownLatch ready = new CountDownLatch(1);
        Thread holder = Thread.ofPlatform().start(() -> {
            java.util.Properties p = new java.util.Properties();
            p.setProperty("user", "postgres");
            try (Connection c = new org.postgresql.Driver().connect(url, p)) {
                c.setAutoCommit(false);
                try (PreparedStatement s = c.prepareStatement("SELECT 1 FROM characters WHERE id = ? FOR UPDATE")) {
                    s.setLong(1, id);
                    s.executeQuery().close();
                }
                ready.countDown();
                release.await();
                if (then != null) {
                    try (PreparedStatement s = c.prepareStatement(then)) {
                        s.setLong(1, id);
                        s.executeUpdate();
                    }
                }
                c.commit();
            } catch (SQLException | InterruptedException e) {
                throw new IllegalStateException(e);
            }
        });
        assertTrue(ready.await(30, TimeUnit.SECONDS), "the row is locked");
        return holder;
    }

    /** Every kind of write alone asked {@link #SPAM} times of {@code id}, the last of each asked last. */
    private List<CompletableFuture<Void>> spam(long id) {
        List<CompletableFuture<Void>> asked = new ArrayList<>();
        for (int n = 0; n < SPAM; n++) {
            asked.add(store.saveCache(id, cache(n)));
            asked.add(store.saveMaxSkill(id, 3, 10 + n % 90));
            asked.add(store.stampLogin(id, n, ip(n)));
        }
        return asked;
    }

    private int queued() {
        return store.laneDepths().stream().mapToInt(Integer::intValue).sum();
    }

    private static void assertLastOfEach(CharacterRow row) {
        int last = SPAM - 1;
        assertEquals(cache(last), row.cache(), "the cache the last write of it asked");
        assertEquals(10 + last % 90, row.maxLevel()[3], "the maximum asked last");
        assertEquals(last, row.lastLogin(), "the login stamp asked last");
        assertEquals(ip(last), row.lastIp());
    }

    @Test
    void a_spam_of_writes_alone_holds_a_write_a_kind_and_stores_the_last_of_each() throws InterruptedException {
        CharacterRow row = held("alice");
        CountDownLatch release = new CountDownLatch(1);
        Thread holder = locked(row.id(), release, null);
        List<CompletableFuture<Void>> asked = spam(row.id());
        int depth = queued();
        assertTrue(depth <= MOST_QUEUED, asked.size() + " writes alone asked, " + depth + " queued");
        release.countDown();
        holder.join();
        asked.forEach(CompletableFuture::join);
        assertLastOfEach(store.load("alice").join().orElseThrow());
    }

    /**
     * A save queued between writes alone writes the row as the world had it then: the writes alone asked after it are
     * written after it, not taken on by those before it.
     */
    @Test
    void writes_alone_asked_after_a_save_are_written_after_it_and_the_final_save_last() throws InterruptedException {
        CharacterRow row = held("bob");
        CountDownLatch release = new CountDownLatch(1);
        Thread holder = locked(row.id(), release, null);
        List<CompletableFuture<Void>> asked = new ArrayList<>();
        for (int n = 0; n < 100; n++) {
            asked.add(store.saveCache(row.id(), cache(n)));
        }
        CharacterRow played = Fixtures.played(row, 1);
        asked.add(store.save(played));
        for (int n = 101; n < 200; n++) {
            asked.add(store.saveCache(row.id(), cache(n)));
        }
        assertTrue(queued() <= MOST_QUEUED, "a write alone before the save, one after");
        release.countDown();
        holder.join();
        asked.forEach(CompletableFuture::join);
        CharacterRow stored = store.load("bob").join().orElseThrow();
        assertEquals(cache(199), stored.cache(), "the last write alone, after the save");
        assertEquals(played.x(), stored.x(), "the save's own fields");

        CountDownLatch again = new CountDownLatch(1);
        holder = locked(row.id(), again, null);
        List<CompletableFuture<Void>> before = new ArrayList<>();
        for (int n = 200; n < 300; n++) {
            before.add(store.saveCache(row.id(), cache(n)));
        }
        CharacterRow last = Fixtures.played(stored, 2);
        CompletableFuture<Void> finalSave = store.saveAndRelease(last);
        CompletableFuture<Void> after = store.saveCache(row.id(), cache(301));
        again.countDown();
        holder.join();
        before.forEach(CompletableFuture::join);
        finalSave.join();
        assertThrows(CompletionException.class, after::join, "no write after the final save");
        assertEquals(last.cache(), store.load("bob").join().orElseThrow().cache(), "the final save's, written last");
    }

    /**
     * Another world's claim of the session while the writes wait: the lane writes none of them, and every one of them,
     * each the later ones of its kind took on, is answered as the session lost.
     */
    @Test
    void writes_alone_taken_on_are_refused_with_the_session_another_world_took() throws InterruptedException {
        CharacterRow row = held("carol");
        long before = Pg.one(url, "SELECT save_seq FROM characters WHERE id = " + row.id());
        CountDownLatch release = new CountDownLatch(1);
        Thread holder = locked(row.id(), release, "UPDATE characters SET holder = holder + 1 WHERE id = ?");
        List<CompletableFuture<Void>> asked = spam(row.id());
        release.countDown();
        holder.join();
        for (int n = 0; n < asked.size(); n++) {
            try {
                asked.get(n).join();
                fail("write " + n + " answered as written");
            } catch (CompletionException e) {
                assertInstanceOf(SessionLost.class, e.getCause(), "write " + n);
            }
        }
        assertEquals(before, Pg.one(url, "SELECT save_seq FROM characters WHERE id = " + row.id()), "nothing written");
    }

    /** The store's close runs what is queued: the writes alone taken on are stored, and a store opened after reads them. */
    @Test
    void writes_alone_taken_on_are_stored_by_the_close() throws InterruptedException {
        CharacterRow row = held("dave");
        CountDownLatch release = new CountDownLatch(1);
        Thread holder = locked(row.id(), release, null);
        List<CompletableFuture<Void>> asked = spam(row.id());
        Thread lettingGo = Thread.ofPlatform().start(() -> {
            try {
                Thread.sleep(300);
            } catch (InterruptedException e) {
                throw new IllegalStateException(e);
            }
            release.countDown();
        });
        store.close();
        lettingGo.join();
        holder.join();
        asked.forEach(CompletableFuture::join);
        store = new PgCharacterStore(one, Fixtures.defaults(), 1);
        assertLastOfEach(store.load("dave").join().orElseThrow());
    }
}
