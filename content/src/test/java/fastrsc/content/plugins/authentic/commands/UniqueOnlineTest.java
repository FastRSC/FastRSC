package fastrsc.content.plugins.authentic.commands;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import java.util.SplittableRandom;
import org.junit.jupiter.api.Test;

/** {@code ::uniqueonline}'s count (RegularPlayer.java:797-805): upstream's list's, at a set's cost. */
class UniqueOnlineTest {

    private record Online(String ip, boolean elevated) {}

    /** Upstream's count: a list, each IP looked for in it before it is added. */
    private static int upstream(List<Online> players) {
        ArrayList<String> ips = new ArrayList<>();
        for (Online p : players) {
            if (!ips.contains(p.ip()) && !p.elevated()) {
                ips.add(p.ip());
            }
        }
        return ips.size();
    }

    @Test
    void the_count_is_upstreams_for_any_players() {
        SplittableRandom r = new SplittableRandom(15);
        for (int round = 0; round < 2_000; round++) {
            List<Online> players = new ArrayList<>();
            int pool = 1 + r.nextInt(r.nextBoolean() ? 5 : 3_000);
            for (int i = r.nextInt(400); i > 0; i--) {
                String ip = r.nextInt(50) == 0 ? null : "10.0." + r.nextInt(pool) / 256 + "." + r.nextInt(pool) % 256;
                players.add(new Online(ip, r.nextInt(10) == 0));
            }
            assertEquals(upstream(players), RegularPlayer.uniqueIps(players, Online::ip, Online::elevated), "round " + round);
        }
    }

    @Test
    void two_thousand_players_on_two_thousand_ips_cost_a_lookup_each() {
        List<Online> players = new ArrayList<>();
        for (int i = 0; i < 2_000; i++) {
            players.add(new Online("10.1." + i / 256 + "." + i % 256, false));
        }
        int[] reads = {0};
        long t0 = System.nanoTime();
        int n = 0;
        for (int k = 0; k < 800; k++) {
            n = RegularPlayer.uniqueIps(players, p -> {
                reads[0]++;
                return p.ip();
            }, Online::elevated);
        }
        long ms = (System.nanoTime() - t0) / 1_000_000;
        assertEquals(2_000, n);
        // A tick's 800 commands (20 players at 40 a tick) read each IP once: upstream's list compares ~2,000,000 a command.
        assertEquals(800 * 2_000, reads[0]);
        assertTrue(ms < 5_000, ms + " ms for 800 counts");
    }
}
