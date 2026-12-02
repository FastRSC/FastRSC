package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;

import fastrsc.server.login.Session;
import fastrsc.server.model.player.Player;
import java.lang.reflect.Constructor;
import java.util.ArrayList;
import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Random;
import java.util.Set;
import org.junit.jupiter.api.Test;

/**
 * The roster's disagreements, whatever its tables hold: the very lines, in their order, that a check reading the world
 * list as a set of players finds, over random rosters each broken a few random ways.
 */
class RosterDisagreementsTest {

    @Test
    void theSameLinesAsTheSetsOverRandomBrokenRosters() throws Exception {
        Constructor<?> session = Class.forName("fastrsc.server.login.Session").getDeclaredConstructor(fastrsc.server.net.Connection.class);
        session.setAccessible(true);
        int broken = 0;
        for (long seed = 1; seed <= 3_000; seed++) {
            Random rnd = new Random(seed);
            Roster r = new Roster();
            List<Player> made = new ArrayList<>();
            int n = 1 + rnd.nextInt(30);
            for (int i = 0; i < n; i++) {
                String name = "P" + i;
                Player p = new Player(name, fastrsc.server.login.Logins.usernameToHash(name), 18, 0);
                p.membership.admitted();
                made.add(p);
                int at = r.freeSlot() + rnd.nextInt(3);
                p.index = at;
                r.slots[at] = p;
                r.players.add(p);
                r.byHash.added(p);
                r.peers.add(null);
                r.sessionOf.put(p, (Session) session.newInstance((Object) null));
            }
            for (int round = 0; round < 3; round++) {
                assertEquals(reference(r), r.disagreements(), "seed " + seed + " round " + round);
                for (int k = rnd.nextInt(3); k > 0; k--) {
                    Player p = made.get(rnd.nextInt(made.size()));
                    switch (rnd.nextInt(7)) {
                        case 0 -> r.players.add(rnd.nextInt(r.players.size() + 1), p);
                        case 1 -> r.players.remove(p);
                        case 2 -> {
                            if (p.index >= 0) {
                                r.slots[p.index] = null;
                            }
                        }
                        case 3 -> p.index = rnd.nextInt(40);
                        case 4 -> r.slots[rnd.nextInt(40)] = p;
                        case 5 -> r.sessionOf.remove(p);
                        default -> {
                            String name = "Q" + rnd.nextInt(5);
                            Player q = new Player(name, fastrsc.server.login.Logins.usernameToHash(name), 18, 0);
                            q.index = -1;
                            r.sessionOf.put(q, (Session) session.newInstance((Object) null));
                        }
                    }
                }
            }
            List<String> last = r.disagreements();
            assertEquals(reference(r), last, "seed " + seed);
            broken += last.isEmpty() ? 0 : 1;
        }
        assertNotEquals(0, broken, "some rosters were found broken");
    }

    /** The check's lines with the world list read as an identity set. */
    private static List<String> reference(Roster r) {
        List<String> out = new ArrayList<>();
        Set<Player> listed = Collections.newSetFromMap(new IdentityHashMap<>());
        listed.addAll(r.players);
        if (listed.size() != r.players.size()) {
            out.add("a player twice in the world list");
        }
        int inSlots = 0;
        for (int i = 0; i < r.slots.length; i++) {
            Player p = r.slots[i];
            if (p == null) {
                continue;
            }
            inSlots++;
            if (p.index != i) {
                out.add(p.username + " in slot " + i + " with index " + p.index);
            }
            if (!listed.contains(p)) {
                out.add(p.username + " in slot " + i + ", not in the list");
            }
        }
        if (inSlots != r.players.size()) {
            out.add(r.players.size() + " in the list, " + inSlots + " in slots");
        }
        for (Player p : r.players) {
            if (!p.membership.inWorld()) {
                out.add(p.username + " in the world list as " + p.membership.state());
            }
            if (p.removed) {
                out.add(p.username + " in the world list, removed");
            }
            if (r.byHash.get(p.usernameHash) == null) {
                out.add(p.username + " not found by its hash");
            }
            if (!r.sessionOf.containsKey(p)) {
                out.add(p.username + " with no session");
            }
        }
        for (Player p : r.sessionOf.keySet()) {
            if (!listed.contains(p)) {
                out.add(p.username + " with a session, not in the world list");
            }
        }
        if (r.peers.size() != r.players.size()) {
            out.add(r.peers.size() + " peers for " + r.players.size() + " players");
        }
        return out;
    }
}
