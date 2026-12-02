package fastrsc.server;

import static fastrsc.server.SaneSessionsLiveTest.await;
import static fastrsc.server.SaneSessionsLiveTest.carried;
import static fastrsc.server.SaneSessionsLiveTest.character;
import static fastrsc.server.SaneSessionsLiveTest.heartbeats;
import static fastrsc.server.SaneSessionsLiveTest.inWorld;
import static fastrsc.server.SaneSessionsLiveTest.logOut;
import static fastrsc.server.SaneSessionsLiveTest.loginAnswer;
import static fastrsc.server.SaneSessionsLiveTest.storePickaxes;
import static fastrsc.server.SaneSessionsLiveTest.stored;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.event.GameEvent;
import fastrsc.server.login.Logins;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Membership;
import fastrsc.server.model.player.Player;
import java.net.Socket;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The lifecycle's faults (docs/item-integrity.md §15.4): a throw at any step of an admission leaves no trace of the player
 * in the world and its account free; a throw at a departure's step still takes the player out of everything; a final
 * save whose store call throws, or whose row cannot be built, is the same row asked again until it commits, the account
 * fenced until then; nothing made for a departed player runs. Every structure of the world is checked to agree on who is
 * in it at every tick's end ({@code LiveWorld}). Live worlds over sockets as the custom client; runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class SessionLifecycleLiveTest {

    static final int PICKAXE = SaneSessionsLiveTest.PICKAXE;

    static long hash(String name) {
        return Logins.usernameToHash(name);
    }

    static boolean fenced(LiveWorld w, String name) throws Exception {
        return w.call(() -> w.server.loginsForTest().fence().holds(hash(name)));
    }

    static List<String> disagreements(LiveWorld w) throws Exception {
        return w.call(() -> w.server.membershipDisagreements());
    }

    /** Two more pickaxes in the pack, in the world only: a final row that is not the stored one. */
    static void gainTwo(LiveWorld w, String name) throws Exception {
        w.of(name, p -> {
            p.inventory.add(new Item(PICKAXE, 1, false, false));
            p.inventory.add(new Item(PICKAXE, 1, false, false));
            return null;
        });
    }

    /** A store call that throws outright at a final save: the same row asked again until it commits, the account fenced. */
    static final class StoreThrows {
        @Test
        void a_final_save_whose_store_call_throws_is_asked_again_with_its_row_and_the_account_stays_fenced(@TempDir Path dir)
                throws Exception {
            try (LiveWorld w = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("leaver", 10, 121, 648))) {
                storePickaxes(w, "leaver", 4);
                try (LiveWorld.Client leaver = w.logIn("leaver")) {
                    Thread beats = heartbeats(leaver);
                    gainTwo(w, "leaver");
                    Player left = w.of("leaver", p -> p);
                    w.ticks(20);
                    boolean[] throwing = {true};
                    w.call(() -> {
                        w.server.loginsForTest().lifecycleFault = step -> {
                            if (throwing[0] && step.equals("save:store")) {
                                throw new IllegalStateException("the store call threw");
                            }
                        };
                        return null;
                    });
                    logOut(w, leaver, "leaver");
                    await(() -> inWorld(w, "leaver") == null, "out of the world", 10_000);
                    w.ticks(5);
                    assertTrue(w.call(() -> left.departing), "departing while its save throws");
                    assertTrue(fenced(w, "leaver"), "its account fenced");
                    assertEquals(4, loginAnswer(w, "leaver"), "refused 4 while its final save is not written");
                    assertEquals(4, stored(w, "leaver"), "nothing written");
                    assertTrue(w.log().contains("ALERT the store's save call threw"), "alerted");
                    throwing[0] = false;
                    await(() -> !fenced(w, "leaver"), "the final save asked again and committed", 30_000);
                    beats.interrupt();
                }
                assertEquals(6, stored(w, "leaver"), "the row it left with");
                assertEquals(List.of(), disagreements(w));
                try (LiveWorld.Client again = w.logIn("leaver")) {
                    assertEquals(6L, (long) w.of("leaver", SaneSessionsLiveTest::carried));
                }
            }
        }
    }

    /**
     * A throw at each step of an admission: no trace of the player in the world, and its account free once its final save
     * is answered, where upstream leaves the joiner half logged in, a deliberate deviation (design §2, U161).
     */
    static final class JoinThrows {
        @Test
        void a_join_that_throws_at_any_step_leaves_no_ghost(@TempDir Path dir) throws Exception {
            try (LiveWorld w = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("watcher", 10, 121, 648),
                    new LiveWorld.Character("joiner", 10, 122, 648)); LiveWorld.Client watcher = w.logIn("watcher")) {
                Thread beats = heartbeats(watcher);
                storePickaxes(w, "joiner", 3);
                for (String at : List.of("admit:validate", "admit:tables", "admit:connection", "admit:region", "admit:presence",
                        "admit:events", "admit:entry", "admit:after")) {
                    w.call(() -> {
                        w.server.lifecycleFault = step -> {
                            if (step.equals(at)) {
                                throw new IllegalStateException("a fault at " + at);
                            }
                        };
                        return null;
                    });
                    try (Socket s = w.connect()) {
                        s.getOutputStream().write(w.loginFrame("joiner"));
                        s.getOutputStream().flush();
                        int answer = s.getInputStream().read();
                        assertTrue((answer & 0x40) != 0, at + ": answered as a success: " + answer);
                        s.setSoTimeout(10_000);
                        while (s.getInputStream().read() >= 0) {
                            // what the join sent before its fault, then the close
                        }
                    }
                    w.ticks(2);
                    assertNull(inWorld(w, "joiner"), at + ": no ghost");
                    // Refused on what the row holds, its claim let go at once; a throw while publishing departs it with
                    // a final save, its account held until that commits.
                    await(() -> !fenced(w, "joiner"), at + ": its account free", 20_000);
                    assertEquals(3L, stored(w, "joiner"), at + ": stored as it was");
                    assertEquals(List.of(), disagreements(w), at);
                    assertFalse(w.call(() -> w.server.world().events.tracked().stream().anyMatch(e -> e.running()
                            && e.owner() instanceof Player p && p.username.equalsIgnoreCase("joiner"))), at + ": none of its events runs");
                    assertEquals(1, (int) w.call(() -> w.server.onlineCountForTest()), at + ": the watcher alone online");
                }
                w.call(() -> {
                    w.server.lifecycleFault = step -> {};
                    return null;
                });
                try (LiveWorld.Client joined = w.logIn("joiner")) {
                    assertTrue(inWorld(w, "joiner") != null, "in at once once the fault is gone");
                }
                beats.interrupt();
            }
        }
    }

    /**
     * A session lost while the admission publishes the player (a store answer within its join): the player leaves once it
     * is wholly in the world, out of every structure, its friends told it left.
     */
    static final class LostWhileAdmitting {
        @Test
        void a_session_lost_mid_admission_leaves_once_the_admission_is_whole(@TempDir Path dir) throws Exception {
            try (LiveWorld w = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("watcher", 10, 121, 648),
                    new LiveWorld.Character("joiner", 10, 122, 648)); LiveWorld.Client watcher = w.logIn("watcher")) {
                Thread beats = heartbeats(watcher);
                Player[] joining = {null};
                w.call(() -> {
                    w.server.lifecycleFault = step -> {
                        if (step.equals("admit:region")) {
                            joining[0] = w.server.admittingForTest();
                            w.server.loseSessionForTest(joining[0]);
                        }
                    };
                    return null;
                });
                try (Socket s = w.connect()) {
                    s.getOutputStream().write(w.loginFrame("joiner"));
                    s.getOutputStream().flush();
                    s.setSoTimeout(10_000);
                    while (s.getInputStream().read() >= 0) {
                        // the join's packets, then the close
                    }
                }
                w.ticks(2);
                assertNull(inWorld(w, "joiner"), "no ghost");
                Player p = joining[0];
                assertEquals(Membership.State.GONE, w.call(() -> p.membership.state()));
                assertTrue(w.call(() -> p.region < 0 && !p.announced), "out of its region, its friends told");
                assertFalse(fenced(w, "joiner"), "let go unsaved, its session another world's");
                assertEquals(List.of(), disagreements(w));
                beats.interrupt();
            }
        }
    }

    /**
     * A character whose stored row the load or the join cannot read: its login alone refused before the success goes, its
     * claim let go, and every other login answered as before. Upstream answers a success, then its load throws out of
     * the login thread's pass, which tries it again at every pass and holds back the logins behind it,
     * a deliberate deviation (design §2, D-unloadable-character-refused).
     */
    static final class UnloadableCharacter {
        @Test
        void a_character_that_cannot_be_loaded_fails_its_own_login_only(@TempDir Path dir) throws Exception {
            try (LiveWorld w = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("broken", 10, 121, 648),
                    new LiveWorld.Character("other", 10, 122, 648))) {
                w.exec("INSERT INTO cache_keys (name) VALUES ('poisoned'), ('skull_remaining') ON CONFLICT DO NOTHING");
                List<String> bad = List.of(
                        // an item id past the item table: an import, a staff tool, or an item a content change took out
                        "UPDATE characters SET inv_item = '{99999}', inv_amount = '{1}', inv_noted = '{f}', inv_worn = '{f}'",
                        // a cache value of a type its reader does not take: the load's poison, a Long where it reads an Integer
                        "UPDATE characters SET cache_key = ARRAY[(SELECT id FROM cache_keys WHERE name = 'poisoned')]::smallint[],"
                                + " cache_type = '{3}', cache_value = '{5}'",
                        // the join's skull, an Integer where it reads a Long
                        "UPDATE characters SET cache_key = ARRAY[(SELECT id FROM cache_keys WHERE name = 'skull_remaining')]::smallint[],"
                                + " cache_type = '{0}', cache_value = '{5}'");
                for (String update : bad) {
                    w.exec(update + " WHERE id = " + character("broken"));
                    for (int i = 0; i < 2; i++) {
                        assertEquals(0, loginAnswer(w, "broken"), update + ": refused, not answered a success");
                        assertFalse(fenced(w, "broken"), update + ": its account free");
                    }
                    try (LiveWorld.Client other = w.logIn("other")) {
                        assertTrue(inWorld(w, "other") != null, update + ": the next login answered");
                        logOut(w, other, "other");
                    }
                    await(() -> !fenced(w, "other"), "the other's final save", 20_000);
                    assertEquals(List.of(), disagreements(w), update);
                    w.exec("UPDATE characters SET inv_item = '{}', inv_amount = '{}', inv_noted = '{}', inv_worn = '{}',"
                            + " cache_key = '{}', cache_type = '{}', cache_value = '{}' WHERE id = " + character("broken"));
                }
                assertTrue(w.log().contains("ALERT could not load broken"), "alerted");
                try (LiveWorld.Client fixed = w.logIn("broken")) {
                    assertTrue(inWorld(w, "broken") != null, "in once its row is put right: its claim was let go");
                }
            }
        }
    }

    /** A throw as a departure unpublishes: the player out of everything all the same, its row written. */
    static final class DepartThrows {
        @Test
        void a_departure_that_throws_still_takes_the_player_out_and_its_row_is_written(@TempDir Path dir) throws Exception {
            try (LiveWorld w = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("leaver", 10, 121, 648))) {
                storePickaxes(w, "leaver", 4);
                try (LiveWorld.Client leaver = w.logIn("leaver")) {
                    Thread beats = heartbeats(leaver);
                    gainTwo(w, "leaver");
                    long expected = w.of("leaver", SaneSessionsLiveTest::carried);
                    w.ticks(20);
                    int[] faults = {1};
                    w.call(() -> {
                        w.server.lifecycleFault = step -> {
                            if (step.equals("depart:unpublish") && faults[0]-- > 0) {
                                throw new IllegalStateException("a fault as the player leaves");
                            }
                        };
                        return null;
                    });
                    logOut(w, leaver, "leaver");
                    await(() -> inWorld(w, "leaver") == null, "out of the world", 10_000);
                    assertEquals(List.of(), disagreements(w));
                    await(() -> !fenced(w, "leaver"), "its final save written", 40_000);
                    beats.interrupt();
                    assertEquals(expected, stored(w, "leaver"), "the row it left with");
                }
            }
        }
    }

    /**
     * A save row that cannot be built is a programming bug: the world fails fast, writing every other player but those whose
     * saves go with the broken one's, and exits non-zero. Upstream logs the failed save and plays on,
     * a deliberate deviation (design §2, D-fail-fast).
     */
    static final class UnbuildableRow {
        @Test
        void an_unbuildable_row_stops_the_world_writing_everyone_but_its_joint(@TempDir Path dir) throws Exception {
            try (LiveWorld w = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("broken", 10, 121, 648),
                    new LiveWorld.Character("partner", 10, 122, 648), new LiveWorld.Character("bystander", 10, 123, 648))) {
                for (String name : List.of("broken", "partner", "bystander")) {
                    storePickaxes(w, name, 2);
                }
                try (LiveWorld.Client broken = w.logIn("broken"); LiveWorld.Client partner = w.logIn("partner");
                        LiveWorld.Client bystander = w.logIn("bystander")) {
                    Thread beats = heartbeats(broken, partner, bystander);
                    for (String name : List.of("broken", "partner", "bystander")) {
                        gainTwo(w, name);
                    }
                    // A logout is refused for the first seconds after a login (Player.java:818).
                    w.ticks(20);
                    w.call(() -> {
                        Player a = w.server.world().onlinePlayer.apply(hash("broken"));
                        Player b = w.server.world().onlinePlayer.apply(hash("partner"));
                        w.server.loginsForTest().together(a, b);
                        w.server.loginsForTest().lifecycleFault = step -> {
                            if (step.endsWith(" broken")) {
                                throw new IllegalStateException("a row that cannot be built");
                            }
                        };
                        return null;
                    });
                    // Asked without a call to the game thread, which stops with the world.
                    long until = System.currentTimeMillis() + 30_000;
                    while (w.exitStatus == 0 && System.currentTimeMillis() < until) {
                        try {
                            broken.send(SaneSessionsLiveTest.LOGOUT);
                        } catch (java.io.IOException closed) {
                            // the stop closed it
                        }
                        Thread.sleep(500);
                    }
                    beats.interrupt();
                }
                assertEquals(GameServer.FATAL_STATUS, w.exitStatus);
                assertTrue(w.server.failedFast());
                assertTrue(w.log().contains("ALERT stopping the world for a programming bug: the save row of broken cannot be built"),
                        "alerted:\n" + w.log());
                java.util.regex.Matcher m = java.util.regex.Pattern.compile("ALERT crash report written: (\\S+)").matcher(w.log());
                assertTrue(m.find(), "the crash report named:\n" + w.log());
                java.nio.file.Path report = java.nio.file.Path.of(m.group(1));
                assertTrue(java.nio.file.Files.readString(report.resolve("crash.txt")).contains("the save row of broken cannot be built"));
                String state = java.nio.file.Files.readString(report.resolve("state.txt"));
                assertTrue(state.contains("player broken") && state.contains("player partner") && !state.contains("player bystander"),
                        "the players involved:\n" + state);
                String inbound = java.nio.file.Files.readString(report.resolve("inbound.txt"));
                assertTrue(inbound.contains(" broken ") && !inbound.contains(" bystander "), "their packets:\n" + inbound);
                assertEquals(4, stored(w, "bystander"), "the others written");
                assertEquals(2, stored(w, "broken"), "the broken one not written");
                assertEquals(2, stored(w, "partner"), "nor the one whose saves go with its");
            }
        }
    }

    /**
     * Content holding a player that has left: an event made for it is not taken, and nothing changes its containers; a
     * write through a stale reference after its final row is what the membership check finds.
     */
    static final class ContentReachesDeparted {
        @Test
        void nothing_made_for_a_departed_player_runs_and_its_pack_stays_its_final_row(@TempDir Path dir) throws Exception {
            try (LiveWorld w = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("leaver", 10, 121, 648))) {
                storePickaxes(w, "leaver", 3);
                try (LiveWorld.Client leaver = w.logIn("leaver")) {
                    Thread beats = heartbeats(leaver);
                    Player left = w.of("leaver", p -> p);
                    w.ticks(20);
                    try (java.sql.Connection lock = w.sql()) {
                        lock.setAutoCommit(false);
                        try (java.sql.Statement st = lock.createStatement()) {
                            st.execute("SELECT 1 FROM characters WHERE id = " + character("leaver") + " FOR UPDATE");
                        }
                        logOut(w, leaver, "leaver");
                        await(() -> inWorld(w, "leaver") == null, "out of the world", 10_000);
                        assertEquals(Membership.State.GONE, w.call(() -> left.membership.state()));
                        boolean taken = w.call(() -> w.server.world().events.add(new GameEvent(left, "a late hand", GameEvent.Dedup.ALLOW_MULTIPLE, 1) {
                            @Override
                            protected void run() {
                                left.inventory.clear();
                            }
                        }));
                        assertFalse(taken, "an event for a departed player is not taken");
                        w.ticks(5);
                        assertEquals(3L, (long) w.call(() -> carried(left)), "its pack as it left");
                        List<String> found = w.call(() -> {
                            Item gone = left.inventory.removeFirst();
                            List<String> d = w.server.membershipDisagreements();
                            left.inventory.addFirst(gone);
                            return d;
                        });
                        assertTrue(found.stream().anyMatch(d -> d.contains("containers changed since its final row")),
                                "a write after the final row is found: " + found);
                        assertEquals(List.of(), disagreements(w));
                        lock.commit();
                    }
                    await(() -> !fenced(w, "leaver"), "its final save written", 20_000);
                    beats.interrupt();
                }
                assertEquals(3, stored(w, "leaver"));
            }
        }
    }
}
