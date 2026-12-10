package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.map.FeedWorld;
import fastrsc.map.MapHub;
import fastrsc.map.MapToken;
import fastrsc.map.ViewScope;
import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.BotWire;
import fastrsc.server.net.MapEndpoint;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.management.ManagementFactory;
import java.lang.management.ThreadMXBean;
import java.net.InetAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Random;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.LongAdder;
import openrsc.livemap.live.WorldWire;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * What the live map costs a tick at a full world read over map links (docs/2026-11-24-world-map.md §7): 2,000 players
 * all walking, every NPC of the Uranium world with a tenth of them stepping, a fiftieth of the players hit and chatting
 * ({@link WorldFeedCostBench}'s heaviest load); the world's feed read in process into the JVM's map hub, which sends
 * each public link its frame over a real loopback WebSocket. With no link and with {@code -Dfastrsc.map.links} (2,000)
 * public ones: the game thread's sample, the feed thread's frame, the hub's tick (the frame read into the world's rows,
 * each audience's frame made and offered to its links), the process's other CPU (the links' writers, the bench's own
 * readers of them, the collector), and the bytes a link is sent a tick, WebSocket framing included; and what the
 * website's own reading of the world costs it (its link's frame a tick, decoded and applied as {@code SiteWorlds} does).
 * Ticks paced every {@code -Dfastrsc.map.paceMs} (160). Prints a table; tagged {@code soak}. Needs the data root.
 */
@Tag("soak")
class MapLinkCostBench {

    private static final int PLAYERS = 2_000;
    private static final int WARM = 100;
    private static final int TICKS = 400;
    private static final int LINKS = Integer.getInteger("fastrsc.map.links", 2_000);
    private static final long PACE_MS = Long.getLong("fastrsc.map.paceMs", 160);
    /** WATCH (docs/2026-11-24-world-map.md §7.1). */
    private static final int WATCH = 16;
    private static final byte[] KEY = "b".repeat(32).getBytes(StandardCharsets.US_ASCII);
    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final ThreadMXBean THREADS = ManagementFactory.getThreadMXBean();
    private static final com.sun.management.OperatingSystemMXBean OS =
            (com.sun.management.OperatingSystemMXBean) ManagementFactory.getOperatingSystemMXBean();

