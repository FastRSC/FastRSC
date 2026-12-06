package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.lang.management.ManagementFactory;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.WebSocket;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Properties;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicLong;
import java.util.zip.GZIPInputStream;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.springframework.boot.SpringApplication;
import org.springframework.boot.web.server.context.WebServerApplicationContext;
import org.springframework.context.ConfigurableApplicationContext;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * {@link WorldMapCostBench}'s replay through the service's own WebSocket: anonymous sockets, each from an address of
 * its own, are sent the recording's ticks from {@code -Dfastrsc.map.from} to {@code -Dfastrsc.map.to}, with one and
 * with {@code -Dfastrsc.map.viewers}. Every socket must read every frame whole (one of them decodes each). The process's
 * CPU a tick counts the sockets' reading too, so the cost per viewer is an upper bound. Prints a table.
 */
class WorldMapSocketBench {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    private final Path recording = Path.of(System.getProperty("fastrsc.map.recording", "feed.ndjson.gz"));
    private final long from = Long.getLong("fastrsc.map.from", 900);
    private final long to = Long.getLong("fastrsc.map.to", 1880);
    private final int many = Integer.getInteger("fastrsc.map.viewers", 100);

    @TempDir
    Path dir;

    @Test
    void costPerTickThroughSockets() throws Exception {
        StringBuilder out = new StringBuilder();
        out.append(String.format(
                "recording %s, ticks %d to %d, through the service's socket%n", recording.getFileName(), from, to));
        pass(1, null);
        pass(1, out);
        pass(many, out);
        System.out.print(out);
    }

    /** Counts a socket's frames and bytes; the first socket's frames are decoded too. */
    private static final class Counter implements WebSocket.Listener {
        final AtomicLong frames = new AtomicLong();
        final AtomicLong bytes = new AtomicLong();
        final WorldWire.@Nullable Decoder decoder;
        private final java.io.ByteArrayOutputStream part = new java.io.ByteArrayOutputStream();

        Counter(boolean decode) {
            decoder = decode ? new WorldWire.Decoder() : null;
        }

        @Override
        public @Nullable CompletionStage<?> onBinary(WebSocket w, ByteBuffer data, boolean last) {
            bytes.addAndGet(data.remaining());
            if (decoder != null) {
                byte[] b = new byte[data.remaining()];
                data.get(b);
                part.writeBytes(b);
            }
            if (last) {
                frames.incrementAndGet();
                if (decoder != null) {
                    decoder.decode(part.toByteArray());
                    part.reset();
                }
            }
            w.request(1);
            return null;
        }
    }

