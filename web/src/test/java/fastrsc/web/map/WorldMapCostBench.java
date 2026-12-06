package fastrsc.web.map;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.net.InetSocketAddress;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.Principal;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.atomic.AtomicLong;
import java.util.zip.Deflater;
import java.util.zip.GZIPInputStream;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.stream.StreamClient;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import org.springframework.http.HttpHeaders;
import org.springframework.web.socket.BinaryMessage;
import org.springframework.web.socket.CloseStatus;
import org.springframework.web.socket.TextMessage;
import org.springframework.web.socket.WebSocketExtension;
import org.springframework.web.socket.WebSocketMessage;
import org.springframework.web.socket.WebSocketSession;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * What the map service costs a tick for a recorded feed ({@code :web:mapBench -Pfastrsc.map.recording=<feed.ndjson[.gz]>}): the
 * feed's bytes per class, its decoding, and per viewer the bytes per class it is sent, what permessage-deflate would
 * make of them (one deflater a socket, as a browser negotiates it, and one a message), and the hub's time a tick with
 * one viewer of each audience and with {@code -Dfastrsc.map.viewers} anonymous ones, of it the frames' writing and
 * their deflating, each with the hub's tick frames deflated (on) and not (off, as it runs; seeds are deflated in both). Viewers join at tick {@code -Dfastrsc.map.from} and are
 * measured until {@code -Dfastrsc.map.to}. With {@code -Dfastrsc.map.dump=<dir>}, the frames an anonymous viewer and
 * the staff one are sent (deflated or not as sent) go to {@code anonymous-<on|off>.frames} and
 * {@code staff-<on|off>.frames} there, each after its length as four bytes, big-endian. Prints a table.
 */
class WorldMapCostBench {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final List<String> PARTS = List.of("players", "npcs", "ground", "chat", "other");

    private final Path recording = Path.of(System.getProperty("fastrsc.map.recording", "feed.ndjson.gz"));
    private final long from = Long.getLong("fastrsc.map.from", 900);
    private final long to = Long.getLong("fastrsc.map.to", 1880);
    private final int many = Integer.getInteger("fastrsc.map.viewers", 100);
    private final @Nullable String dump = System.getProperty("fastrsc.map.dump");

    @Test
    void costPerTick() throws Exception {
        StringBuilder out = new StringBuilder();
        out.append(String.format("recording %s, ticks %d to %d%n", recording.getFileName(), from, to));
        pass(1, true, null);
        for (boolean deflate : new boolean[] {true, false}) {
            pass(1, deflate, out);
            pass(many, deflate, out);
        }
        System.out.print(out);
    }

