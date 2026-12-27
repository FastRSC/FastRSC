package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.DeploymentConfig;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.Worlds;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.protocol.ChatCipher;
import java.nio.file.Path;
import java.time.Duration;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A name logged in once in each realm at the same time, live, over real sockets: Radium's worlds 1 and 2, Kimchi's world
 * 3. Ann plays on world 1 and on world 3; a third login in Radium is refused. Bob, on world 2, sees her on world 1, the
 * one of his realm; his private message reaches both of her sessions once each, and he is told once that it went. A
 * friend Ann adds on world 1 is on her list on world 3 too, and saved with her, not at once. When she leaves world 1, Bob
 * sees her on world 3, never offline between; a friend she then takes off on world 3, unsaved, is off the list her login
 * on world 2 reads, the change read off the bus by its claim; when she logs into world 2, his own, he sees her there; when she then leaves
 * world 3 he is told nothing; when she leaves world 2, offline. A global line Ann says on either world reaches every
 * session: her own, once; her other one, in the other realm, once; Bob.
 * A deliberate deviation (design §2, D-session-per-realm); a deliberate deviation (design §2, D-pm-every-realm);
 * a deliberate deviation (design §2, D-socials-every-realm).
 */
class BothRealmsEngineTest {

    private static final String MESSAGE = "Hello both";
    private static final Duration WAIT = Duration.ofSeconds(15);

    private static DeploymentConfig.World world(int number, String name, String realm, Path root, Path logs) {
        Map<String, String> overrides = new LinkedHashMap<>();
        overrides.put("server_name", name);
        overrides.put("server_port", "0");
        overrides.put("session_id_sender_timer", "0");
        overrides.put("want_global_rules_agreement", "false");
        return new DeploymentConfig.World(number, name, realm, root, Deployed.CONF, overrides, false, 4, logs, true);
    }

    @Test
    void a_name_plays_in_both_realms_and_its_socials_follow_it(@TempDir Path logs) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Deployed.accounts(url, root, "Ann", "Bob", "Cat");
        RsaKeys keys = RsaKeys.load(root);
        List<DeploymentConfig.World> worlds = List.of(world(1, "One", Fixtures.RADIUM, root, logs),
                world(2, "Two", Fixtures.RADIUM, root, logs), world(3, "Three", Fixtures.KIMCHI, root, logs));
        DeploymentConfig config = new DeploymentConfig(Deployed.database(url), false, Fixtures.EXPIRY, Duration.ofSeconds(2),
                Duration.ofMinutes(10), java.util.OptionalInt.empty(), List.of(Fixtures.RADIUM, Fixtures.KIMCHI), worlds, Map.of(), "off");
        try (Worlds booted = Worlds.boot(config)) {
            // Kimchi's characters, made at its world's boot, logged in before in Lumbridge as Radium's are: a first login lands
            // on Tutorial Island, where global chat is closed.
            Pg.exec(url, "UPDATE characters SET x = 120, y = 648, last_login_ws = 1 WHERE realm = (SELECT id FROM realms WHERE name = '"
                    + Fixtures.KIMCHI + "')");
            int one = booted.worlds().get(0).server().port();
            int two = booted.worlds().get(1).server().port();
            int three = booted.worlds().get(2).server().port();
            try (Client bob = login(two, "Bob", keys)) {
                Client annOne = login(one, "Ann", keys);
                Client annThree = login(three, "Ann", keys);
                try (Client again = Client.connect(two, "Ann")) {
                    again.sendLogin(Deployed.PASSWORD, keys);
                    assertEquals(Client.ACCOUNT_LOGGEDIN, again.answer(), "a second login in Radium is already logged in");
                }
                // Both presences reach world 2 at its tick boundaries.
                bob.await(f -> false, Duration.ofSeconds(3));

                // A deliberate deviation (design §2, D-pm-every-realm).
                annOne.privateMessage("Global$", "hello from radium");
                heardOnce(annOne, "Hello from radium", "Ann's own line on world 1");
                heardOnce(annThree, "Hello from radium", "her session in Kimchi reads her line from Radium");
                heardOnce(bob, "Hello from radium", "Bob reads it");
                annThree.privateMessage("Global$", "hello from kimchi");
                heardOnce(annThree, "Hello from kimchi", "Ann's own line on world 3");
                heardOnce(annOne, "Hello from kimchi", "her session in Radium reads her line from Kimchi");
                heardOnce(bob, "Hello from kimchi", "Bob reads it");

                bob.addFriend("Ann");
                Client.FriendUpdate seen = annUpdate(bob);
                assertEquals(4, seen.status(), "online on another world");
                assertEquals("One", seen.worldName(), "the world of Bob's own realm, a deliberate deviation (design §2, D-pm-every-realm)");

                bob.privateMessage("Ann", MESSAGE);
                assertNotNull(bob.await(f -> f.opcode() == Client.MESSAGE_SENT, WAIT), "Bob is told it went");
                assertEquals(MESSAGE, received(annOne), "world 1's session has it");
                assertEquals(MESSAGE, received(annThree), "world 3's session has it, a deliberate deviation (design §2, D-pm-every-realm)");
                assertNull(bob.await(f -> f.opcode() == Client.MESSAGE_SENT, Duration.ofSeconds(2)), "Bob is told once");
                assertNull(annOne.await(f -> f.opcode() == Client.MESSAGE_RECEIVED, Duration.ofSeconds(1)), "once each");
                assertNull(annThree.await(f -> f.opcode() == Client.MESSAGE_RECEIVED, Duration.ofSeconds(1)), "once each");

                annOne.addFriend("Cat");
                Client.Frame twin = annThree.await(f -> f.opcode() == Client.FRIEND_UPDATE && Client.FriendUpdate.of(f).name().equals("Cat"),
                        WAIT);
                assertNotNull(twin, "the friend added on world 1 is listed on world 3:"
                        + " a deliberate deviation (design §2, D-socials-every-realm)");
                assertEquals(0, Client.FriendUpdate.of(twin).status(), "Cat is offline");
                assertEquals(0, Pg.one(url, CAT), "the friend is saved with Ann, not at once:"
                        + " a deliberate deviation (design §2, D-socials-every-realm)");

                bob.await(f -> false, Duration.ofSeconds(2));
                assertTrue(annOne.logOut(WAIT), "Ann leaves world 1");
                annOne.close();
                Client.FriendUpdate moved = annUpdate(bob);
                assertEquals(4, moved.status(), "still online, never offline between");
                assertEquals("Three", moved.worldName(), "on the other realm's world");
                long deadline = System.nanoTime() + WAIT.toNanos();
                while (Pg.one(url, CAT) == 0) {
                    assertTrue(System.nanoTime() < deadline, "the friend written by her logout's save");
                    Thread.sleep(50);
                }

                annThree.removeFriend("Cat");
                annThree.await(f -> false, Duration.ofSeconds(1));
                Client annTwo = login(two, "Ann", keys);
                assertNull(annTwo.await(f -> f.opcode() == Client.FRIEND_UPDATE && Client.FriendUpdate.of(f).name().equals("Cat"),
                        Duration.ofSeconds(3)), "Cat taken off on world 3 and not saved, read off the bus by the login's claim:"
                        + " a deliberate deviation (design §2, D-socials-every-realm)");
                Client.FriendUpdate here = annUpdate(bob);
                assertEquals(6, here.status(), "on Bob's own world now");
                assertEquals("Two", here.worldName());

                bob.await(f -> false, Duration.ofSeconds(2));
                assertTrue(annThree.logOut(WAIT), "Ann leaves world 3");
                annThree.close();
                assertNull(bob.await(f -> f.opcode() == Client.FRIEND_UPDATE && Client.FriendUpdate.of(f).name().equals("Ann"),
                        Duration.ofSeconds(4)), "what Bob is shown stays as it is");

                assertTrue(annTwo.logOut(WAIT), "Ann leaves world 2");
                annTwo.close();
                assertEquals(0, annUpdate(bob).status(), "offline once she is logged in nowhere");
                assertTrue(bob.logOut(WAIT), "Bob logs out");
            }
        }
        assertEquals(0, Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world IS NOT NULL"), "every session released");
        assertEquals(0, Pg.one(url, CAT), "the lists as her last sessions saved them");
    }

