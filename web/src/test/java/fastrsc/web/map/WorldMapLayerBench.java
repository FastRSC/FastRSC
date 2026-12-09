package fastrsc.web.map;

import java.io.IOException;
import java.net.InetSocketAddress;
import java.net.URI;
import java.security.Principal;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.atomic.AtomicLong;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.stream.StreamClient;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import org.springframework.http.HttpHeaders;
import org.springframework.web.socket.BinaryMessage;
import org.springframework.web.socket.CloseStatus;
import org.springframework.web.socket.WebSocketExtension;
import org.springframework.web.socket.WebSocketMessage;
import org.springframework.web.socket.WebSocketSession;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * What the sessions' own layers ({@link OwnerScope}) cost the hub a tick, over a made-up world ({@link RandomFeed}) of
 * {@code -Dfastrsc.map.players} player slots (1,000) and as many NPCs: for 0, 10, 100 and 500 sessions each owning one
 * online player, the hub's time a tick (the tick frame and a views frame naming every owned player's view anew, the
 * worst case), and the bytes a tick an owner's socket is sent beside the public frame every viewer shares. A view is
 * made up as the server's is shaped: the players and NPCs within 15 tiles, the ground items within 16. Prints a table.
 */
class WorldMapLayerBench {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final int WARM = 200;
    private static final int TICKS = 400;

    private final int slots = Integer.getInteger("fastrsc.map.players", 1_000);

    @Test
    void costPerTick() throws Exception {
        StringBuilder out = new StringBuilder(String.format(
                "%d player slots, %d ticks measured%n%8s %12s %12s %14s %14s %14s%n",
                slots,
                TICKS,
                "owners",
                "hub µs/tick",
                "µs/owner",
                "public B/tick",
                "own B/owner",
                "frames/owner"));
        pass(10);
        double base = 0;
        for (int owners : new int[] {0, 10, 100, 500}) {
            double[] r = pass(owners);
            if (owners == 0) {
                base = r[0];
            }
            out.append(String.format(
                    "%8.0f %12.1f %12s %14.0f %14.0f %14.2f%n",
                    r[4],
                    r[0],
                    r[4] == 0 ? "" : String.format("%.1f", (r[0] - base) / r[4]),
                    r[1],
                    r[2],
                    r[3]));
        }
        System.out.print(out);
    }

