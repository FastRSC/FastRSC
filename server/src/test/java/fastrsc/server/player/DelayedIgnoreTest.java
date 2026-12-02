package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.Settings;
import fastrsc.server.TestWorld;
import fastrsc.server.event.GameEvent;
import fastrsc.server.login.Logins;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.config.ConfSettings;
import org.junit.jupiter.api.Test;

/**
 * The delayed ignore (194): the name is ignored at once and taken off once, 150 s later; a second 194 of the name while
 * one waits replaces it, so one waits per name: a deliberate deviation (design §2, D-delayed-ignore-once). Upstream's
 * event never stops (FriendHandler.java:203-216). Once the player has logged out the event stops without its run,
 * a deliberate deviation (design §2, U251). A delayed ignore still waiting at a logout is kept in the logout's row with its
 * time, the player's cache untouched while online, and the next login takes it off once that time has passed:
 * a deliberate deviation (design §2, D-delayed-ignore-expires).
 * Runs only with {@code -Dfastrsc.dataRoot}.
 */
class DelayedIgnoreTest {

    private static long delayed(GameWorld world) {
        // As the tick's cleanup leaves the store: a replaced event is stopped and taken out there.
        world.events.cleanup();
        return world.events.tracked().stream().filter(e -> e.name().equals("Delayed ignore")).count();
    }

    private static void runFor(GameWorld world, long ticks) {
        for (long t = 0; t < ticks; t++) {
            world.events.runNonPlayer();
            world.events.cleanup();
        }
    }