    private void pass(int viewers, @Nullable StringBuilder out) throws Exception {
        Path d = Files.createTempDirectory(dir, "pass");
        Files.writeString(d.resolve("token"), "t".repeat(40) + "\n");
        Properties p = new Properties();
        p.setProperty("data_root", "root");
        p.setProperty("realm_conf", "radium.conf");
        p.setProperty("client_cache", "cache");
        p.setProperty("bake_dir", "bake");
        p.setProperty("feed_token_file", "token");
        p.setProperty("worlds", "1=127.0.0.1:44001");
        p.setProperty("client_address_header", "X-Forwarded-For");
        MapSettings settings = MapSettings.of(p, d);
        FeedWorld world = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(world), ViewScope.PUBLIC, MAPPER);
        StaffAuth auth = new StaffAuth(new FakeSessions(), System::currentTimeMillis, token -> {});
        PageSocket stream = new PageSocket(auth, MAPPER, settings.clientAddress(), java.util.Map.of());
        stream.register("map", new MapTopic(hub));
        System.setProperty("org.springframework.boot.logging.LoggingSystem", "none");
        SpringApplication app = new SpringApplication(MapWebTest.App.class);
        app.setRegisterShutdownHook(false);
        app.addInitializers(ctx -> {
            var beans = ctx.getBeanFactory();
            beans.registerSingleton("mapSettings", settings);
            beans.registerSingleton("worldHub", hub);
            beans.registerSingleton("pageSocket", stream);
        });
        HttpClient http = HttpClient.newHttpClient();
        List<WebSocket> sockets = new ArrayList<>();
        List<Counter> counters = new ArrayList<>();
        var os = (com.sun.management.OperatingSystemMXBean) ManagementFactory.getOperatingSystemMXBean();
        try (ConfigurableApplicationContext context = app.run(
                "--server.address=127.0.0.1",
                "--server.port=0",
                "--spring.main.banner-mode=off",
                "--spring.main.log-startup-info=false")) {
            int port = ((WebServerApplicationContext) context).getWebServer().getPort();
            long ticks = 0;
            long publishNs = 0;
            long cpu0 = 0;
            long wall0 = 0;
            try (BufferedReader lines = open(recording)) {
                for (String line; (line = lines.readLine()) != null; ) {
                    FeedWorld.Change change = world.apply(MAPPER.readTree(line), 0);
                    long tick = world.tick();
                    if (tick == from - 1 && sockets.isEmpty()) {
                        for (int i = 0; i < viewers; i++) {
                            Counter c = new Counter(i == 0);
                            WebSocket ws = http.newWebSocketBuilder()
                                    .header("X-Forwarded-For", "10.0." + (i / 250) + "." + (i % 250 + 1))
                                    .buildAsync(URI.create("ws://127.0.0.1:" + port + "/api/ws"), c)
                                    .get(10, TimeUnit.SECONDS);
                            MapWebTest.subscribeMap(ws, "{}");
                            sockets.add(ws);
                            counters.add(c);
                        }
                        long until = System.nanoTime() + 20_000_000_000L;
                        // A hello, then the seed.
                        while (counters.stream().anyMatch(c -> c.frames.get() < 2) && System.nanoTime() < until) {
                            Thread.sleep(50);
                        }
                        for (Counter c : counters) {
                            c.frames.set(0);
                            c.bytes.set(0);
                        }
                        cpu0 = os.getProcessCpuTime();
                        wall0 = System.nanoTime();
                    }
                    long t0 = System.nanoTime();
                    hub.publish(world, change);
                    long t1 = System.nanoTime();
                    if (tick >= from && tick < to) {
                        ticks++;
                        publishNs += t1 - t0;
                        // The feed's pace, scaled down: the sockets drain between ticks as they would at 640 ms.
                        Thread.sleep(5);
                    }
                    if (tick >= to - 1 && !sockets.isEmpty()) {
                        break;
                    }
                }
            }
            long until = System.nanoTime() + 30_000_000_000L;
            while (counters.stream()
                            .anyMatch(c ->
                                    c.frames.get() < counters.getFirst().frames.get())
                    && System.nanoTime() < until) {
                Thread.sleep(100);
            }
            Thread.sleep(500);
            long cpu = os.getProcessCpuTime() - cpu0;
            long wall = System.nanoTime() - wall0;
            long frames = counters.getFirst().frames.get();
            for (Counter c : counters) {
                assertEquals(frames, c.frames.get(), "every socket read every frame");
            }
            assertTrue(frames >= ticks - 2, frames + " frames for " + ticks + " ticks");
            if (out != null) {
                long bytes = counters.stream().mapToLong(c -> c.bytes.get()).sum();
                out.append(String.format(
                        "%d socket(s): %d frames each, %.0f B a tick a socket; hub %.1f µs a tick; the process's CPU"
                                + " %.1f µs a tick (%.1f ms of %.1f s)%n",
                        viewers,
                        frames,
                        (double) bytes / viewers / ticks,
                        publishNs / 1e3 / ticks,
                        cpu / 1e3 / ticks,
                        cpu / 1e6,
                        wall / 1e9));
            }
        } finally {
            sockets.forEach(WebSocket::abort);
        }
    }

    private static BufferedReader open(Path p) throws IOException {
        InputStream in = Files.newInputStream(p);
        if (p.toString().endsWith(".gz")) {
            in = new GZIPInputStream(in, 1 << 16);
        }
        return new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8), 1 << 16);
    }
}
