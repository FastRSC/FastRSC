package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.protocol.HostedGenerator;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.io.TempDir;

/**
 * A seat whose views its engine checks (docs/hosted-engine.md §6): from the tick after it asked, its records carry what
 * the server's view of it holds (VIEW_CHECK), every list each tick; and the view made for it changes nothing else, the
 * world's digests and every socket's bytes the same as when it is not checked.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
class HostedViewCheckTest {

    private static final long SEED = 9;
    private static final int TICKS = 30;

    record Run(List<SteppedWorld.Tick> ticks, Map<String, List<String>> bytes, List<byte[]> records, Map<Integer, String> online) {}

    private static Run run(Path dir, boolean check, SteppedWorld.Carrier carrier) throws Exception {
        List<SteppedWorld.Character> chars = List.of(new SteppedWorld.Character("Sub", 120, 648),
                new SteppedWorld.Character("Pal", 122, 649), new SteppedWorld.Character("Kim", 118, 652));
        try (SteppedWorld w = SteppedWorld.boot(dir, SEED, Map.of(), chars, carrier)) {
            w.login("Sub", true);
            w.login("Pal", false);
            w.login("Kim", false);
            if (check) {
                w.checkViews("Sub");
            }
            Map<Integer, String> online = Map.of();
            for (int t = 0; t < TICKS; t++) {
                online = w.online();
                for (String n : online.values()) {
                    if (t % 6 == 3) {
                        SteppedWorld.Character c = chars.stream().filter(x -> x.name().equals(n)).findFirst().orElseThrow();
                        w.walk(n, c.x() + t % 4, c.y() - t % 3);
                    } else {
                        w.heartbeat(n);
                    }
                }
                w.step();
            }
            Map<String, List<String>> bytes = new LinkedHashMap<>();
            for (SteppedWorld.SocketClient c : w.sockets()) {
                bytes.put(c.name, List.copyOf(c.segments));
            }
            SteppedWorld.Seat sub = (SteppedWorld.Seat) w.client("Sub");
            return new Run(List.copyOf(w.ticks), bytes, List.copyOf(sub.records), online);
        }
    }

    /** The VIEW_CHECK lists of a tick's records, by list; none where it has none. */
    private static Map<Integer, List<Integer>> checked(byte[] records) {
        Map<Integer, List<Integer>> lists = new LinkedHashMap<>();
        ByteBuffer b = ByteBuffer.wrap(records);
        while (b.hasRemaining()) {
            int at = b.position();
            int length = b.getShort() & 0xFFFF;
            if ((b.get() & 0xFF) == HostedGenerator.VIEW_CHECK) {
                int list = b.get() & 0xFF;
                int n = b.getShort() & 0xFFFF;
                List<Integer> l = lists.computeIfAbsent(list, k -> new ArrayList<>());
                for (int i = 0; i < n; i++) {
                    l.add(b.getShort() & 0xFFFF);
                    if (list == 2) {
                        b.position(b.position() + 4);
                    } else if (list == 3 || list == 4) {
                        b.position(b.position() + 5);
                    }
                }
            }
            b.position(at + length);
        }
        return lists;
    }

    @org.junit.jupiter.params.ParameterizedTest
    @org.junit.jupiter.params.provider.EnumSource(SteppedWorld.Carrier.class)
    void a_checked_seat_is_told_its_view_and_the_world_runs_as_unchecked(SteppedWorld.Carrier carrier, @TempDir Path dir) throws Exception {
        Run plain = run(dir.resolve("plain"), false, carrier);
        Run checked = run(dir.resolve("checked"), true, carrier);
        assertEquals(plain.ticks().size(), checked.ticks().size());
        for (int k = 0; k < plain.ticks().size(); k++) {
            SteppedWorld.Tick a = plain.ticks().get(k);
            SteppedWorld.Tick b = checked.ticks().get(k);
            assertEquals(SteppedWorld.digestOf(a.digest()), SteppedWorld.digestOf(b.digest()), "tick " + a.tick() + "'s digest");
        }
        assertEquals(plain.bytes(), checked.bytes(), "the sockets' bytes");
        int pal = checked.online().entrySet().stream().filter(e -> e.getValue().equals("Pal")).findFirst().orElseThrow().getKey();
        int kim = checked.online().entrySet().stream().filter(e -> e.getValue().equals("Kim")).findFirst().orElseThrow().getKey();
        int ticksChecked = 0;
        for (int k = 0; k < checked.records().size(); k++) {
            assertTrue(checked(plain.records().get(k)).isEmpty(), "no view told unasked, tick " + k);
            Map<Integer, List<Integer>> lists = checked(checked.records().get(k));
            if (lists.isEmpty()) {
                assertEquals(0, ticksChecked, "every tick told from the first, tick " + k);
                continue;
            }
            ticksChecked++;
            assertEquals(List.of(0, 1, 2, 3, 4, 5, 6), List.copyOf(lists.keySet()), "every list, tick " + k);
            assertTrue(lists.get(3).size() > 10, "scenery in view");
        }
        assertTrue(ticksChecked > TICKS - 10, ticksChecked + " ticks told");
        List<Integer> last = checked(checked.records().getLast()).get(0);
        assertTrue(last.contains(pal) && last.contains(kim), "both players in view: " + last);
    }
}
