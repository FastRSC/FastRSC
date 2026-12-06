package fastrsc.backbone.social;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.MemoryBus;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.function.Function;
import org.junit.jupiter.api.Test;

/**
 * Socials across worlds, which upstream has no counterpart for (design §2): friends, presence, private messages and
 * privacy across worlds and realms, a hop, a crash. Every world ticks in lockstep, so the whole log is the same on
 * every run and on either transport.
 */
class CrossWorldTest {

    /** The scenario on a fresh database: every world's log, by tick then world. */
    private static List<String> scenario(Function<String, Deployment> deploy) {
        String url = Pg.fresh();
        try (Deployment d = deploy.apply(url)) {
            WorldNode n1 = d.register(1, "One", Fixtures.RADIUM, false);
            WorldNode n2 = d.register(2, "Two", Fixtures.RADIUM, false);
            WorldNode n3 = d.register(3, "Three", Fixtures.KIMCHI, false);
            SimWorld one = new SimWorld(n1);
            SimWorld two = new SimWorld(n2);
            SimWorld three = new SimWorld(n3);
            Lockstep lockstep = new Lockstep(List.of(one, two, three));

            one.register("Alice").register("Bob");
            two.register("Carol");
            lockstep.step();
            one.login("Alice");
            two.login("Bob");
            three.login("Carol");
            lockstep.step();
            // A friend on another world shows online there, by number and name.
            one.addFriend("Alice", "Bob");
            three.addFriend("Carol", "Alice");
            lockstep.step();
            // Bob adds her back: she hears of it at her world's next boundary.
            two.addFriend("Bob", "Alice");
            lockstep.steps(2);
            one.message("Alice", "Bob", "hello from One");
            two.message("Bob", "Alice", "hello from Two");
            lockstep.steps(2);
            // Blocking everyone takes him off her list everywhere; her message then does not reach him.
            two.blockPrivate("Bob", 2);
            lockstep.step();
            one.message("Alice", "Bob", "are you there");
            lockstep.step();
            two.blockPrivate("Bob", 0);
            lockstep.step();
            // A hop is a logout and a login: the new world refuses until the old world's final save commits.
            two.logout("Bob");
            three.login("Bob");
            lockstep.step();
            three.login("Bob");
            lockstep.steps(2);
            // Online in Kimchi, Bob logs into Radium too: a session in each realm.
            one.login("Bob");
            lockstep.step();
            // World Three crashes: once its heartbeat is stale another world reaps it; Bob, online on world One, stays
            // online to Alice, and a second login of his in Radium is refused.
            Pg.exec(url, "UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = 3");
            lockstep = new Lockstep(List.of(one, two));
            assertEquals(List.of(3), n1.heartbeat());
            lockstep.steps(2);
            one.login("Bob");
            lockstep.steps(2);
            one.logout("Alice");
            lockstep.steps(2);

            List<String> all = new ArrayList<>();
            all.addAll(one.log());
            all.addAll(two.log());
            all.addAll(three.log());
            all.sort(Comparator.comparingInt((String s) -> Integer.parseInt(s.substring(0, s.indexOf(' '))))
                    .thenComparing(s -> s.split(" ")[1]));
            for (SimWorld w : List.of(one, two, three)) {
                w.store.close();
            }
            n1.close();
            n2.close();
            n3.close();
            return all;
        }
    }