    @Test
    void costPerTick() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        List<Player> players = new ArrayList<>();
        Random r = new Random(1);
        for (int i = 0; i < PLAYERS; i++) {
            Player p = TestWorld.player(world, "p" + i, i, 60 + r.nextInt(600), 100 + r.nextInt(3000));
            p.resetWornItems();
            players.add(p);
        }
        int npcs = 0;
        for (int i = 0; i < world.npcCount; i++) {
            npcs += world.npcs[i] != null ? 1 : 0;
        }
        StringBuilder out = new StringBuilder();
        out.append(String.format("map link cost: %d players, %d NPCs, %d ground items; %d ticks measured after %d, one each %d ms;"
                + " %d cores (%s)%n", PLAYERS, npcs, world.ground.count(), TICKS, WARM, PACE_MS, Runtime.getRuntime().availableProcessors(),
                cpu()));
        out.append(String.format("%8s %10s %10s %10s %10s %12s %12s %10s %10s%n", "links", "sample µs", "feed µs", "hub µs",
                "hub CPU µs", "other CPU µs", "B a link", "site B", "site µs"));
        String token = MapToken.sign(new MapToken("radium", MapToken.Audience.PUBLIC, null, List.of(), -1, false, false, false,
                List.of(), System.currentTimeMillis() / 1000 + 3_600), 1, KEY, MAPPER);
        try (MapEndpoint endpoint = new MapEndpoint("radium", "radium-1", id -> id == 1 ? KEY : null, line -> {})) {
            Bench b = new Bench(world, players, r, endpoint);
            for (int t = 0; t < WARM; t++) {
                b.tick(false);
            }
            b.siteJoin();
            b.measure(0, out);
            List<Link> links = new ArrayList<>();
            LongAdder bytes = new LongAdder();
            List<Thread> opening = new ArrayList<>();
            for (int i = 0; i < LINKS; i++) {
                opening.add(Thread.ofVirtual().start(() -> {
                    try {
                        Link l = new Link(endpoint.port(), token, bytes);
                        synchronized (links) {
                            links.add(l);
                        }
                    } catch (IOException | InterruptedException e) {
                        throw new IllegalStateException(e);
                    }
                }));
            }
            for (Thread t : opening) {
                t.join();
            }
            assertEquals(LINKS, links.size(), "every link opened");
            long until = System.nanoTime() + TimeUnit.SECONDS.toNanos(60);
            while (endpoint.hub().viewers() < LINKS + 1 && System.nanoTime() < until) {
                b.tick(false);
            }
            assertEquals(LINKS + 1, endpoint.hub().viewers(), "every link watching, and the site's");
            Thread pinger = Thread.ofVirtual().start(() -> {
                while (!Thread.currentThread().isInterrupted()) {
                    try {
                        Thread.sleep(5_000);
                    } catch (InterruptedException e) {
                        return;
                    }
                    for (Link l : links) {
                        l.ping();
                    }
                }
            });
            for (int t = 0; t < WARM; t++) {
                b.tick(false);
            }
            b.bytes = bytes;
            b.measure(LINKS, out);
            pinger.interrupt();
            links.forEach(Link::close);
            assertEquals(0, b.recorder.dropped(), "no sample dropped");
        }
        System.out.print(out);
    }

    private static String cpu() {
        try {
            for (String line : java.nio.file.Files.readAllLines(java.nio.file.Path.of("/proc/cpuinfo"))) {
                if (line.startsWith("model name")) {
                    return line.substring(line.indexOf(':') + 1).trim();
                }
            }
        } catch (IOException e) {
            // not Linux
        }
        return "unknown";
    }

    /** The world, its feed read into the endpoint's hub as {@code MapFeed} reads it, and the website's own link's frames. */
    private static final class Bench {
        final GameWorld world;
        final List<Player> players;
        final Random r;
        final FeedRecorder recorder;
        final WorldFeed feed;
        final WorldFeed.Reader reader;
        final FeedWorld rows;
        final MapHub hub;
        final WorldWire.Decoder decoder = new WorldWire.Decoder();
        final ConcurrentLinkedQueue<byte[]> site = new ConcurrentLinkedQueue<>();
        final WorldWire.Decoder siteDecoder = new WorldWire.Decoder();
        final FeedWorld siteRows = new FeedWorld(1, true);
        LongAdder bytes;
        int t;
        long sampleNs;
        long feedNs;
        long hubNs;
        long hubCpuNs;
        long siteBytes;
        long siteNs;

        Bench(GameWorld world, List<Player> players, Random r, MapEndpoint endpoint) {
            this.world = world;
            this.players = players;
            this.r = r;
            this.feed = new WorldFeed(new WorldFeed.Identity(1, "radium", "1", 1), line -> {});
            this.recorder = feed.recorder(world);
            this.reader = feed.subscribe();
            this.rows = endpoint.world(1);
            this.hub = endpoint.hub();
            rows.askWith(keys -> feed.watch(reader, keys.stream().mapToInt(Long::intValue).toArray()));
        }

        /** The website's own link from now on: the world's rows whole, as the site's audience is sent them. */
        void siteJoin() {
            hub.join(new MapHub.Sink() {
                @Override
                public void event(String event, String data) {}

                @Override
                public void frame(byte[] frame) {
                    site.add(frame);
                }

                @Override
                public void end(int code, String msg) {}
            }, ViewScope.EVERYTHING, 1);
        }

        void measure(int links, StringBuilder out) throws InterruptedException {
            sampleNs = feedNs = hubNs = hubCpuNs = siteBytes = siteNs = 0;
            long sent = bytes == null ? 0 : bytes.sum();
            long cpu0 = OS.getProcessCpuTime();
            long own0 = THREADS.getCurrentThreadCpuTime();
            for (int i = 0; i < TICKS; i++) {
                tick(true);
            }
            long other = OS.getProcessCpuTime() - cpu0 - (THREADS.getCurrentThreadCpuTime() - own0);
            long perLink = links == 0 ? 0 : (bytes.sum() - sent) / links / TICKS;
            out.append(String.format("%8d %10.1f %10.1f %10.1f %10.1f %12.1f %12d %10d %10.1f%n", links, sampleNs / 1e3 / TICKS,
                    feedNs / 1e3 / TICKS, hubNs / 1e3 / TICKS, hubCpuNs / 1e3 / TICKS, other / 1e3 / TICKS, perLink,
                    siteBytes / TICKS, siteNs / 1e3 / TICKS));
        }

        void tick(boolean measured) throws InterruptedException {
            long start = System.nanoTime();
            WorldFeedCostBench.change(world, players, r, 1.0, t);
            long s0 = System.nanoTime();
            if (recorder.begin(t)) {
                WorldFeedCostBench.cleanupWalk(world, players, recorder);
                recorder.end();
            }
            long s1 = System.nanoTime();
            feed.step();
            long s2 = System.nanoTime();
            long c0 = THREADS.getCurrentThreadCpuTime();
            for (byte[] f; (f = reader.poll(0, TimeUnit.MILLISECONDS)) != null; ) {
                int[] at = {0};
                long len = varint(f, at);
                hub.publish(rows, rows.apply(decoder.decode(f, at[0], (int) len), System.currentTimeMillis()));
            }
            long s3 = System.nanoTime();
            long c1 = THREADS.getCurrentThreadCpuTime();
            long b = 0;
            for (byte[] f; (f = site.poll()) != null; ) {
                b += f.length;
                siteRows.apply(siteDecoder.decode(f, 0, f.length), System.currentTimeMillis());
            }
            long s4 = System.nanoTime();
            if (measured) {
                sampleNs += s1 - s0;
                feedNs += s2 - s1;
                hubNs += s3 - s2;
                hubCpuNs += c1 - c0;
                siteBytes += b;
                siteNs += s4 - s3;
            }
            t++;
            long left = PACE_MS - (System.nanoTime() - start) / 1_000_000;
            if (left > 0) {
                Thread.sleep(left);
            }
        }
    }

    private static long varint(byte[] b, int[] at) {
        long v = 0;
        for (int shift = 0; ; shift += 7) {
            byte c = b[at[0]++];
            v |= (long) (c & 0x7F) << shift;
            if (c >= 0) {
                return v;
            }
        }
    }

    /** A page's map link over a raw socket: signed in, watching world 1, its bytes counted and dropped. */
    private static final class Link {
        private final Socket socket;
        private final OutputStream out;

        Link(int port, String token, LongAdder bytes) throws IOException, InterruptedException {
            socket = new Socket(InetAddress.getLoopbackAddress(), port);
            socket.setTcpNoDelay(true);
            out = socket.getOutputStream();
            out.write(("GET /ws/radium-1 HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                    + "Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n"
                    + "Sec-WebSocket-Protocol: fastrsc-map.1\r\n\r\n").getBytes(StandardCharsets.US_ASCII));
            InputStream in = socket.getInputStream();
            String head = head(in);
            assertTrue(head.startsWith("HTTP/1.1 101"), head);
            BotWire.Out hello = new BotWire.Out(512).raw(BotWire.PREAMBLE, 0, BotWire.PREAMBLE.length)
                    .frame(BotWire.control(BotWire.HELLO), new BotWire.Out(512).str("bench").str(token).uv(0));
            send(hello);
            LongAdder welcome = new LongAdder();
            Thread.ofVirtual().start(() -> {
                byte[] b = new byte[1 << 16];
                try {
                    for (int n; (n = in.read(b)) > 0; ) {
                        welcome.add(n);
                        bytes.add(n);
                    }
                } catch (IOException e) {
                    // closed
                }
            });
            long until = System.nanoTime() + TimeUnit.SECONDS.toNanos(30);
            while (welcome.sum() == 0 && System.nanoTime() < until) {
                Thread.sleep(5);
            }
            assertTrue(welcome.sum() > 0, "welcomed");
            send(new BotWire.Out(8).frame(BotWire.control(WATCH), new BotWire.Out(4).uv(1)));
        }

        private static String head(InputStream in) throws IOException {
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            while (b.size() < 4 || !b.toString(StandardCharsets.US_ASCII).endsWith("\r\n\r\n")) {
                int c = in.read();
                if (c < 0) {
                    break;
                }
                b.write(c);
            }
            return b.toString(StandardCharsets.US_ASCII);
        }

        void ping() {
            try {
                send(new BotWire.Out(16).frame(BotWire.control(BotWire.PING), new BotWire.Out(10).uv(1)));
            } catch (IOException e) {
                // closed
            }
        }

        /** {@code f} as one masked binary WebSocket message. */
        private synchronized void send(BotWire.Out f) throws IOException {
            byte[] p = Arrays.copyOf(f.array(), f.size());
            ByteArrayOutputStream m = new ByteArrayOutputStream(p.length + 8);
            m.write(0x82);
            if (p.length < 126) {
                m.write(0x80 | p.length);
            } else {
                m.write(0x80 | 126);
                m.write(p.length >> 8);
                m.write(p.length);
            }
            byte[] mask = {1, 2, 3, 4};
            m.write(mask);
            for (int i = 0; i < p.length; i++) {
                m.write(p[i] ^ mask[i & 3]);
            }
            out.write(m.toByteArray());
        }

        void close() {
            try {
                socket.close();
            } catch (IOException e) {
                // closing anyway
            }
        }
    }
}
