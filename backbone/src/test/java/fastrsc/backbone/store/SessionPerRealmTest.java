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
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * One session per name per realm: a name logs in once in Radium and once in Kimchi at the same time, each realm's claim
 * guarding its own character, and a second login in the same realm is refused as ever.
 * A deliberate deviation (design §2, D-session-per-realm).
 */
class SessionPerRealmTest {

    private String url;
    private Deployment deployment;
    private WorldNode n1;
    private WorldNode n2;
    private WorldNode n3;
    private PgCharacterStore one;
    private PgCharacterStore two;
    private PgCharacterStore kimchi;

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "session per realm test", Endpoint.Mode.STEPPED);
        n1 = deployment.register(1, "One", Fixtures.RADIUM, false);
        n2 = deployment.register(2, "Two", Fixtures.RADIUM, false);
        n3 = deployment.register(3, "Three", Fixtures.KIMCHI, false);
        one = new PgCharacterStore(n1, Fixtures.defaults(), 2);
        two = new PgCharacterStore(n2, Fixtures.defaults(), 2);
        kimchi = new PgCharacterStore(n3, Fixtures.defaults(), 2);
        one.create(Fixtures.registration("Ann", "pw")).join();
    }

    @AfterEach
    void down() {
        one.close();
        two.close();
        kimchi.close();
        n1.close();
        n2.close();
        n3.close();
        deployment.close();
    }

    private static CharacterRow claimed(PgCharacterStore store, String name) {
        return store.claim(store.loadForLogin(name).join().orElseThrow().row()).join().orElseThrow();
    }

    private long holder(String realm) {
        return Pg.one(url, "SELECT ch.holder FROM characters ch JOIN realms r ON r.id = ch.realm JOIN accounts a ON a.id = ch.account_id"
                + " WHERE a.username = 'Ann' AND r.name = '" + realm + "'");
    }

    private long held() {
        return Pg.one(url, "SELECT count(*) FROM game_sessions s JOIN accounts a ON a.id = s.account_id WHERE a.username = 'Ann'"
                + " AND s.world IS NOT NULL");
    }

    @Test
    void a_name_logs_in_once_in_each_realm_at_the_same_time() {
        CompletableFuture<CharacterRow> radium = CompletableFuture.supplyAsync(() -> claimed(one, "Ann"));
        CompletableFuture<CharacterRow> inKimchi = CompletableFuture.supplyAsync(() -> claimed(kimchi, "Ann"));
        CharacterRow r = radium.join();
        CharacterRow k = inKimchi.join();
        assertTrue(r.id() != k.id(), "a character of each realm");
        assertEquals(2, held(), "a session in each realm, a deliberate deviation (design §2, D-session-per-realm)");
        assertTrue(holder(Fixtures.RADIUM) != 0 && holder(Fixtures.KIMCHI) != 0, "each character held by its own session");

        one.save(Fixtures.played(r, 1)).join();
        kimchi.save(Fixtures.played(k, 2)).join();
        one.saveAndRelease(Fixtures.played(r, 3)).join();
        assertEquals(0, holder(Fixtures.RADIUM));
        assertTrue(holder(Fixtures.KIMCHI) != 0, "a logout in one realm leaves the other's session as it is");
        kimchi.save(Fixtures.played(k, 4)).join();
        kimchi.saveAndRelease(Fixtures.played(k, 5)).join();
        assertEquals(0, held());
    }

    @Test
    void a_second_login_in_the_same_realm_is_refused_while_the_other_realm_plays() {
        claimed(kimchi, "Ann");
        claimed(one, "Ann");
        assertTrue(two.claim(two.loadForLogin("Ann").join().orElseThrow().row()).join().isEmpty(),
                "already logged in, on another world of the realm");
        assertTrue(kimchi.claim(kimchi.loadForLogin("Ann").join().orElseThrow().row()).join().isEmpty(),
                "already logged in, on its own realm's world");
        assertEquals(2, held());
    }

    @Test
    void a_hop_within_a_realm_leaves_the_other_realms_session_as_it_is() {
        CharacterRow k = claimed(kimchi, "Ann");
        long kimchiHolder = holder(Fixtures.KIMCHI);
        CharacterRow r = claimed(one, "Ann");
        one.saveAndRelease(Fixtures.played(r, 7)).join();
        CharacterRow hopped = claimed(two, "Ann");
        assertEquals(Fixtures.played(r, 7).x(), hopped.x(), "the hop reads what the last world saved");
        assertEquals(kimchiHolder, holder(Fixtures.KIMCHI), "Kimchi's character keeps its holder through Radium's hop");
        kimchi.save(Fixtures.played(k, 8)).join();
        two.saveAndRelease(Fixtures.played(hopped, 9)).join();
        kimchi.saveAndRelease(Fixtures.played(k, 10)).join();
        assertEquals(0, held());
    }

    @Test
    void the_online_limit_counts_each_realm_on_its_own() {
        Pg.exec(url, "UPDATE users SET online_limit = 1 WHERE id = (SELECT user_id FROM accounts WHERE username = 'Ann')");
        claimed(one, "Ann");
        claimed(kimchi, "Ann");
        assertEquals(2, held(), "the name online in Radium counts nothing against Kimchi's login");
        one.create(Fixtures.registration("Bob", "pw")).join();
        Pg.exec(url, "UPDATE accounts SET user_id = (SELECT user_id FROM accounts WHERE username = 'Ann') WHERE username = 'Bob'");
        for (PgCharacterStore s : List.of(two, kimchi)) {
            assertInstanceOf(OnlineLimitReached.class, assertThrows(CompletionException.class,
                    () -> s.claim(s.loadForLogin("Bob").join().orElseThrow().row()).join()).getCause(),
                    "Ann counts against Bob's login in each realm");
        }
    }

    @Test
    void a_crashed_worlds_sessions_are_freed_without_touching_the_other_realms() {
        CharacterRow k = claimed(kimchi, "Ann");
        claimed(one, "Ann");
        long kimchiHolder = holder(Fixtures.KIMCHI);
        Pg.exec(url, "UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = 1");
        assertEquals(List.of(1), n2.heartbeat(), "world 1 reaped");
        assertEquals(0, holder(Fixtures.RADIUM), "its character let go");
        assertEquals(kimchiHolder, holder(Fixtures.KIMCHI), "Kimchi's character keeps its holder: the epochs of two realms may be equal");
        assertEquals(1, held());
        claimed(two, "Ann");
        kimchi.save(Fixtures.played(k, 11)).join();
        assertEquals("2,3", Pg.text(url, "SELECT string_agg(s.world::text, ',' ORDER BY s.world) FROM game_sessions s"
                + " JOIN accounts a ON a.id = s.account_id WHERE a.username = 'Ann' AND s.world IS NOT NULL"));
    }
}