    private static final String CAT = "SELECT count(*) FROM account_friends f JOIN accounts a ON a.id = f.account_id"
            + " WHERE a.username = 'Ann' AND f.name = 'Cat'";

    /** {@code c} is shown Ann's global line {@code line}, and only once. */
    private static void heardOnce(Client c, String line, String what) throws Exception {
        java.util.function.Predicate<Client.Frame> shown = f -> f.payload() != null
                && new String(f.payload(), java.nio.charset.StandardCharsets.UTF_8).contains("[@gre@Ann@ora@]: @cya@" + line);
        assertNotNull(c.await(shown, WAIT), what);
        assertNull(c.await(shown, Duration.ofSeconds(1)), what + ", once");
    }

    private static Client.FriendUpdate annUpdate(Client c) throws Exception {
        Client.Frame f = c.await(fr -> fr.opcode() == Client.FRIEND_UPDATE && Client.FriendUpdate.of(fr).name().equals("Ann"), WAIT);
        assertNotNull(f, c.name + " is told of Ann");
        return Client.FriendUpdate.of(f);
    }

    private static String received(Client c) throws Exception {
        Client.Frame f = c.await(fr -> fr.opcode() == Client.MESSAGE_RECEIVED, WAIT);
        assertNotNull(f, c.name + " receives the message");
        List<String> from = f.strings();
        assertEquals("Bob", from.get(0));
        byte[] p = f.payload();
        int at = from.get(0).length() + 1 + from.get(1).length() + 1 + 4;
        return ChatCipher.decode(Arrays.copyOfRange(p, at, p.length));
    }

    private static Client login(int port, String name, RsaKeys keys) throws Exception {
        Client c = Client.connect(port, name);
        c.sendLogin(Deployed.PASSWORD, keys);
        int answer = c.answer();
        assertEquals(0x40, answer & 0x40, name + "'s login: " + answer);
        assertNotNull(c.await(f -> true, Duration.ofSeconds(10)), name + " entered the world");
        return c;
    }
}
