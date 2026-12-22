package fastrsc.map;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.staff.StaffRules;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicLong;
import openrsc.livemap.live.WorldWire;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * What a follow of a character costs the map's thread a tick, and what it sends ({@link MapHub#follow}): the view of a
 * watched hosted bot's tile, levels, pack and bank (docs/hosted-engine.md §13). A character with a full pack, a bank of
 * 192 stacks and 18 skills walks a tile each tick and changes its pack every tenth; the ticks' publishing is timed with
 * a follower and without, and the follower's bytes counted. Printed, and held to bounds far above what it measures.
 */
class FollowCostTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String COLUMNS = MAPPER.writeValueAsString(FeedWorld.COLUMNS);
    private static final String LOOK = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";
    private static final int TICKS = 4_000;

    private static String player(int x) {
        return "[0,0," + x + ",648,\"Wren\",2,null,7,10,23,\"" + LOOK + "\",null,null,null,null,null,null,null,null,10]";
    }

    /** The ns the ticks' publishing took, and the bytes of the follower's events, {@code follows} the follow on. */
    private static long[] run(boolean follows) {
        FeedWorld world = new FeedWorld(3);
        MapHub hub = new MapHub(List.of(world), ViewScope.PUBLIC, MAPPER);
        world.askWith(keys -> {});
        hub.publish(world, world.apply(MAPPER.readTree("{\"e\":\"hello\",\"d\":{\"world\":3,\"realm\":\"radium\",\"name\":\"W3\","
                + "\"interval\":1,\"columns\":" + COLUMNS + "}}"), 1_000));
        hub.publish(world, world.apply(MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":100,\"full\":true,\"players\":{\"u\":["
                + player(120) + "]}}}"), 1_000));
        AtomicLong bytes = new AtomicLong();
        MapHub.Sink sink = new MapHub.Sink() {
            public void event(String event, String data) {
                bytes.addAndGet(data.length() + event.length() + 12);
            }

            public void frame(byte[] frame) {}

            public void end(int code, String msg) {}
        };
        if (follows) {
            MapHub.Watcher w = hub.join(sink, ViewScope.NOTHING, MapHub.FIRST);
            hub.follow(w, "Wren", StaffRules.MOD);
        }
        List<WorldWire.Held> bank = new ArrayList<>();
        for (int i = 0; i < 192; i++) {
            bank.add(new WorldWire.Held(100 + i, 1 + i, 0));
        }
        List<WorldWire.Skill> skills = new ArrayList<>();
        for (int i = 0; i < 18; i++) {
            skills.add(new WorldWire.Skill(50, 50, 400_000));
        }
        WorldWire.Decoder decoder = new WorldWire.Decoder();
        long ns = 0;
        long counted = 0;
        for (int t = 0; t < TICKS; t++) {
            int tick = 101 + t;
            List<WorldWire.Held> pack = new ArrayList<>();
            for (int i = 0; i < 30; i++) {
                pack.add(new WorldWire.Held(10 + i, i == 0 ? 1 + t / 10 : 1, 0));
            }
            WorldWire.Frame details = decoder.decode(WorldWire.details(tick, List.of(new WorldWire.PlayerDetails(0, "Wren", pack, bank,
                    skills, null, null, null, null))));
            var tickFrame = MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":" + tick + ",\"players\":{\"p\":[[0," + WorldWire.X + "," + (120 + t % 40)
                    + "]]}}}");
            long t0 = System.nanoTime();
            hub.publish(world, world.apply(tickFrame, 1_000));
            if (t % 10 == 0 || t < 2) {
                hub.publish(world, world.apply(details, 1_000));
            }
            long took = System.nanoTime() - t0;
            if (t >= TICKS / 2) {
                ns += took;
                counted++;
            }
            if (t == TICKS / 2) {
                bytes.set(0);
            }
        }
        return new long[] {ns / counted, bytes.get() / counted};
    }

    @Test
    void a_follow_costs_the_maps_thread_microseconds_a_tick_and_sends_only_what_changed() {
        run(true);
        run(false);
        long[] with = run(true);
        long[] without = run(false);
        long ns = Math.max(0, with[0] - without[0]);
        System.out.printf("a follow: %.1f us a tick of the map's thread, %d bytes a tick to its page%n", ns / 1e3, with[1]);
        assertTrue(with[1] < 2_000, "a walk and a pack's change every tenth tick are a few hundred bytes a tick: " + with[1]);
        assertTrue(ns < 2_000_000, "a follow costs the map's thread well under 2 ms a tick: " + ns);
    }
}