    private static Friends friends(GameWorld world) throws Exception {
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        Friends friends = new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {})
                .packets()
                .friends();
        friends.wire(new fastrsc.server.social.LocalBackbone(java.util.List.of(), h -> null), java.util.List::of, false);
        return friends;
    }

    /** The cache a logout's row would carry: the player's, with its waiting delayed ignores. */
    private static java.util.Map<String, Object> row(Player p) {
        java.util.Map<String, Object> cache = new java.util.TreeMap<>(p.cache);
        Friends.keepDelayedIgnores(p, cache);
        return cache;
    }

    private static long count(Player p, long hash) {
        return p.ignores.stream().filter(h -> h == hash).count();
    }

    @Test
    void the_ignore_comes_off_once_and_its_event_stops() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Friends friends = friends(world);
        Player p = TestWorld.player(world, "ignorer", 1, 120, 648);
        long hash = Logins.usernameToHash("pest");
        long every = (long) Math.ceil(150000.0 / world.gameTick);

        friends.handle(p, Inbound.Op.SOCIAL_ADD_DELAYED_IGNORE, "pest");
        assertTrue(p.ignores.contains(hash));
        assertEquals(1, delayed(world));
        runFor(world, every);
        assertFalse(p.ignores.contains(hash), "taken off after 150 s");
        assertEquals(0, delayed(world), "and the event stopped");

        p.ignores.add(hash);
        runFor(world, every * 2);
        assertTrue(p.ignores.contains(hash), "an ignore added after it stays");
    }

    @Test
    void many_adds_of_a_name_leave_one_event_which_takes_each_off() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Friends friends = friends(world);
        Player p = TestWorld.player(world, "ignorer", 1, 120, 648);
        long pest = Logins.usernameToHash("pest");
        long other = Logins.usernameToHash("other");
        long every = (long) Math.ceil(150000.0 / world.gameTick);

        for (int i = 0; i < 5; i++) {
            friends.handle(p, Inbound.Op.SOCIAL_ADD_DELAYED_IGNORE, "pest");
        }
        friends.handle(p, Inbound.Op.SOCIAL_ADD_DELAYED_IGNORE, "other");
        assertEquals(5, count(p, pest), "each add listed, as upstream's");
        assertEquals(2, delayed(world), "one waiting per name");

        // A later add of the name replaces its event: 150 s from the last add.
        runFor(world, every / 2);
        friends.handle(p, Inbound.Op.SOCIAL_ADD_DELAYED_IGNORE, "pest");
        assertEquals(2, delayed(world));
        runFor(world, every - every / 2);
        assertFalse(p.ignores.contains(other), "the other name off at its 150 s");
        assertEquals(6, count(p, pest), "the name's event moved to its last add");
        assertEquals(1, delayed(world));
        runFor(world, every / 2);
        assertEquals(0, count(p, pest), "every add of it taken off");
        assertEquals(0, delayed(world), "nothing left waiting");
    }

    @Test
    void a_name_taken_off_by_hand_stops_its_event() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Friends friends = friends(world);
        Player p = TestWorld.player(world, "ignorer", 1, 120, 648);
        for (int i = 0; i < 50; i++) {
            friends.handle(p, Inbound.Op.SOCIAL_ADD_DELAYED_IGNORE, "pest" + i);
            friends.handle(p, Inbound.Op.SOCIAL_REMOVE_IGNORE, "pest" + i);
        }
        assertEquals(0, delayed(world), "nothing waits for a name no longer listed");
        friends.handle(p, Inbound.Op.SOCIAL_ADD_DELAYED_IGNORE, "pest");
        friends.handle(p, Inbound.Op.SOCIAL_ADD_DELAYED_IGNORE, "pest");
        friends.handle(p, Inbound.Op.SOCIAL_REMOVE_IGNORE, "pest");
        assertEquals(1, delayed(world), "the name still listed once: its event waits");
    }

    @Test
    void a_logged_out_players_event_stops_without_its_run() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Friends friends = friends(world);
        Player p = TestWorld.player(world, "ignorer", 1, 120, 648);
        long hash = Logins.usernameToHash("pest");
        long every = (long) Math.ceil(150000.0 / world.gameTick);

        friends.handle(p, Inbound.Op.SOCIAL_ADD_DELAYED_IGNORE, "pest");
        p.removed = true;
        runFor(world, every);
        assertEquals(0, delayed(world), "a logged-out player's event stops, a deliberate deviation (design §2, U251)");
        assertTrue(p.ignores.contains(hash), "its run no longer touches the dropped session");
    }

    @Test
    void a_delayed_ignore_kept_over_a_logout_comes_off_at_a_login_once_due() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        long[] wall = {1_700_000_000_000L};
        world.clock = fastrsc.server.tick.GameClock.live(world.gameTick, world::tick, () -> wall[0]);
        Friends friends = friends(world);
        Player p = TestWorld.player(world, "ignorer", 1, 120, 648);
        long hash = Logins.usernameToHash("pest");

        friends.handle(p, Inbound.Op.SOCIAL_ADD_DELAYED_IGNORE, "pest");
        friends.handle(p, Inbound.Op.SOCIAL_ADD_DELAYED_IGNORE, "pest");
        assertFalse(p.cache.containsKey("delayed_ignores"), "online, the player's cache untouched, as upstream's");
        Object kept = row(p).get("delayed_ignores");
        assertEquals(hash + ":" + (wall[0] + 150_000) + ":2", kept, "kept in the logout's row with its time and its adds");
        p.removed = true;

        // Back 100 s on: still listed, and it waits for the 50 s left.
        wall[0] += 100_000;
        Player back = TestWorld.player(world, "ignorer", 2, 120, 648);
        back.ignores.addAll(p.ignores);
        back.cache.put("delayed_ignores", kept);
        friends.entered(back);
        assertEquals(2, count(back, hash), "not yet due");
        assertFalse(back.cache.containsKey("delayed_ignores"), "out of the cache at the login, waiting in memory");
        assertEquals(kept, row(back).get("delayed_ignores"), "a logout now keeps it again");
        runFor(world, (long) Math.ceil(50_000.0 / world.gameTick));
        assertEquals(0, count(back, hash), "off at its time");
        assertFalse(row(back).containsKey("delayed_ignores"), "nothing kept once it ran");

        // Back after its time: off at the login.
        Player late = TestWorld.player(world, "ignorer", 3, 120, 648);
        late.ignores.addAll(p.ignores);
        late.cache.put("delayed_ignores", kept);
        wall[0] += 1_000_000;
        friends.entered(late);
        assertEquals(0, count(late, hash), "due: taken off before the list is sent");
        assertFalse(late.cache.containsKey("delayed_ignores"));
        assertFalse(row(late).containsKey("delayed_ignores"));
    }

    @Test
    void a_name_taken_off_by_hand_is_no_longer_kept() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Friends friends = friends(world);
        Player p = TestWorld.player(world, "ignorer", 1, 120, 648);
        friends.handle(p, Inbound.Op.SOCIAL_ADD_DELAYED_IGNORE, "pest");
        assertTrue(row(p).containsKey("delayed_ignores"));
        friends.handle(p, Inbound.Op.SOCIAL_REMOVE_IGNORE, "pest");
        assertFalse(row(p).containsKey("delayed_ignores"));
        assertFalse(p.cache.containsKey("delayed_ignores"));
    }
}
