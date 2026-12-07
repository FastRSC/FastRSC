package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.OnlineLimitReached;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.concurrent.CountDownLatch;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * The online limit at the session claim (docs/2026-11-27-users-and-accounts.md, The online limit): a user's characters
 * logged in in a realm, over every world of it, are at most their limit, and each realm has its own count; the next
 * claim fails with {@link OnlineLimitReached} and writes nothing. Claims of one user's accounts at once on several worlds
 * never pass it together; a logout frees a place; a claim of an account already counted is not counted twice; a crashed
 * world's sessions count none once its heartbeat is stale; another user's characters are not theirs. A limit per person,
 * a deliberate deviation (design §2, D-online-limit).
 */
class OnlineLimitTest {

    private String url;
    private Deployment deployment;
    private final List<WorldNode> nodes = new ArrayList<>();
    private final List<PgCharacterStore> stores = new ArrayList<>();
    private PgCharacterStore one;
    private PgCharacterStore two;
    private PgCharacterStore kimchi;

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "online limit test", Endpoint.Mode.STEPPED);
        one = world(1, Fixtures.RADIUM);
        two = world(2, Fixtures.RADIUM);
        kimchi = world(3, Fixtures.KIMCHI);
    }

    @AfterEach
    void down() {
        stores.forEach(PgCharacterStore::close);
        nodes.forEach(WorldNode::close);
        deployment.close();
    }

    private PgCharacterStore world(int number, String realm) {
        WorldNode node = deployment.register(number, "W" + number, realm, false);
        nodes.add(node);
        PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 2);
        stores.add(store);
        return store;
    }

    /** Accounts each made by a registration, then all given to the first one's user, whose limit is {@code limit}. */
    private void user(int limit, String... names) {
        for (String n : names) {
            one.create(Fixtures.registration(n, "pw")).join();
        }
        Pg.exec(url, "UPDATE accounts SET user_id = (SELECT user_id FROM accounts WHERE username = '" + names[0] + "')"
                + " WHERE username IN ('" + String.join("', '", names) + "')");
        Pg.exec(url, "UPDATE users SET online_limit = " + limit + " WHERE id = (SELECT user_id FROM accounts WHERE username = '"
                + names[0] + "')");
    }

    /** The claim of {@code name} on {@code store}, after a login's read on every other call, else after a load. */
    private static Optional<CharacterRow> claim(PgCharacterStore store, String name, boolean read) {
        CharacterRow loaded = read ? store.loadForLogin(name).join().orElseThrow().row() : store.load(name).join().orElseThrow();
        return store.claim(loaded).join();
    }

    private static void refused(PgCharacterStore store, String name, boolean read) {
        assertInstanceOf(OnlineLimitReached.class, assertThrows(CompletionException.class, () -> claim(store, name, read)).getCause(),
                name + " is over the limit");
    }

    private long held() {
        return Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world IS NOT NULL");
    }

    @Test
    void the_limit_holds_over_every_world_of_a_realm_each_realm_its_own_and_a_logout_frees_a_place() {
        user(2, "Ann", "Bea", "Cat", "Dot");
        CharacterRow ann = claim(one, "Ann", true).orElseThrow();
        claim(two, "Bea", false).orElseThrow();
        refused(one, "Cat", true);
        refused(two, "Cat", false);
        claim(kimchi, "Cat", true).orElseThrow();
        claim(kimchi, "Dot", false).orElseThrow();
        refused(kimchi, "Ann", true);
        assertEquals(4, held(), "the limit in each realm; a refused claim takes nothing");
        assertEquals(0, Pg.one(url, "SELECT count(*) FROM characters c JOIN accounts a ON a.id = c.account_id JOIN realms r ON r.id = c.realm"
                + " WHERE a.username = 'Cat' AND r.name = 'radium' AND c.holder <> 0"));

        one.saveAndRelease(Fixtures.played(ann, 1)).join();
        assertTrue(two.claim(two.load("Cat").join().orElseThrow()).join().isPresent(), "a logout frees a place in its realm");
        refused(one, "Ann", true);
        refused(kimchi, "Ann", true);
    }

    @Test
    void the_default_is_300() {
        assertEquals(300, Pg.one(url, "SELECT default_online_limit FROM signup_policy"));
    }

    @Test
    void a_character_online_counts_once_and_another_users_count_not() {
        user(1, "Eve", "Fay");
        one.create(Fixtures.registration("Gus", "pw")).join();
        CharacterRow loaded = one.load("Eve").join().orElseThrow();
        one.claim(loaded).join().orElseThrow();
        assertTrue(two.claim(two.load("Eve").join().orElseThrow()).join().isEmpty(), "Eve again elsewhere is already logged in, as ever");
        assertTrue(one.claim(loaded).join().isEmpty(), "and here");
        refused(two, "Fay", true);
        assertTrue(two.claim(two.load("Gus").join().orElseThrow()).join().isPresent(), "another user's character");
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Eve' AND online_admits(id, (SELECT id FROM realms WHERE name = 'radium'), 30)"),
                "Eve's own session is not among those counted against Eve, so a reconnect taking it back is admitted");
        assertEquals(0, Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Fay' AND online_admits(id, (SELECT id FROM realms WHERE name = 'radium'), 30)"));
    }

    @Test
    void staff_have_no_limit() {
        user(1, "Kai", "Lou", "Max");
        Pg.exec(url, "UPDATE users SET rank = 3 WHERE id = (SELECT user_id FROM accounts WHERE username = 'Kai')");
        claim(one, "Kai", true).orElseThrow();
        claim(two, "Lou", true).orElseThrow();
        claim(kimchi, "Max", false).orElseThrow();
        Pg.exec(url, "UPDATE users SET rank = 8 WHERE id = (SELECT user_id FROM accounts WHERE username = 'Kai')");
        assertEquals(0, Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Max' AND online_admits(id, (SELECT id FROM realms WHERE name = 'radium'), 30)"),
                "a Player Moderator is a player, held to the limit");
    }

    @Test
    void a_crashed_worlds_sessions_count_none_once_its_heartbeat_is_stale() {
        user(2, "Hal", "Ivy", "Jon");
        claim(one, "Hal", true).orElseThrow();
        claim(two, "Ivy", true).orElseThrow();
        refused(one, "Jon", true);
        Pg.exec(url, "UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = 2");
        assertTrue(claim(one, "Jon", true).isPresent(), "world 2's session no longer counts");
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_sessions s JOIN accounts a ON a.id = s.account_id WHERE a.username = 'Ivy'"
                + " AND s.world = 2"), "its session is still held until it is reaped");
    }

    /**
     * Claims of the user's every account at once, on three worlds in two realms, after reads and after loads: exactly the
     * limit are granted in each realm, each round, the rest refused by the limit.
     */
    @Test
    void claims_at_once_on_several_worlds_never_pass_the_limit_together() throws Exception {
        List<String> names = List.of("Kai", "Lea", "Max", "Ned", "Oli", "Pam", "Quin", "Rex", "Sue");
        user(2, names.toArray(String[]::new));
        List<PgCharacterStore> worlds = List.of(one, two, kimchi);
        for (int round = 0; round < 4; round++) {
            CountDownLatch go = new CountDownLatch(1);
            List<CompletableFuture<Optional<CharacterRow>>> claims = new ArrayList<>();
            List<PgCharacterStore> where = new ArrayList<>();
            for (int i = 0; i < names.size(); i++) {
                PgCharacterStore s = worlds.get((i + round) % worlds.size());
                CharacterRow loaded = (i + round) % 2 == 0 ? s.loadForLogin(names.get(i)).join().orElseThrow().row()
                        : s.load(names.get(i)).join().orElseThrow();
                where.add(s);
                claims.add(CompletableFuture.supplyAsync(() -> {
                    try {
                        go.await();
                    } catch (InterruptedException e) {
                        throw new IllegalStateException(e);
                    }
                    return s.claim(loaded).join();
                }, Thread::startVirtualThread));
            }
            Thread.sleep(20);
            go.countDown();
            List<Integer> granted = new ArrayList<>();
            List<CharacterRow> got = new ArrayList<>();
            for (int i = 0; i < claims.size(); i++) {
                try {
                    got.add(claims.get(i).join().orElseThrow());
                    granted.add(i);
                } catch (CompletionException e) {
                    assertInstanceOf(OnlineLimitReached.class, e.getCause());
                }
            }
            assertEquals(2, granted.stream().filter(i -> where.get(i) == kimchi).count(), "round " + round + ": the limit's two of Kimchi's three");
            assertEquals(4, granted.size(), "round " + round + ": and two of Radium's six");
            assertEquals(4, held());
            for (int k = 0; k < granted.size(); k++) {
                where.get(granted.get(k)).saveAndRelease(Fixtures.played(got.get(k), round)).join();
            }
            assertEquals(0, held());
        }
    }
}
