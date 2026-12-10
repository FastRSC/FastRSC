package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.map.FeedWorld;
import fastrsc.map.MapHub;
import fastrsc.map.MapToken;
import fastrsc.map.ViewScope;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.BotWire;
import fastrsc.server.net.Connection;
import fastrsc.server.net.MapEndpoint;
import fastrsc.server.net.NetEvent;
import fastrsc.server.net.SocketTransport;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.management.ManagementFactory;
import java.lang.management.ThreadInfo;
import java.lang.management.ThreadMXBean;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.nio.ByteBuffer;
import java.nio.channels.SelectionKey;
import java.nio.channels.Selector;
import java.nio.channels.SocketChannel;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.LongAdder;
import java.util.function.IntFunction;
import java.util.regex.Pattern;
import openrsc.livemap.live.WorldWire;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * What the live map costs a tick at a full world read over map links (docs/2026-11-24-world-map.md §7): 2,000 players
 * all walking, every NPC of the Uranium world with a tenth of them stepping, a fiftieth of the players hit and chatting
 * ({@link WorldFeedCostBench}'s heaviest load), each player's view update flushed as the game thread flushes it; the
 * world's feed read in process into the JVM's map hub, which sends each link its frames over a real loopback WebSocket.
 * Five rows: no link; {@code -Dfastrsc.map.links} (2,000) public links; as many owner links, each of a login of its own
 * whose token names one player and whose INTEREST asks for that player's stream (§7.5), so that it is sent the public
 * frame, the owner's events and the character's own stream; for the game's own cost of sending a client its tick, as
 * many game connections over loopback TCP to a {@code SocketTransport} of the game's, each handed every public frame of
 * the tick as {@code GameServer.flush} hands a client its bytes; and, for what TLS at the JVM would cost a link, as many
 * loopback TLS 1.3 sockets of the JVM's own TLS, each handed the public frame as one WebSocket message and written,
 * encrypted apart, by a virtual thread of its own ({@link Bench#openTls}).
 *
 * <p>The game thread's columns are timed on the bench's thread: the feed's sample, the flushes (with the taps' copies
 * on the owner row), the taps' cleanup ({@link OwnTaps#tick}), the feed thread's frame, and the hub's tick, the frame
 * read into the world's rows and each audience's frame made and offered to its links (wall and CPU), under the shards'
 * held wakes as {@code MapFeed} publishes. Beside them, what the website's own reading of the world costs it: its
 * link's frame a tick, decoded and applied as {@code SiteWorlds} does.
 *
 * <p>The rest of the process's CPU is split by thread. The server's I/O is the transport's shards' (the threads named
 * {@code tcp shard …}, which write the map links and the game connections), the virtual threads' carriers' (each link's
 * reader, the owner taps' fan-out, a link's seed), the JDK's I/O pollers' and the transport's timers': each thread's
 * CPU ({@link ThreadMXBean#getThreadCpuTime}) read each tick, so a thread that ends loses at most its last tick; no
 * other virtual thread runs while the bench measures. The pages are not virtual: one platform thread of the bench reads
 * every socket through a selector and pings each map link every 5 s as a page does, its CPU read alone. What is left of
 * the process's CPU is the collector's, the compilers' and the JVM's own threads'. Bytes a link are what its socket was
 * sent, WebSocket framing included. Ticks paced every {@code -Dfastrsc.map.paceMs} (160). With {@code
 * -Pfastrsc.map.jfr=<dir>} each row is recorded, {@code <row>.jfr}. Prints two tables; tagged {@code soak}. Needs the
 * data root.
 */
@Tag("soak")
class MapLinkCostBench {

    private static final int PLAYERS = 2_000;
    private static final int WARM = 100;
    private static final int TICKS = 400;
    private static final int LINKS = Integer.getInteger("fastrsc.map.links", 2_000);
    private static final long PACE_MS = Long.getLong("fastrsc.map.paceMs", 160);
    /** Where each row's flight recording goes, {@code <row>.jfr}; null for none. */
    private static final String JFR = System.getProperty("fastrsc.map.jfr");
    /** WATCH and INTEREST (docs/2026-11-24-world-map.md §7.1). */
    private static final int WATCH = 16;

    private static final int INTEREST = 19;
    private static final byte[] KEY = "b".repeat(32).getBytes(StandardCharsets.US_ASCII);
    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final ThreadMXBean THREADS = ManagementFactory.getThreadMXBean();
    private static final com.sun.management.OperatingSystemMXBean OS =
            (com.sun.management.OperatingSystemMXBean) ManagementFactory.getOperatingSystemMXBean();
    /** The server's I/O threads: the virtual threads' carriers, the JDK's pollers, the transport's timers. */
    private static final Pattern IO_THREAD = Pattern.compile("ForkJoinPool-\\d+-.+|.+-Poller|bot-transport-timers|tcp shard \\d+");

    @Test
    void costPerTick() throws Exception {
        TapWorld w = new TapWorld("uranium.conf");
        GameWorld world = w.world;
        world.populate();
        List<Player> players = new ArrayList<>();
        Random r = new Random(1);
        for (int i = 0; i < PLAYERS; i++) {
            Player p = w.join("p" + i, i + 1, 60 + r.nextInt(600), 100 + r.nextInt(3000), 10010);
            p.resetWornItems();
            players.add(p);
        }
        int npcs = 0;
        for (int i = 0; i < world.npcCount; i++) {
            npcs += world.npcs[i] != null ? 1 : 0;
        }
        StringBuilder game = new StringBuilder();
        StringBuilder io = new StringBuilder();
        String head = String.format("map link cost: %d players, %d NPCs, %d ground items; %d ticks measured after %d, one each %d ms;"
                + " %d cores (%s)%n", PLAYERS, npcs, world.ground.count(), TICKS, WARM, PACE_MS, Runtime.getRuntime().availableProcessors(),
                cpu());
        game.append(String.format("%8s %-7s %10s %10s %10s %10s %10s %10s %8s %10s%n", "links", "", "sample µs", "flushes µs",
                "taps µs", "feed µs", "hub µs", "hub CPU µs", "site B", "site µs"));
        io.append(String.format("%8s %-7s %10s %12s %12s %12s %12s%n", "links", "", "B a link", "server I/O µs", "a link µs",
                "pages µs", "rest µs"));
        try (MapEndpoint endpoint = new MapEndpoint("radium", "radium-1", id -> id == 1 ? KEY : null, line -> {});
                Pages pages = new Pages()) {
            endpoint.tap(w.taps);
            Bench b = new Bench(w, players, r, endpoint, pages);
            for (int t = 0; t < WARM; t++) {
                b.tick(false);
            }
            b.siteJoin();
            b.measure("none", 0, game, io);

            List<SocketChannel> links = b.open(i -> MapToken.sign(new MapToken("radium", MapToken.Audience.PUBLIC, null, List.of(), -1, false, false,
                    false, List.of(), null, 0, expires()), 1, KEY, MAPPER), i -> null);
            b.measure("public", LINKS, game, io);
            b.close(links);

            links = b.open(i -> MapToken.sign(new MapToken("radium", MapToken.Audience.OWNER, "o" + i, List.of("p" + i), -1, false,
                    false, false, List.of(), null, 0, expires()), 1, KEY, MAPPER), i -> "p" + i);
            long until = System.nanoTime() + TimeUnit.SECONDS.toNanos(60);
            while (w.taps.tapped() < LINKS && System.nanoTime() < until) {
                b.tick(false);
            }
            assertEquals(LINKS, w.taps.tapped(), "every owner's character tapped");
            b.measure("owner", LINKS, game, io);
            b.close(links);

            links = b.openGame();
            b.measure("game", LINKS, game, io);
            b.closeGame(links);

            links = b.openTls();
            b.measure("tls", LINKS, game, io);
            b.closeTls(links);
            assertEquals(0, b.recorder.dropped(), "no sample dropped");
        } finally {
            w.taps.close();
        }
        System.out.print(head + game + io);
    }

    /** A token lapses {@link MapToken#LIFETIME_S} after it is minted, so each link's is minted as it opens: a row's 500 ticks take 80 s. */
    private static long expires() {
        return System.currentTimeMillis() / 1000 + MapToken.LIFETIME_S;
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
        final TapWorld w;
        final GameWorld world;
        final List<Player> players;
        final Random r;
        final MapEndpoint endpoint;
        final Pages pages;
        final FeedRecorder recorder;
        final WorldFeed feed;
        final WorldFeed.Reader reader;
        final FeedWorld rows;
        final MapHub hub;
        final WorldWire.Decoder decoder = new WorldWire.Decoder();
        final ConcurrentLinkedQueue<byte[]> site = new ConcurrentLinkedQueue<>();
        final WorldWire.Decoder siteDecoder = new WorldWire.Decoder();
        final FeedWorld siteRows = new FeedWorld(1, true);
        /** The game row's transport and its connections, and the public frames of the tick to hand them. */
        SocketTransport gameTransport;
        final List<Connection> gameConnections = new java.util.concurrent.CopyOnWriteArrayList<>();
        final ConcurrentLinkedQueue<byte[]> publicFrames = new ConcurrentLinkedQueue<>();
        MapHub.Watcher publicWatcher;
        /** The TLS row's server socket, its accepted sockets, their writers and each one's queue. */
        javax.net.ssl.SSLServerSocket tlsServer;
        final List<java.net.Socket> tlsSockets = new java.util.concurrent.CopyOnWriteArrayList<>();
        final List<Thread> tlsWriters = new java.util.concurrent.CopyOnWriteArrayList<>();
        final List<java.util.concurrent.BlockingQueue<byte[]>> tlsQueues = new java.util.concurrent.CopyOnWriteArrayList<>();
        /** Each I/O thread's CPU when last read, by id. */
        final Map<Long, Long> ioSeen = new HashMap<>();
        int t;
        long sampleNs;
        long flushNs;
        long tapsNs;
        long feedNs;
        long hubNs;
        long hubCpuNs;
        long siteBytes;
        long siteNs;
        long ioNs;

        Bench(TapWorld w, List<Player> players, Random r, MapEndpoint endpoint, Pages pages) {
            this.w = w;
            this.world = w.world;
            this.players = players;
            this.r = r;
            this.endpoint = endpoint;
            this.pages = pages;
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

        /**
         * {@link #LINKS} links opened, link {@code i} signed in by {@code tokens.apply(i)} and asking for the stream of
         * {@code interests.apply(i)} when not null, each watching world 1, read by the pages; ticked until the hub has
         * them all, then {@link #WARM} ticks more.
         */
        List<SocketChannel> open(IntFunction<String> tokens, IntFunction<String> interests) throws InterruptedException {
            List<SocketChannel> links = new ArrayList<>();
            List<Thread> opening = new ArrayList<>();
            for (int i = 0; i < LINKS; i++) {
                int k = i;
                opening.add(Thread.ofVirtual().start(() -> {
                    try {
                        SocketChannel l = page(endpoint.port(), tokens.apply(k), interests.apply(k), pages.bytes);
                        pages.add(l, true);
                        synchronized (links) {
                            links.add(l);
                        }
                    } catch (IOException e) {
                        throw new IllegalStateException(e);
                    }
                }));
            }
            for (Thread th : opening) {
                th.join();
            }
            assertEquals(LINKS, links.size(), "every link opened");
            long until = System.nanoTime() + TimeUnit.SECONDS.toNanos(60);
            while (hub.viewers() < LINKS + 1 && System.nanoTime() < until) {
                tick(false);
            }
            assertEquals(LINKS + 1, hub.viewers(), "every link watching, and the site's");
            for (int i = 0; i < WARM; i++) {
                tick(false);
            }
            return links;
        }

        /**
         * {@link #LINKS} game connections over loopback TCP to a {@link SocketTransport} of the game's, read by the pages,
         * each handed every public frame of a tick as the game thread hands a client its tick ({@code GameServer.flush},
         * under {@link SocketTransport#holdWakes}); ticked {@link #WARM} times.
         */
        List<SocketChannel> openGame() throws Exception {
            gameTransport = new SocketTransport(false, line -> {});
            gameTransport.start(0, e -> {
                if (e instanceof NetEvent.Accepted a) {
                    gameConnections.add(a.connection());
                }
            });
            List<SocketChannel> links = new ArrayList<>();
            for (int i = 0; i < LINKS; i++) {
                SocketChannel ch = SocketChannel.open(new InetSocketAddress(InetAddress.getLoopbackAddress(), gameTransport.port()));
                ch.socket().setTcpNoDelay(true);
                ch.configureBlocking(false);
                pages.add(ch, false);
                links.add(ch);
            }
            long until = System.nanoTime() + TimeUnit.SECONDS.toNanos(60);
            while (gameConnections.size() < LINKS && System.nanoTime() < until) {
                Thread.sleep(10);
            }
            assertEquals(LINKS, gameConnections.size(), "every game connection accepted");
            joinPublic();
            return links;
        }

        /** The public frames collected for the game and TLS rows from now on; ticked {@link #WARM} times. */
        private void joinPublic() throws InterruptedException {
            publicWatcher = hub.joinAnonymous(new MapHub.Sink() {
                @Override
                public void event(String event, String data) {}

                @Override
                public void frame(byte[] frame) {
                    publicFrames.add(frame);
                }

                @Override
                public void end(int code, String msg) {}
            }, 1);
            for (int i = 0; i < WARM; i++) {
                tick(false);
            }
        }

        void closeGame(List<SocketChannel> links) {
            hub.leave(publicWatcher);
            gameTransport.close();
            gameConnections.clear();
            closeAll(links);
        }

        /**
         * {@link #LINKS} links over loopback TLS 1.3 to an {@code SSLServerSocket} of the JVM's own TLS (the context a world
         * builds from a PEM chain and key, {@code Tls.context}; its default cipher), each written by a virtual thread of its
         * own that takes the link's messages from its queue and writes each into its socket, encrypted apart: the writer
         * a link that a map link over TLS had. Each is handed every public frame of a tick as one WebSocket message. The
         * pages read the encrypted bytes without decrypting them, the handshake done before; ticked {@link #WARM} times.
         */
        List<SocketChannel> openTls() throws Exception {
            tlsServer = (javax.net.ssl.SSLServerSocket) fastrsc.server.net.NetFixtures.tls().getServerSocketFactory()
                    .createServerSocket(0, LINKS, InetAddress.getLoopbackAddress());
            tlsServer.setEnabledProtocols(new String[] {"TLSv1.3"});
            Thread accepting = Thread.ofPlatform().name("bench tls accept").daemon().start(() -> {
                while (!tlsServer.isClosed()) {
                    try {
                        javax.net.ssl.SSLSocket s = (javax.net.ssl.SSLSocket) tlsServer.accept();
                        s.setTcpNoDelay(true);
                        tlsSockets.add(s);
                        java.util.concurrent.BlockingQueue<byte[]> q = new java.util.concurrent.LinkedBlockingQueue<>();
                        tlsWriters.add(Thread.ofVirtual().start(() -> {
                            try {
                                s.startHandshake();
                                tlsQueues.add(q);
                                OutputStream out = s.getOutputStream();
                                while (true) {
                                    out.write(q.take());
                                }
                            } catch (IOException | InterruptedException e) {
                                // the row ended
                            }
                        }));
                    } catch (IOException e) {
                        return;
                    }
                }
            });
            javax.net.ssl.SSLContext client = javax.net.ssl.SSLContext.getInstance("TLSv1.3");
            client.init(null, new javax.net.ssl.TrustManager[] {new javax.net.ssl.X509TrustManager() {
                @Override
                public void checkClientTrusted(java.security.cert.X509Certificate[] chain, String auth) {}

                @Override
                public void checkServerTrusted(java.security.cert.X509Certificate[] chain, String auth) {}

                @Override
                public java.security.cert.X509Certificate[] getAcceptedIssuers() {
                    return new java.security.cert.X509Certificate[0];
                }
            }}, null);
            List<SocketChannel> links = new ArrayList<>();
            List<Thread> opening = new ArrayList<>();
            for (int i = 0; i < LINKS; i++) {
                opening.add(Thread.ofVirtual().start(() -> {
                    try {
                        SocketChannel ch = SocketChannel.open(new InetSocketAddress(InetAddress.getLoopbackAddress(), tlsServer.getLocalPort()));
                        ch.socket().setTcpNoDelay(true);
                        // The page's side of the handshake alone: after it the pages read the channel, never this socket.
                        javax.net.ssl.SSLSocket s = (javax.net.ssl.SSLSocket) client.getSocketFactory()
                                .createSocket(ch.socket(), "localhost", tlsServer.getLocalPort(), false);
                        s.startHandshake();
                        ch.configureBlocking(false);
                        pages.add(ch, false);
                        synchronized (links) {
                            links.add(ch);
                        }
                    } catch (IOException e) {
                        throw new IllegalStateException(e);
                    }
                }));
            }
            for (Thread th : opening) {
                th.join();
            }
            assertEquals(LINKS, links.size(), "every TLS link opened");
            long until = System.nanoTime() + TimeUnit.SECONDS.toNanos(60);
            while (tlsQueues.size() < LINKS && System.nanoTime() < until) {
                Thread.sleep(10);
            }
            assertEquals(LINKS, tlsQueues.size(), "every TLS link's handshake done");
            assertTrue(accepting.isAlive(), "accepting");
            joinPublic();
            return links;
        }

        void closeTls(List<SocketChannel> links) throws IOException {
            hub.leave(publicWatcher);
            tlsServer.close();
            tlsQueues.clear();
            for (Thread th : tlsWriters) {
                th.interrupt();
            }
            tlsWriters.clear();
            for (java.net.Socket s : tlsSockets) {
                s.close();
            }
            tlsSockets.clear();
            closeAll(links);
        }

        private static void closeAll(List<SocketChannel> links) {
            for (SocketChannel l : links) {
                try {
                    l.close();
                } catch (IOException e) {
                    // closing anyway
                }
            }
        }

        /** {@code links} closed, ticked until the hub has let them go. */
        void close(List<SocketChannel> links) throws InterruptedException {
            for (SocketChannel l : links) {
                try {
                    l.close();
                } catch (IOException e) {
                    // closing anyway
                }
            }
            long until = System.nanoTime() + TimeUnit.SECONDS.toNanos(60);
            while ((hub.viewers() > 1 || w.taps.tapped() > 0) && System.nanoTime() < until) {
                tick(false);
            }
            assertEquals(1, hub.viewers(), "only the site's link left");
        }

        void measure(String audience, int links, StringBuilder game, StringBuilder io) throws Exception {
            try (jdk.jfr.Recording jfr = record()) {
                measured(audience, links, game, io);
                if (jfr != null) {
                    jfr.dump(java.nio.file.Path.of(JFR, audience + ".jfr"));
                }
            }
        }

        /**
         * With {@code -Pfastrsc.map.jfr=<dir>}, a recording of the row: the profile's settings, with CPU-time samples
         * each millisecond of a thread's CPU, and every socket write, without its stack.
         */
        private static jdk.jfr.Recording record() throws Exception {
            if (JFR == null) {
                return null;
            }
            java.nio.file.Files.createDirectories(java.nio.file.Path.of(JFR));
            jdk.jfr.Recording r = new jdk.jfr.Recording(jdk.jfr.Configuration.getConfiguration("profile"));
            r.enable("jdk.CPUTimeSample").with("throttle", "1ms").withStackTrace();
            r.enable("jdk.SocketWrite").withThreshold(java.time.Duration.ZERO).withoutStackTrace();
            r.enable("jdk.ThreadPark").withThreshold(java.time.Duration.ofMillis(1)).withStackTrace();
            r.start();
            return r;
        }

        private void measured(String audience, int links, StringBuilder game, StringBuilder io) throws InterruptedException {
            sampleNs = flushNs = tapsNs = feedNs = hubNs = hubCpuNs = siteBytes = siteNs = ioNs = 0;
            long sent = pages.bytes.sum();
            ioCpu();
            long cpu0 = OS.getProcessCpuTime();
            long own0 = THREADS.getCurrentThreadCpuTime();
            long pages0 = pages.cpu();
            for (int i = 0; i < TICKS; i++) {
                tick(true);
                ioNs += ioCpu();
            }
            long process = OS.getProcessCpuTime() - cpu0;
            long own = THREADS.getCurrentThreadCpuTime() - own0;
            long read = pages.cpu() - pages0;
            long rest = process - own - ioNs - read;
            long perLink = links == 0 ? 0 : (pages.bytes.sum() - sent) / links / TICKS;
            game.append(String.format("%8d %-7s %10.1f %10.1f %10.1f %10.1f %10.1f %10.1f %8d %10.1f%n", links, audience,
                    sampleNs / 1e3 / TICKS, flushNs / 1e3 / TICKS, tapsNs / 1e3 / TICKS, feedNs / 1e3 / TICKS, hubNs / 1e3 / TICKS,
                    hubCpuNs / 1e3 / TICKS, siteBytes / TICKS, siteNs / 1e3 / TICKS));
            io.append(String.format("%8d %-7s %10d %12.1f %12.2f %12.1f %12.1f%n", links, audience, perLink, ioNs / 1e3 / TICKS,
                    links == 0 ? 0 : ioNs / 1e3 / TICKS / links, read / 1e3 / TICKS, rest / 1e3 / TICKS));
        }

        /** The I/O threads' CPU since the last call. */
        long ioCpu() {
            long d = 0;
            for (ThreadInfo ti : THREADS.getThreadInfo(THREADS.getAllThreadIds(), 0)) {
                if (ti == null || !IO_THREAD.matcher(ti.getThreadName()).matches()) {
                    continue;
                }
                long c = THREADS.getThreadCpuTime(ti.getThreadId());
                if (c < 0) {
                    continue;
                }
                Long was = ioSeen.put(ti.getThreadId(), c);
                d += c - (was == null ? 0 : was);
            }
            return d;
        }

        void tick(boolean measured) throws InterruptedException {
            long start = System.nanoTime();
            WorldFeedCostBench.change(world, players, r, 1.0, t);
            for (Player p : players) {
                if (p.hasMoved) {
                    world.regions.moved(p);
                }
            }
            for (int i = 0; i < world.npcCount; i++) {
                Npc n = world.npcs[i];
                if (n != null && n.hasMoved) {
                    world.regions.moved(n);
                }
            }
            w.view.startUpdates();
            long flush = 0;
            for (Player p : players) {
                w.view.sendUpdatePackets(p);
                long f0 = System.nanoTime();
                byte[] lent = p.out.lend();
                flush += System.nanoTime() - f0;
                p.out.giveBack.accept(lent);
            }
            long s0 = System.nanoTime();
            if (recorder.begin(t)) {
                WorldFeedCostBench.cleanupWalk(world, players, recorder);
                recorder.end();
            }
            long s1 = System.nanoTime();
            w.taps.tick();
            long s2 = System.nanoTime();
            world.advanceTick();
            long s3 = System.nanoTime();
            feed.step();
            long s4 = System.nanoTime();
            long c0 = THREADS.getCurrentThreadCpuTime();
            for (byte[] f; (f = reader.poll(0, TimeUnit.MILLISECONDS)) != null; ) {
                int[] at = {0};
                long len = varint(f, at);
                SocketTransport.holdWakes();
                try {
                    hub.publish(rows, rows.apply(decoder.decode(f, at[0], (int) len), System.currentTimeMillis()));
                } finally {
                    SocketTransport.wakeHeld();
                }
            }
            long s5 = System.nanoTime();
            long c1 = THREADS.getCurrentThreadCpuTime();
            long b = 0;
            for (byte[] f; (f = site.poll()) != null; ) {
                b += f.length;
                siteRows.apply(siteDecoder.decode(f, 0, f.length), System.currentTimeMillis());
            }
            long s6 = System.nanoTime();
            if (!gameConnections.isEmpty()) {
                SocketTransport.holdWakes();
                for (byte[] f; (f = publicFrames.poll()) != null; ) {
                    for (Connection c : gameConnections) {
                        c.write(f);
                    }
                }
                SocketTransport.wakeHeld();
            }
            if (!tlsQueues.isEmpty()) {
                for (byte[] f; (f = publicFrames.poll()) != null; ) {
                    byte[] m = fastrsc.server.net.WebSocketWire.binary(f, f.length);
                    for (java.util.concurrent.BlockingQueue<byte[]> q : tlsQueues) {
                        q.add(m);
                    }
                }
            }
            if (measured) {
                flushNs += flush;
                sampleNs += s1 - s0;
                tapsNs += s2 - s1;
                feedNs += s4 - s3;
                hubNs += s5 - s4;
                hubCpuNs += c1 - c0;
                siteBytes += b;
                siteNs += s6 - s5;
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

    /**
     * A page's map link over a raw socket, blocking until it is set up: signed in by {@code token}, welcomed, watching
     * world 1, asking for {@code interest}'s stream when not null; then non-blocking, for the pages' selector.
     */
    private static SocketChannel page(int port, String token, String interest, LongAdder bytes) throws IOException {
        SocketChannel ch = SocketChannel.open(new InetSocketAddress(InetAddress.getLoopbackAddress(), port));
        ch.socket().setTcpNoDelay(true);
        ch.socket().setSoTimeout(30_000);
        OutputStream out = ch.socket().getOutputStream();
        InputStream in = ch.socket().getInputStream();
        out.write(("GET /ws/radium-1 HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                + "Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n"
                + "Sec-WebSocket-Protocol: fastrsc-map.1\r\n\r\n").getBytes(StandardCharsets.US_ASCII));
        String head = head(in);
        assertTrue(head.startsWith("HTTP/1.1 101"), head);
        out.write(masked(new BotWire.Out(512).raw(BotWire.PREAMBLE, 0, BotWire.PREAMBLE.length)
                .frame(BotWire.control(BotWire.HELLO), new BotWire.Out(512).str("bench").str(token).uv(0))));
        int welcome = in.read(new byte[1 << 16]);
        assertTrue(welcome > 0, "welcomed");
        bytes.add(welcome);
        out.write(masked(new BotWire.Out(8).frame(BotWire.control(WATCH), new BotWire.Out(4).uv(1))));
        if (interest != null) {
            out.write(masked(new BotWire.Out(64).frame(BotWire.control(INTEREST), new BotWire.Out(64).uv(1).str(interest))));
        }
        ch.configureBlocking(false);
        return ch;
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

    /** {@code f} as one masked binary WebSocket message. */
    private static byte[] masked(BotWire.Out f) {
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
        m.writeBytes(mask);
        for (int i = 0; i < p.length; i++) {
            m.write(p[i] ^ mask[i & 3]);
        }
        return m.toByteArray();
    }

    /** The pages: one platform thread reading every link through a selector, its bytes counted and dropped. */
    private static final class Pages implements AutoCloseable {
        private static final byte[] PING = masked(new BotWire.Out(16).frame(BotWire.control(BotWire.PING), new BotWire.Out(10).uv(1)));

        final LongAdder bytes = new LongAdder();
        private final Selector selector = Selector.open();
        private final ConcurrentLinkedQueue<Map.Entry<SocketChannel, Boolean>> joining = new ConcurrentLinkedQueue<>();
        private final Thread thread;
        private volatile boolean closed;

        Pages() throws IOException {
            thread = Thread.ofPlatform().name("bench pages").daemon().start(this::run);
        }

        /** {@code l} read from now on, and pinged as a page pings its link when {@code ping}. */
        void add(SocketChannel l, boolean ping) {
            joining.add(Map.entry(l, ping));
            selector.wakeup();
        }

        long cpu() {
            return THREADS.getThreadCpuTime(thread.threadId());
        }

        private void run() {
            ByteBuffer buf = ByteBuffer.allocateDirect(1 << 16);
            long ping = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
            try {
                while (!closed) {
                    selector.select(1_000);
                    for (Map.Entry<SocketChannel, Boolean> l; (l = joining.poll()) != null; ) {
                        l.getKey().register(selector, SelectionKey.OP_READ, l.getValue());
                    }
                    for (SelectionKey k : selector.selectedKeys()) {
                        read(k, buf);
                    }
                    selector.selectedKeys().clear();
                    if (System.nanoTime() - ping >= 0) {
                        ping += TimeUnit.SECONDS.toNanos(5);
                        for (SelectionKey k : selector.keys()) {
                            if (k.attachment() == Boolean.TRUE) {
                                ping((SocketChannel) k.channel());
                            }
                        }
                    }
                }
            } catch (IOException e) {
                throw new IllegalStateException(e);
            }
        }

        private void read(SelectionKey k, ByteBuffer buf) {
            SocketChannel l = (SocketChannel) k.channel();
            try {
                for (int n; ; ) {
                    buf.clear();
                    n = l.read(buf);
                    if (n < 0) {
                        k.cancel();
                        l.close();
                        return;
                    }
                    bytes.add(n);
                    if (n < buf.capacity()) {
                        return;
                    }
                }
            } catch (IOException e) {
                k.cancel();
            }
        }

        private static void ping(SocketChannel l) {
            ByteBuffer b = ByteBuffer.wrap(PING);
            try {
                while (b.hasRemaining() && l.isOpen()) {
                    l.write(b);
                }
            } catch (IOException e) {
                // closed
            }
        }

        @Override
        public void close() throws IOException {
            closed = true;
            selector.wakeup();
            try {
                thread.join();
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                return;
            }
            for (SelectionKey k : selector.keys()) {
                k.channel().close();
            }
            selector.close();
        }
    }
}
