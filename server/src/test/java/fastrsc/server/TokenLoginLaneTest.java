package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.protocol.HostedGenerator;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Token logins (a bot channel's, a hosted seat's) are admitted in a count of their own each tick,
 * {@code token_joins_per_tick}, beside {@code max_logins_per_server_per_tick}, which holds the password logins alone,
 * and are held to neither {@code max_logins_per_second} nor a host's password guesses,
 * a deliberate deviation (design §2, D-bot-logins). Needs {@code -Dfastrsc.dataRoot}.
 */
class TokenLoginLaneTest {

    private static final long SEED = 11;

    private static List<SteppedWorld.Character> characters(String prefix, int n) {
        List<SteppedWorld.Character> out = new ArrayList<>();
        for (int i = 0; i < n; i++) {
            out.add(new SteppedWorld.Character(prefix + i, 120 + i % 8, 640 + i / 8 % 16));
        }
        return out;
    }

    @Test
    void tokenLoginsPassThePasswordCapInACountOfTheirOwn(@TempDir Path dir) throws Exception {
        List<SteppedWorld.Character> seats = characters("seat", 9);
        List<SteppedWorld.Character> sockets = characters("sock", 3);
        List<SteppedWorld.Character> all = new ArrayList<>(seats);
        all.addAll(sockets);
        try (SteppedWorld w = SteppedWorld.boot(dir, SEED, Map.of("max_logins_per_server_per_tick", "1", "token_joins_per_tick", "4"), all)) {
            for (SteppedWorld.Character c : sockets) {
                w.login(c.name(), false);
            }
            for (SteppedWorld.Character c : seats) {
                w.login(c.name(), true);
            }
            Set<String> in = new HashSet<>();
            List<int[]> joined = new ArrayList<>();
            for (int t = 0; t < 30 && in.size() < all.size(); t++) {
                for (String name : in) {
                    w.heartbeat(name);
                }
                w.step();
                int seatsNew = 0;
                int socketsNew = 0;
                for (String name : w.online().values()) {
                    if (in.add(name)) {
                        if (name.startsWith("seat")) {
                            seatsNew++;
                        } else {
                            socketsNew++;
                        }
                    }
                }
                joined.add(new int[] {seatsNew, socketsNew});
            }
            assertEquals(all.size(), in.size(), "every login in");
            String per = joined.stream().map(Arrays::toString).toList().toString();
            // The seats' joins cost 1 each against 4 a tick.
            assertTrue(joined.stream().allMatch(j -> j[0] <= 4 && j[1] <= 1), "at most 4 seats and 1 password login a tick: " + per);
            assertTrue(joined.stream().anyMatch(j -> j[0] == 4), "a tick of 4 seats, past the password cap of 1: " + per);
            int seatTicks = 0;
            for (int i = 0; i < joined.size(); i++) {
                if (joined.get(i)[0] > 0) {
                    seatTicks = i;
                }
            }
            assertTrue(seatTicks < 6, "9 seats in by the sixth tick, at 4 a tick: " + per);
        }
    }

    @Test
    void seatsFromOneHostPastItsLoginRateAllGetIn(@TempDir Path dir) throws Exception {
        // 100 seats of one user's host, 30 a tick: 60 in a game-second, past uranium.conf's max_logins_per_second of 40.
        List<SteppedWorld.Character> seats = characters("rate", 100);
        try (SteppedWorld w = SteppedWorld.boot(dir, SEED, Map.of("token_joins_per_tick", "30"), seats)) {
            for (SteppedWorld.Character c : seats) {
                w.login(c.name(), true, HostedGenerator.ALL, "203.0.113.7");
            }
            Set<String> in = new HashSet<>();
            List<Integer> joined = new ArrayList<>();
            List<String> refused = new ArrayList<>();
            for (int t = 0; t < 30 && in.size() < seats.size(); t++) {
                for (String name : in) {
                    w.heartbeat(name);
                }
                w.step();
                int before = in.size();
                in.addAll(w.online().values());
                joined.add(in.size() - before);
                w.controls().stream().filter(c -> !c.startsWith("OPENED")).forEach(refused::add);
            }
            assertEquals(List.of(), refused, "no seat refused");
            assertEquals(seats.size(), in.size(), "every seat in: " + joined);
            assertTrue(joined.stream().allMatch(n -> n <= 30), "at most 30 a tick: " + joined);
            assertTrue(joined.stream().filter(n -> n > 0).count() >= 4, "over 4 ticks at 30 a tick: " + joined);
        }
    }
}