    /**
     * One run with {@code owners} owner sessions and one anonymous viewer: the hub's µs a tick, the public frames' bytes a
     * tick and a layer's a tick per owner.
     */
    private double[] pass(int owners) throws InterruptedException {
        RandomFeed feed = new RandomFeed(1, 7, slots, slots);
        FeedWorld world = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(world), ViewScope.PUBLIC, MAPPER);
        hub.publish(world, world.apply(MAPPER.readTree(feed.hello()), 0));
        for (int t = 0; t < WARM; t++) {
            hub.publish(world, world.apply(named(feed.next(t == 0)), t * 640L));
        }
        Counter anon = new Counter();
        hub.join(Subs.of(anon.client), null, WorldHub.FIRST);
        List<Counter> mine = new ArrayList<>();
        List<String> names = new ArrayList<>(world.playersByName().keySet());
        java.util.Collections.sort(names);
        for (int i = 0; i < owners && i < names.size(); i++) {
            Counter c = new Counter();
            hub.joinOwner(Subs.of(c.client), "s" + i, Set.of(names.get(i)), WorldHub.FIRST);
            mine.add(c);
        }
        hub.publish(world, world.views(views(world)));
        // The seeds go out on the sockets' own threads.
        Thread.sleep(500);
        anon.reset();
        mine.forEach(Counter::reset);
        long ns = 0;
        for (int t = 0; t < TICKS; t++) {
            JsonNode frame = named(feed.next(false));
            long t0 = System.nanoTime();
            hub.publish(world, world.apply(frame, (WARM + t) * 640L));
            long t1 = System.nanoTime();
            Map<Long, FeedWorld.@Nullable View> views = views(world);
            long t2 = System.nanoTime();
            hub.publish(world, world.views(views));
            ns += t1 - t0 + System.nanoTime() - t2;
        }
        Thread.sleep(500);
        long own = 0;
        long frames = 0;
        for (Counter c : mine) {
            own += c.own.get();
            frames += c.ownFrames.get();
        }
        double per = mine.isEmpty() ? 0 : 1.0 / mine.size() / TICKS;
        return new double[] {ns / 1_000.0 / TICKS, anon.open.get() / (double) TICKS, own * per, frames * per, mine.size()};
    }

    /** {@code frame} with each player's name one the game takes whole: the made-up ones fold alike past 12 characters. */
    private static JsonNode named(JsonNode frame) {
        return MAPPER.readTree(frame.toString().replace(RandomFeed.SECRET + "Name1x", "p"));
    }

    /** Each followed player's view as the server shapes one, from the world's rows. */
    private static Map<Long, FeedWorld.@Nullable View> views(FeedWorld world) {
        Map<Long, FeedWorld.@Nullable View> out = new HashMap<>();
        for (long key : world.viewed()) {
            List<@Nullable Object> me = world.row("players", key);
            if (me == null) {
                out.put(key, null);
                continue;
            }
            long x = (Long) me.get(WorldWire.X);
            long z = (Long) me.get(WorldWire.Z);
            out.put(key, new FeedWorld.View(
                    2,
                    near(world, "players", x, z, 15, key),
                    near(world, "npcs", x, z, 15, -1),
                    near(world, "ground", x, z, 16, -1)));
        }
        return out;
    }

    private static long[] near(FeedWorld world, String cls, long x, long z, int tiles, long self) {
        Set<Long> keys = new HashSet<>();
        for (long k : world.keys(cls)) {
            List<@Nullable Object> r = world.row(cls, k);
            if (k != self
                    && r != null
                    && r.get(WorldWire.X) instanceof Long rx
                    && r.get(WorldWire.Z) instanceof Long rz
                    && Math.abs(rx - x) <= tiles
                    && Math.abs(rz - z) <= tiles) {
                keys.add(k);
            }
        }
        return keys.stream().mapToLong(Long::longValue).sorted().toArray();
    }

    /** A socket that counts the bytes of the binary frames sent it, a layer's apart. */
    private static final class Counter implements WebSocketSession {
        final AtomicLong open = new AtomicLong();
        final AtomicLong own = new AtomicLong();
        final AtomicLong ownFrames = new AtomicLong();
        final StreamClient client = new StreamClient(this, true, "bench");

        void reset() {
            open.set(0);
            own.set(0);
            ownFrames.set(0);
        }

        @Override
        public void sendMessage(WebSocketMessage<?> message) throws IOException {
            if (message instanceof BinaryMessage b) {
                int n = b.getPayloadLength();
                boolean layer = n > 0 && (b.getPayload().get(b.getPayload().position()) & 0xFF) == WorldHub.OWN;
                (layer ? own : open).addAndGet(n);
                if (layer) {
                    ownFrames.incrementAndGet();
                }
            }
        }

        @Override
        public String getId() {
            return "bench";
        }

        @Override
        public @Nullable URI getUri() {
            return null;
        }

        @Override
        public HttpHeaders getHandshakeHeaders() {
            return new HttpHeaders();
        }

        @Override
        public Map<String, Object> getAttributes() {
            return Map.of();
        }

        @Override
        public @Nullable Principal getPrincipal() {
            return null;
        }

        @Override
        public @Nullable InetSocketAddress getLocalAddress() {
            return null;
        }

        @Override
        public @Nullable InetSocketAddress getRemoteAddress() {
            return null;
        }

        @Override
        public @Nullable String getAcceptedProtocol() {
            return null;
        }

        @Override
        public void setTextMessageSizeLimit(int limit) {}

        @Override
        public int getTextMessageSizeLimit() {
            return 0;
        }

        @Override
        public void setBinaryMessageSizeLimit(int limit) {}

        @Override
        public int getBinaryMessageSizeLimit() {
            return 0;
        }

        @Override
        public List<WebSocketExtension> getExtensions() {
            return List.of();
        }

        @Override
        public boolean isOpen() {
            return true;
        }

        @Override
        public void close() {}

        @Override
        public void close(CloseStatus status) {}
    }
}