    @Test
    void socials_across_worlds_and_realms() {
        List<String> log = scenario(url -> Fixtures.pg(url, "cross world", Endpoint.Mode.STEPPED));
        // A line's tick is the world's last tick: what arrives from another world applies at the boundary after it.
        List<String> expected = List.of(
                "1 w1 Alice registered",
                "1 w1 Bob registered",
                "1 w2 Carol registered",
                "2 w1 Alice logged in",
                "2 w2 Bob logged in",
                "2 w3 Carol logged in",
                // FriendHandler's add sends the update twice when the friend blocks no one and has not added back.
                "3 w1 Alice sees Bob online on 2 Two",
                "3 w1 Alice sees Bob online on 2 Two",
                "3 w3 Carol sees Alice online on 1 One",
                "3 w3 Carol sees Alice online on 1 One",
                // Bob adds her back: she has him, so she is told, on her own world, at its next boundary.
                "4 w1 Alice sees Bob online on 2 Two",
                "4 w2 Bob sees Alice online on 1 One",
                "4 w2 Bob sees Alice online on 1 One",
                "6 w1 Alice sent Bob: hello from One",
                "6 w1 Alice got from Bob: hello from Two",
                "6 w2 Bob sent Alice: hello from Two",
                "6 w2 Bob got from Alice: hello from One",
                // Blocking everyone: offline to her; her message is then refused without a word, as upstream's is.
                "8 w1 Alice sees Bob offline",
                "10 w1 Alice sees Bob online on 2 Two",
                // The hop: Two's final save commits within the tick, before Three's claim in the same tick.
                "11 w1 Alice sees Bob offline",
                "11 w1 Alice sees Bob online on 3 Three",
                "11 w2 Bob logged out",
                "11 w3 Bob logged in",
                "11 w3 Bob sees Alice online on 1 One",
                "12 w3 Bob already logged in",
                // His login in her realm shows him on her world: a deliberate deviation (design §2, D-pm-every-realm).
                "14 w1 Bob logged in",
                "14 w1 Alice sees Bob online here, 1 One",
                "14 w1 Bob sees Alice online here, 1 One",
                // Three is reaped: she still sees him on One, never offline between.
                "17 w1 Bob already logged in",
                "19 w1 Alice logged out",
                "19 w1 Bob sees Alice offline");
        assertEquals(String.join("\n", expected), String.join("\n", log));
    }

    /**
     * A logout whose final save commits before a tick boundary, its player leaving the world list only at the next tick, as
     * a live world's answer between a tick's start and its boundary leaves it: the boundary between sends no presence the
     * store no longer holds an epoch for, so the logout's retire takes the player's presence off every other world, and off
     * the state a world booting later reads.
     */
    @Test
    void a_logout_answered_after_a_boundary_leaves_its_player_offline_everywhere() {
        String url = Pg.fresh();
        try (Deployment d = Fixtures.pg(url, "late logout", Endpoint.Mode.STEPPED)) {
            WorldNode n1 = d.register(1, "One", Fixtures.RADIUM, false);
            WorldNode n2 = d.register(2, "Two", Fixtures.RADIUM, false);
            SimWorld one = new SimWorld(n1, true);
            SimWorld two = new SimWorld(n2, true);
            Lockstep lockstep = new Lockstep(List.of(one, two));
            one.register("Alice").register("Bob");
            lockstep.step();
            one.login("Bob");
            two.login("Alice");
            lockstep.step();
            two.addFriend("Alice", "Bob");
            lockstep.steps(2);
            long bob = fastrsc.server.login.Logins.usernameToHash("Bob");
            assertTrue(two.backbone.online(bob) != null, "Bob online on Two before his logout");
            one.finalSave("Bob");
            lockstep.step();
            one.leave("Bob");
            lockstep.steps(2);
            assertTrue(two.log().stream().anyMatch(l -> l.endsWith("w2 Alice sees Bob offline")), String.join("\n", two.log()));
            assertNull(two.backbone.online(bob), "Bob online on Two after his logout");
            WorldNode n3 = d.register(3, "Three", Fixtures.RADIUM, false);
            SimWorld three = new SimWorld(n3, true);
            assertNull(three.backbone.online(bob), "Bob online on a world booted after his logout");
            for (SimWorld w : List.of(one, two, three)) {
                w.store.close();
            }
            n1.close();
            n2.close();
            n3.close();
        }
    }

    /** The same inputs give the same log on every run, and the in-memory transport gives the same log as Postgres. */
    @Test
    void deterministic_on_either_transport() {
        List<String> pg = scenario(url -> Fixtures.pg(url, "cross world pg", Endpoint.Mode.STEPPED));
        assertEquals(pg, scenario(url -> Fixtures.pg(url, "cross world pg again", Endpoint.Mode.STEPPED)));
        assertEquals(pg, scenario(url -> Fixtures.memory(url, "cross world memory", new MemoryBus(Endpoint.Mode.STEPPED))));
        assertTrue(pg.size() > 20);
    }
}
