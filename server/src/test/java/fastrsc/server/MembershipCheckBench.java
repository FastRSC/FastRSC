package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.login.Fence;
import fastrsc.server.model.player.Player;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.util.List;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * What the per-tick membership check's tables cost the game thread, in µs a tick: the roster's and the fence's
 * disagreements and the walk of every fence entry and of each player's entry, for a full world of players, all
 * agreeing. The best of a few batches of ticks once compiled. Prints a line; tagged {@code soak}, so it runs only in
 * {@code soakTest}.
 */
@Tag("soak")
class MembershipCheckBench {

    private static final int PLAYERS = fastrsc.server.model.PidOrder.SLOTS;
    private static final int WARM = 3_000;
    private static final int TICKS = 3_000;
    private static final int ROUNDS = 5;

    static volatile long sink;

    @Test
    void costPerTickOfTheMembershipTables() throws Exception {
        Roster roster = new Roster();
        Fence fence = new Fence();
        Method loaded = Fence.class.getDeclaredMethod("loaded", Player.class);
        loaded.setAccessible(true);
        Constructor<?> session = Class.forName("fastrsc.server.login.Session").getDeclaredConstructor(fastrsc.server.net.Connection.class);
        session.setAccessible(true);
        for (int i = 0; i < PLAYERS; i++) {
            String name = "Bot" + i;
            Player p = new Player(name, fastrsc.server.login.Logins.usernameToHash(name), 18, 0);
            loaded.invoke(fence, p);
            p.membership.admitted();
            fence.admitted(p);
            p.index = i;
            roster.slots[i] = p;
            roster.players.add(p);
            roster.byHash.added(p);
            roster.peers.add(null);
            roster.sessionOf.put(p, (fastrsc.server.login.Session) session.newInstance((Object) null));
        }
        Runnable check = () -> {
            List<String> wrong = roster.disagreements();
            wrong.addAll(fence.disagreements());
            int n = 0;
            for (Fence.Entry e : fence.entries()) {
                n += roster.has(e.player) ? 1 : 0;
            }
            for (Player p : roster.players) {
                n += fence.of(p) != null ? 1 : 0;
            }
            assertEquals(List.of(), wrong);
            sink += n;
        };
        System.out.printf("membership tables, %d players: %.1f µs a tick (%s)%n", PLAYERS, best(check),
                System.getProperty("java.vm.name"));
    }

    private static double best(Runnable r) {
        for (int i = 0; i < WARM; i++) {
            r.run();
        }
        double best = Double.MAX_VALUE;
        for (int k = 0; k < ROUNDS; k++) {
            long t0 = System.nanoTime();
            for (int i = 0; i < TICKS; i++) {
                r.run();
            }
            best = Math.min(best, (System.nanoTime() - t0) / 1_000.0 / TICKS);
        }
        return best;
    }
}
