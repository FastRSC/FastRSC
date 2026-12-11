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
import fastrsc.backbone.social.Wire;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.HeldByMap;
import java.util.Optional;
import java.util.concurrent.CompletionException;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * A session a map login holds (docs/2026-11-24-world-map.md §7.8, {@code game_sessions.via_map}): a direct login's claim
 * of the character on another world is told the world holding it, to ask it to yield (a map login's too, which its world
 * answers as already logged in); a claim meeting any other session is refused as ever. A deliberate deviation (design §2, D-map-control).
 */
class HeldByMapTest {

    private String url;
    private Deployment deployment;
    private WorldNode n1;
    private WorldNode n2;
    private PgCharacterStore one;
    private PgCharacterStore two;

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "held by map test", Endpoint.Mode.STEPPED);
        n1 = deployment.register(1, "One", Fixtures.RADIUM, false);
        n2 = deployment.register(2, "Two", Fixtures.RADIUM, false);
        one = new PgCharacterStore(n1, Fixtures.defaults(), 2);
        two = new PgCharacterStore(n2, Fixtures.defaults(), 2);
        one.create(Fixtures.registration("Ann", "pw")).join();
    }

    @AfterEach
    void down() {
        one.close();
        two.close();
        n1.close();
        n2.close();
        deployment.close();
    }

    /** The claim of Ann on {@code store}, after a login's read when {@code read}, else after a load. */
    private static Optional<CharacterRow> claim(PgCharacterStore store, boolean read, boolean viaMap) {
        CharacterRow loaded = read ? store.loadForLogin("Ann").join().orElseThrow().row() : store.load("Ann").join().orElseThrow();
        return store.claim(loaded, viaMap).join();
    }

    private boolean viaMap() {
        return Pg.one(url, "SELECT count(*) FROM game_sessions s JOIN accounts a ON a.id = s.account_id WHERE a.username = 'Ann'"
                + " AND s.world IS NOT NULL AND s.via_map") == 1;
    }

    @Test
    void a_direct_login_on_another_world_is_told_the_map_logins_world() {
        CharacterRow held = claim(one, true, true).orElseThrow();
        assertTrue(viaMap(), "held by a map login");
        for (boolean read : new boolean[] {true, false}) {
            HeldByMap e = assertInstanceOf(HeldByMap.class,
                    assertThrows(CompletionException.class, () -> claim(two, read, false)).getCause());
            assertEquals(1, e.world, "the world to ask");
        }
        assertInstanceOf(HeldByMap.class, assertThrows(CompletionException.class, () -> claim(two, true, true)).getCause(),
                "a map login told too, which the world answers as already logged in: it never takes over");
        assertTrue(claim(one, true, false).isEmpty(), "on the session's own world the world itself yields it");

        one.saveAndRelease(Fixtures.played(held, 1)).join();
        claim(two, true, false).orElseThrow();
        assertTrue(!viaMap(), "every claim writes its own login's kind");
        assertTrue(claim(one, false, false).isEmpty(), "a direct login's session is refused as ever");
        assertTrue(claim(one, true, true).isEmpty(), "and a map login meeting it too");
    }

    @Test
    void the_yield_is_one_bus_message() {
        assertEquals("Ann", Wire.mapYield(Wire.mapYield(2, "Ann").body()));
        assertEquals(Wire.MAP_YIELD, Wire.mapYield(2, "Ann").kind());
    }
}