    /** One replay of the recording with {@code anonymous} anonymous viewers and one staff viewer. */
    private void pass(int anonymous, boolean deflate, @Nullable StringBuilder out) throws Exception {
        FeedWorld world = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(world), ViewScope.PUBLIC, MAPPER, new PublicIds(), deflate);
        List<Capture> anon = new ArrayList<>();
        Capture staff = null;
        long[] feedBytes = new long[PARTS.size()];
        long feedTotal = 0;
        long decodeNs = 0;
        long binaryNs = 0;
        long binaryBytes = 0;
        long[] binaryParts = new long[PARTS.size()];
        FeedWorld shadow = new FeedWorld(1);
        WorldWire.Decoder feedDecoder = new WorldWire.Decoder();
        BinaryFeed binary = new BinaryFeed();
        long publishNs = 0;
        long encodeNs = 0;
        long deflateNs = 0;
        long ticks = 0;
        try (BufferedReader lines = open(recording)) {
            for (String line; (line = lines.readLine()) != null; ) {
                long t0 = System.nanoTime();
                JsonNode frame = MAPPER.readTree(line);
                // Read as the live feed was, a tick each 640 ms, so a seed leaves out what no longer shows.
                FeedWorld.Change change =
                        world.apply(frame, frame.path("d").path("tick").asLong(0) * 640);
                long t1 = System.nanoTime();
                long tick = world.tick();
                if (tick == from - 1 && staff == null) {
                    staff = new Capture(true);
                    hub.join(Subs.of(staff.client), "staff", WorldHub.FIRST);
                    for (int i = 0; i < anonymous; i++) {
                        Capture c = new Capture(i < 2);
                        hub.join(Subs.of(c.client), null, WorldHub.FIRST);
                        anon.add(c);
                    }
                }
                long e0 = hub.encodeNanos.sum();
                long d0 = hub.deflateNanos.sum();
                hub.publish(world, change);
                long t2 = System.nanoTime();
                long e1 = hub.encodeNanos.sum();
                long d1 = hub.deflateNanos.sum();
                byte[] b = binary.frame(frame);
                long t3 = System.nanoTime();
                shadow.apply(feedDecoder.decode(b), 0);
                long t4 = System.nanoTime();
                if (tick >= from && tick < to) {
                    ticks++;
                    decodeNs += t1 - t0;
                    binaryNs += t4 - t3;
                    binaryBytes += b.length + 2;
                    int[] z = feedDecoder.sizes();
                    for (int i = 0; i < 3; i++) {
                        binaryParts[i] += z[i + 1];
                    }
                    binaryParts[3] += z[4];
                    binaryParts[4] += z[0];
                    publishNs += t2 - t1;
                    encodeNs += e1 - e0;
                    deflateNs += d1 - d0;
                    feedTotal += line.length() + 1;
                    split(frame.path("d"), feedBytes);
                }
                if (tick >= to - 1 && staff != null) {
                    break;
                }
            }
        }
        if (staff == null) {
            throw new IllegalStateException("the recording does not reach tick " + from);
        }
        List<Capture> all = new ArrayList<>(anon);
        all.add(staff);
        for (Capture c : all) {
            c.drain();
        }
        for (String cls : FeedWorld.CLASSES) {
            for (long key : world.keys(cls)) {
                if (!java.util.Objects.equals(cut(world.row(cls, key)), cut(shadow.row(cls, key)))) {
                    throw new IllegalStateException(cls + " " + key + ": " + world.row(cls, key)
                            + " but the binary feed's " + shadow.row(cls, key));
                }
            }
            if (world.count(cls) != shadow.count(cls)) {
                throw new IllegalStateException(cls + ": the binary feed's world holds another count");
            }
        }
        if (out == null) {
            return;
        }
        out.append(String.format(
                "%n%d anonymous viewer(s) and one staff, tick frames deflated %s: hub %.1f µs a tick (frames written"
                        + " %.1f µs, deflated %.1f µs), feed decoded and applied %.1f µs a tick%n",
                anonymous,
                deflate ? "on" : "off",
                publishNs / 1e3 / ticks,
                encodeNs / 1e3 / ticks,
                deflateNs / 1e3 / ticks,
                decodeNs / 1e3 / ticks));
        if (anonymous > 1) {
            return;
        }
        if (dump != null) {
            anon.getFirst().dump(Path.of(dump, "anonymous-" + (deflate ? "on" : "off") + ".frames"));
            staff.dump(Path.of(dump, "staff-" + (deflate ? "on" : "off") + ".frames"));
        }
        out.append(String.format("feed: %.0f B a tick%s%n", (double) feedTotal / ticks, parts(feedBytes, ticks)));
        out.append(String.format(
                "binary feed: %.0f B a tick%s, decoded and applied %.1f µs a tick%n",
                (double) binaryBytes / ticks, parts(binaryParts, ticks), binaryNs / 1e3 / ticks));
        for (Capture c : List.of(anon.getFirst(), staff)) {
            String who = c == staff ? "staff" : "anonymous";
            out.append(String.format(
                    "%s viewer: seed %d B (%d B before the service deflated it; deflate %d B), then %.0f B a tick%s;"
                            + " %s frames%s%n",
                    who,
                    c.seedBytes,
                    c.seedRaw,
                    c.seedDeflated,
                    (double) c.deltaBytes / ticks,
                    parts(c.parts, ticks),
                    c.kind,
                    c.raw == 0
                            ? ""
                            : String.format(
                                    ", %.0f B a tick before the service deflated them (the parts are of those)",
                                    (double) c.raw / ticks)));
            out.append(String.format(
                    "  permessage-deflate, one context a socket: %.0f B a tick (%.0f%%), %.1f µs a tick to deflate;"
                            + " one a message: %.0f B a tick, %.1f µs%n",
                    (double) c.deflated / ticks,
                    100.0 * c.deflated / c.deltaBytes,
                    c.deflateNs / 1e3 / ticks,
                    (double) c.deflatedAlone / ticks,
                    c.deflateAloneNs / 1e3 / ticks));
        }
    }

    private static @Nullable List<@Nullable Object> cut(@Nullable List<@Nullable Object> row) {
        if (row == null) {
            return null;
        }
        int last = row.size() - 1;
        while (last > 0 && row.get(last) == null) {
            last--;
        }
        return row.subList(0, last + 1);
    }

    /** A JSON feed's frames as the binary feed sends them. */
    static final class BinaryFeed {
        private final Map<String, Map<Long, List<@Nullable Object>>> rows = new LinkedHashMap<>();
        private final Map<String, WorldWire.Keys> held = new LinkedHashMap<>();

        BinaryFeed() {
            for (String cls : FeedWorld.CLASSES) {
                rows.put(cls, new LinkedHashMap<>());
                held.put(cls, WorldWire.Keys.EMPTY);
            }
        }

        byte[] frame(JsonNode json) {
            WorldWire.Frame f = FeedWorld.parse(json);
            if (f instanceof WorldWire.Hello h) {
                return WorldWire.hello(h.world(), h.realm(), h.name(), h.interval());
            }
            WorldWire.Tick t = (WorldWire.Tick) f;
            Map<String, WorldWire.Changes> changes = new LinkedHashMap<>();
            for (String cls : FeedWorld.CLASSES) {
                Map<Long, List<@Nullable Object>> pool = rows.get(cls);
                WorldWire.ClassDelta d = t.classes().get(cls);
                if (t.full()) {
                    pool.clear();
                    held.put(cls, WorldWire.Keys.EMPTY);
                }
                WorldWire.Changes c = new WorldWire.Changes(held.get(cls));
                for (long k : d.r()) {
                    pool.remove(k);
                    c.gone(k);
                }
                for (List<@Nullable Object> row : d.u()) {
                    pool.put((Long) row.getFirst(), row);
                    c.full((Long) row.getFirst(), row);
                }
                for (List<@Nullable Object> patch : d.p()) {
                    long key = (Long) patch.getFirst();
                    List<@Nullable Object> was = pool.get(key);
                    List<@Nullable Object> now = new ArrayList<>(was);
                    for (int i = 1; i + 1 < patch.size(); i += 2) {
                        int col = ((Long) patch.get(i)).intValue();
                        while (now.size() <= col) {
                            now.add(null);
                        }
                        now.set(col, patch.get(i + 1));
                    }
                    pool.put(key, now);
                    c.patch(key, was, now);
                }
                changes.put(cls, c);
                held.put(cls, c.after());
            }
            Map<Long, List<@Nullable Object>> players = rows.get("players");
            return WorldWire.tick(t.tick(), t.full(), changes, t.chat(), players::get);
        }
    }

    private static String parts(long[] bytes, long ticks) {
        StringBuilder s = new StringBuilder(" (");
        for (int i = 0; i < PARTS.size(); i++) {
            s.append(i == 0 ? "" : ", ").append(PARTS.get(i)).append(' ').append(Math.round((double) bytes[i] / ticks));
        }
        return s.append(')').toString();
    }

    /** Adds the bytes of each class of a JSON world delta, and of the rest, to {@code into}. */
    static void split(JsonNode d, long[] into) {
        long whole = MAPPER.writeValueAsString(d).length();
        long counted = 0;
        for (int i = 0; i < 4; i++) {
            JsonNode part = d.get(PARTS.get(i));
            if (part != null) {
                int n = MAPPER.writeValueAsString(part).length() + PARTS.get(i).length() + 4;
                into[i] += n;
                counted += n;
            }
        }
        into[4] += whole - counted;
    }

    private static BufferedReader open(Path p) throws IOException {
        InputStream in = Files.newInputStream(p);
        if (p.toString().endsWith(".gz")) {
            in = new GZIPInputStream(in, 1 << 16);
        }
        return new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8), 1 << 16);
    }

    /** A viewer's socket that counts what it is sent, and deflates it when {@code deflate}. */
    private static final class Capture implements WebSocketSession {
        final StreamClient client;
        final boolean deflate;
        final AtomicLong received = new AtomicLong();
        final Deflater socket = new Deflater(Deflater.DEFAULT_COMPRESSION, true);
        final Deflater alone = new Deflater(Deflater.DEFAULT_COMPRESSION, true);
        final byte[] buf = new byte[1 << 20];
        final long[] parts = new long[PARTS.size()];
        final WorldWire.Decoder decoder = new WorldWire.Decoder();
        int[] sizes = new int[5];
        volatile boolean open = true;
        boolean seeded;
        String kind = "?";
        long seedBytes;
        /** The seed's bytes before the service deflated it. */
        long seedRaw;

        long seedDeflated;
        long deltaBytes;
        /** The binary frames' bytes before they were deflated. */
        long raw;
        /** Every binary frame sent, as sent. */
        final java.io.ByteArrayOutputStream frames = new java.io.ByteArrayOutputStream();

        long deflated;
        long deflatedAlone;
        long deflateNs;
        long deflateAloneNs;

        Capture(boolean deflate) {
            this.deflate = deflate;
            this.client = new StreamClient(this, false, "peer");
        }

        void dump(Path file) throws IOException {
            Files.createDirectories(file.getParent());
            Files.write(file, frames.toByteArray());
        }

        void drain() throws InterruptedException {
            long was = -1;
            while (received.get() != was) {
                was = received.get();
                Thread.sleep(300);
            }
        }

        @Override
        public void sendMessage(WebSocketMessage<?> message) {
            byte[] payload;
            JsonNode d = null;
            boolean world;
            if (message instanceof TextMessage t) {
                payload = t.getPayload().getBytes(StandardCharsets.UTF_8);
                JsonNode n = MAPPER.readTree(t.getPayload());
                world = n.path("e").asString("").equals("world")
                        || n.path("e").asString("").equals("chat");
                d = n.path("e").asString("").equals("world") ? n.path("d") : null;
                kind = "text";
            } else {
                payload = ((BinaryMessage) message).getPayload().array();
                if (payload[0] == WorldWire.HELLO) {
                    decoder.decode(payload);
                    received.incrementAndGet();
                    return;
                }
                world = true;
                frames.write(payload.length >>> 24);
                frames.write(payload.length >>> 16);
                frames.write(payload.length >>> 8);
                frames.write(payload.length);
                frames.writeBytes(payload);
                kind = "binary";
                decoder.decode(payload);
                sizes = decoder.sizes();
                if (seeded) {
                    raw += java.util.Arrays.stream(sizes).sum();
                }
            }
            received.incrementAndGet();
            if (!world) {
                return;
            }
            if (!seeded) {
                seeded = true;
                seedBytes = payload.length;
                seedRaw = java.util.Arrays.stream(sizes).sum();
                if (deflate) {
                    seedDeflated = deflate(socket, payload);
                }
                return;
            }
            deltaBytes += payload.length;
            if (d != null) {
                split(d, parts);
            } else if (message instanceof TextMessage) {
                parts[3] += payload.length;
            } else {
                for (int i = 0; i < 3; i++) {
                    parts[i] += sizes[i + 1];
                }
                parts[3] += sizes[4];
                parts[4] += sizes[0];
            }
            if (deflate) {
                long t0 = System.nanoTime();
                deflated += deflate(socket, payload);
                long t1 = System.nanoTime();
                alone.reset();
                deflatedAlone += deflate(alone, payload);
                long t2 = System.nanoTime();
                deflateNs += t1 - t0;
                deflateAloneNs += t2 - t1;
            }
        }

        /** The message as permessage-deflate sends it: a sync flush, its last four bytes cut. */
        private int deflate(Deflater d, byte[] in) {
            d.setInput(in);
            int n = 0;
            int got;
            do {
                got = d.deflate(buf, 0, buf.length, Deflater.SYNC_FLUSH);
                n += got;
            } while (got == buf.length);
            return n - 4;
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
            return new LinkedHashMap<>();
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
            return 1 << 24;
        }

        @Override
        public void setBinaryMessageSizeLimit(int limit) {}

        @Override
        public int getBinaryMessageSizeLimit() {
            return 1 << 24;
        }

        @Override
        public List<WebSocketExtension> getExtensions() {
            return List.of();
        }

        @Override
        public boolean isOpen() {
            return open;
        }

        @Override
        public void close() {
            open = false;
        }

        @Override
        public void close(CloseStatus status) {
            open = false;
        }
    }
}
