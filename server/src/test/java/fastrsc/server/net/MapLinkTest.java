package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.map.FeedWorld;
import fastrsc.map.MapToken;
import fastrsc.server.social.MapSession;
import java.io.IOException;
import java.io.InputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.URI;
import java.net.http.HttpClient;
import java.nio.channels.SocketChannel;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.concurrent.TimeUnit;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * Map links on a JVM's WebSocket endpoint (docs/2026-11-24-world-map.md §7.1), over a real socket: a page signed in by a
 * map token is welcomed, watches a world and is sent its frames as its audience; a token that does not hold is refused;
 * a map link never opens a channel, and a bot link never takes a map token; the page's frames are held to their
 * limits. A deliberate deviation (design §2, D-map-link).
 */
class MapLinkTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final byte[] KEY = "k".repeat(32).getBytes(StandardCharsets.US_ASCII);
    private static final String HELLO = "{\"e\":\"hello\",\"d\":{\"world\":%d,\"realm\":\"radium\",\"name\":\"W%d\",\"interval\":1,"
            + "\"columns\":" + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}";

    private MapEndpoint endpoint;
    private FeedWorld one;
    private final List<TestMapLink> open = new ArrayList<>();
    private final HttpClient http = HttpClient.newHttpClient();

    @BeforeEach
    void up() throws Exception {
        endpoint = new MapEndpoint("radium", "radium-1", id -> id == 7 ? KEY : null, line -> {});
        one = endpoint.world(1);
        FeedWorld two = endpoint.world(2);
        endpoint.publish(one, MAPPER.readTree(String.format(HELLO, 1, 1)));
        endpoint.publish(two, MAPPER.readTree(String.format(HELLO, 2, 2)));
        endpoint.publish(one, MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,\"players\":{\"u\":["
                + "[1,0,120,650,\"Alpha\",2,null,10,10,3,\"look\"],[2,0,122,650,\"Bravo\",2,null,10,10,3,\"look\"]]},"
                + "\"npcs\":{\"u\":[]},\"ground\":{\"u\":[]}}}"));
    }

    @AfterEach
    void down() {
        open.forEach(TestMapLink::close);
        endpoint.close();
    }

    private static MapToken token(MapToken.Audience a, @Nullable String login, List<String> characters, List<String> follows,
            long expires) {
        return new MapToken("radium", a, login, characters, a == MapToken.Audience.STAFF ? 1 : -1, false, false, false, follows,
                null, 0, expires);
    }

    private static String signed(MapToken t) {
        return MapToken.sign(t, 7, KEY, MAPPER);
    }

    private static String publicToken() {
        return signed(token(MapToken.Audience.PUBLIC, null, List.of(), List.of(), now() + MapToken.LIFETIME_S));
    }

    private static long now() {
        return System.currentTimeMillis() / 1000;
    }

    private TestMapLink page(String subprotocol, @Nullable String client) throws Exception {
        TestMapLink p = new TestMapLink(http, URI.create("ws://127.0.0.1:" + endpoint.port() + "/ws/radium-1"), subprotocol,
                client == null ? null : CLIENT_HEADER, client);
        open.add(p);
        return p;
    }

    private TestMapLink page() throws Exception {
        return page(TestMapLink.SUBPROTOCOL, null);
    }

    /** The header a trusted proxy names a link's client in, in {@link #aHostsLinksAreCapped}. */
    private static final String CLIENT_HEADER = "x-test-client";

    @Test
    void aPublicLinkIsWelcomedAndSentTheWorldItWatches() throws Exception {
        TestMapLink p = page();
        p.hello(publicToken());
        BotWire.Frame w = p.next();
        assertEquals(BotWire.WELCOME, w.type());
        BotWire.In in = new BotWire.In(w.payload());
        assertEquals(MapLink.PROTOCOL, in.uv());
        assertEquals("radium", in.str(64));
        assertEquals(2, in.uv(), "the JVM's worlds");
        assertEquals(1, in.uv());
        assertEquals(2, in.uv());
        in.uv();
        assertEquals(MapToken.LIFETIME_S / 2, in.uv(), "the token renewed before half its lifetime is gone");

        p.control(MapLink.WATCH, new BotWire.Out(4).uv(1));
        byte[] hello = p.frame();
        WorldWire.Decoder d = new WorldWire.Decoder();
        assertEquals(new WorldWire.Hello(1, "radium", "W1", 1), d.decode(hello, 1, hello.length - 1),
                "a world's frames start with its hello");
        byte[] seed = p.frame();
        d.decode(seed, 1, seed.length - 1);
        assertEquals(2, d.rows("players").size(), "the seed: the world's players as the public is sent them");
        assertTrue(d.rows("players").values().stream().noneMatch(r -> r.contains("Alpha")), "no names to the public");

        endpoint.publish(one, MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":2,\"players\":{\"p\":[[1,2,121]]}}}"));
        byte[] tick = p.frame();
        d.decode(tick, 1, tick.length - 1);

        p.control(MapLink.WATCH, new BotWire.Out(4).uv(2));
        byte[] other = p.frame();
        assertEquals(new WorldWire.Hello(2, "radium", "W2", 1), new WorldWire.Decoder().decode(other, 1, other.length - 1),
                "another world of the JVM on the same link");
    }

    @Test
    void aTokenThatDoesNotHoldIsRefused() throws Exception {
        List<String> tokens = List.of(
                "not a token",
                MapToken.sign(token(MapToken.Audience.PUBLIC, null, List.of(), List.of(), now() + 60), 7,
                        "x".repeat(32).getBytes(StandardCharsets.US_ASCII), MAPPER),
                MapToken.sign(token(MapToken.Audience.PUBLIC, null, List.of(), List.of(), now() + 60), 8, KEY, MAPPER),
                signed(token(MapToken.Audience.PUBLIC, null, List.of(), List.of(), now() - 1)),
                MapToken.sign(new MapToken("kimchi", MapToken.Audience.PUBLIC, null, List.of(), -1, false, false, false,
                        List.of(), null, 0, now() + 60), 7, KEY, MAPPER),
                signed(token(MapToken.Audience.PUBLIC, null, List.of(), List.of(), now() + MapToken.LIFETIME_S + MapToken.SKEW_S + 5)));
        for (String t : tokens) {
            TestMapLink p = page();
            p.hello(t);
            assertEquals(BotWire.SESSION_REJECTED, p.error(), t);
        }
    }

    @Test
    void aLinkWhoseTokenLapsesEnds() throws Exception {
        TestMapLink p = page();
        p.hello(signed(token(MapToken.Audience.PUBLIC, null, List.of(), List.of(), now() + 2)));
        assertEquals(BotWire.WELCOME, p.next().type());
        assertEquals(BotWire.SESSION_REJECTED, p.error(), "no TOKEN came before it lapsed");
    }

    @Test
    void aRenewedTokenKeepsTheLinkAnotherLoginsEndsIt() throws Exception {
        TestMapLink p = page();
        p.hello(signed(token(MapToken.Audience.OWNER, "wren", List.of("Alpha"), List.of(), now() + 60)));
        assertEquals(BotWire.WELCOME, p.next().type());
        p.control(MapLink.TOKEN, new BotWire.Out(512).str(signed(token(MapToken.Audience.OWNER, "wren", List.of("Alpha"),
                List.of(), now() + 120))));
        p.control(MapLink.WATCH, new BotWire.Out(4).uv(1));
        assertEquals(1, p.event("own").path("world").asInt(), "the link goes on");
        p.control(MapLink.TOKEN, new BotWire.Out(512).str(signed(token(MapToken.Audience.OWNER, "kite", List.of("Bravo"),
                List.of(), now() + 120))));
        assertEquals(BotWire.SESSION_REJECTED, p.error());
    }

    @Test
    void anOwnerIsToldWhereItsCharactersAre() throws Exception {
        TestMapLink p = page();
        p.hello(signed(token(MapToken.Audience.OWNER, "wren", List.of("Alpha"), List.of(), now() + 60)));
        p.control(MapLink.WATCH, new BotWire.Out(4).uv(1));
        JsonNode own = p.event("own");
        assertEquals(1, own.path("world").asInt());
        assertEquals("Alpha", own.path("characters").get(0).path("name").asString());
        assertEquals(1, own.path("characters").size(), "its own alone");
    }

    @Test
    void aStaffPageFollowsOnlyWhatItsTokenNames() throws Exception {
        TestMapLink p = page();
        p.hello(signed(token(MapToken.Audience.STAFF, "kestrel", List.of(), List.of("Bravo"), now() + 60)));
        p.control(MapLink.WATCH, new BotWire.Out(4).uv(1));
        p.control(MapLink.MSG, new BotWire.Out(64).raw("{\"op\":\"follow\",\"name\":\"Alpha\"}".getBytes(StandardCharsets.UTF_8), 0,
                30));
        JsonNode denied = p.event("character");
        assertEquals("Alpha", denied.path("name").asString());
        assertTrue(denied.path("denied").asBoolean());
        p.control(MapLink.MSG, new BotWire.Out(64).raw("{\"op\":\"follow\",\"name\":\"Bravo\"}".getBytes(StandardCharsets.UTF_8), 0,
                30));
        JsonNode followed = p.event("character");
        assertEquals("Bravo", followed.path("name").asString());
        assertFalse(followed.path("denied").asBoolean(), followed.toString());
    }

    /** A token that lapses as late as the world allows (§7.2) is taken. */
    @Test
    void aTokenLapsingWithinTheBoundIsTaken() throws Exception {
        TestMapLink p = page();
        p.hello(signed(token(MapToken.Audience.PUBLIC, null, List.of(), List.of(), now() + MapToken.LIFETIME_S + MapToken.SKEW_S - 2)));
        assertEquals(BotWire.WELCOME, p.next().type());
    }

    private static String sessionToken(String session, long checkedMs) {
        return signed(new MapToken("radium", MapToken.Audience.OWNER, "wren", List.of("Alpha"), -1, false, false, false,
                List.of(), session, checkedMs, now() + 60));
    }

    /**
     * A website session's news ends the links its tokens signed in at once, and refuses its tokens from then: a changed
     * session's answered before the change, an ended session's all; another session's links go on.
     * A deliberate deviation (design §2, D-map-link).
     */
    @Test
    void aSessionsNewsEndsItsLinksAndRefusesItsTokens() throws Exception {
        long at = System.currentTimeMillis();
        TestMapLink p = page();
        p.hello(sessionToken("s-one", at));
        assertEquals(BotWire.WELCOME, p.next().type());
        TestMapLink other = page();
        other.hello(sessionToken("s-two", at));
        assertEquals(BotWire.WELCOME, other.next().type());

        endpoint.maps().session(new MapSession("s-one", false, at + 10_000));
        assertEquals(BotWire.SESSION_REJECTED, p.error(), "a changed session's link ends");
        TestMapLink stale = page();
        stale.hello(sessionToken("s-one", at));
        assertEquals(BotWire.SESSION_REJECTED, stale.error(), "a token answered for before the change");
        TestMapLink fresh = page();
        fresh.hello(sessionToken("s-one", at + 10_000));
        assertEquals(BotWire.WELCOME, fresh.next().type(), "one answered for since");

        endpoint.maps().session(new MapSession("s-one", true, at + 20_000));
        assertEquals(BotWire.SESSION_REJECTED, fresh.error(), "an ended session's link ends");
        TestMapLink after = page();
        after.hello(sessionToken("s-one", at + 30_000));
        assertEquals(BotWire.SESSION_REJECTED, after.error(), "an ended session's tokens are all refused");

        other.control(MapLink.WATCH, new BotWire.Out(4).uv(1));
        byte[] hello = other.frame();
        assertEquals(new WorldWire.Hello(1, "radium", "W1", 1), new WorldWire.Decoder().decode(hello, 1, hello.length - 1),
                "another session's link goes on");
    }

    /**
     * A staff page follows a character without a WATCH: it is sent the character's record and no world's frames, until it
     * watches one, the follow kept.
     * A deliberate deviation (design §2, D-map-link).
     */
    @Test
    void aStaffPageFollowsWithoutWatchingAWorld() throws Exception {
        TestMapLink p = page();
        p.hello(signed(token(MapToken.Audience.STAFF, "kestrel", List.of(), List.of("Bravo"), now() + 60)));
        assertEquals(BotWire.WELCOME, p.next().type());
        p.msg("{\"op\":\"follow\",\"name\":\"Bravo\"}");
        JsonNode followed = null;
        while (followed == null) {
            byte[] m = p.map();
            assertEquals(MapLink.MAP_EVENT, m[0], "no world's frames before a WATCH");
            JsonNode e = MAPPER.readTree(new String(m, 1, m.length - 1, StandardCharsets.UTF_8));
            if (e.path("e").asString().equals("character")) {
                followed = e.get("d");
            }
        }
        assertEquals("Bravo", followed.path("name").asString());
        assertFalse(followed.path("denied").asBoolean(), followed.toString());
        p.msg("{\"op\":\"peek\",\"key\":1}");
        assertEquals(BotWire.PROTOCOL_ERROR, p.error(), "no other MSG before a WATCH");

        TestMapLink q = page();
        q.hello(signed(token(MapToken.Audience.STAFF, "kestrel", List.of(), List.of("Bravo"), now() + 60)));
        assertEquals(BotWire.WELCOME, q.next().type());
        q.msg("{\"op\":\"follow\",\"name\":\"Bravo\"}");
        assertEquals("Bravo", q.event("character").path("name").asString());
        q.control(MapLink.WATCH, new BotWire.Out(4).uv(1));
        byte[] hello = q.frame();
        assertEquals(new WorldWire.Hello(1, "radium", "W1", 1), new WorldWire.Decoder().decode(hello, 1, hello.length - 1));
        assertEquals("Bravo", q.event("character").path("name").asString(), "the follow kept as it watches a world");
    }

    /**
     * A staff member's page watches the bots of the staff member's own characters, as an owner's does, with no follow
     * named; another character's bot, one its token neither names as its own nor may follow, is denied.
     * A deliberate deviation (design §2, D-hosted-engine).
     */
    @Test
    void aStaffMembersPageWatchesItsOwnCharactersBots() throws Exception {
        BotWatch watch = new BotWatch(line -> {});
        endpoint.maps().bots(watch);
        TestMapLink p = page();
        p.hello(signed(token(MapToken.Audience.STAFF, "kestrel", List.of("Alpha"), List.of(), now() + 60)));
        assertEquals(BotWire.WELCOME, p.next().type());
        p.msg("{\"op\":\"bot\",\"name\":\"Alpha\"}");
        JsonNode own = p.event("character");
        assertEquals("Alpha", own.path("name").asString());
        assertFalse(own.path("denied").asBoolean(), own.toString());
        String alpha = BotWatch.fold("Alpha");
        assertTrue(watch.watched(alpha));
        watch.post(List.of(new BotWatch.Part(alpha, 1, 42, true, EngineFrames.STATE_RUNNING, "", EngineFrames.TURN_RAN, 1_234,
                180_000, List.of(), null)));
        JsonNode part = p.event("bot");
        assertEquals(42, part.path("tick").asInt(), part.toString());
        assertEquals("running", part.path("state").asString());
        assertEquals("ran", part.path("cpu").path("turn").asString());
        assertEquals(1_234, part.path("cpu").path("taken").asLong());
        assertEquals(180_000, part.path("cpu").path("bucket").asLong());

        TestMapLink q = page();
        q.hello(signed(token(MapToken.Audience.STAFF, "kestrel", List.of("Alpha"), List.of(), now() + 60)));
        assertEquals(BotWire.WELCOME, q.next().type());
        q.msg("{\"op\":\"bot\",\"name\":\"Bravo\"}");
        assertTrue(q.event("character").path("denied").asBoolean(), "another's bot, not followed, is denied");
    }

    /**
     * An owner's page watches its login's hosted bots ({@code hosted}): what the owners' watch gives for the token's
     * characters comes to it as {@code hosted} events, the first at once and each after as it is given, until the link
     * goes. A public page watches none.
     * A deliberate deviation (design §2, D-hosted-engine).
     */
    @Test
    void anOwnersPageIsSentItsLoginsHostedBotsAsTheyChange() throws Exception {
        List<List<String>> asked = new java.util.concurrent.CopyOnWriteArrayList<>();
        java.util.concurrent.atomic.AtomicReference<java.util.function.Consumer<Object>> to = new java.util.concurrent.atomic.AtomicReference<>();
        java.util.concurrent.CountDownLatch stopped = new java.util.concurrent.CountDownLatch(1);
        endpoint.maps().owners(() -> (characters, sink) -> {
            asked.add(characters);
            to.set(sink);
            sink.accept(java.util.Map.of("bots", List.of(java.util.Map.of("character", "Alpha", "state", "starting")), "running", 1));
            return stopped::countDown;
        });
        TestMapLink p = page();
        p.hello(signed(token(MapToken.Audience.OWNER, "wren", List.of("Alpha"), List.of(), now() + 60)));
        assertEquals(BotWire.WELCOME, p.next().type());
        p.msg("{\"op\":\"hosted\"}");
        JsonNode first = p.event("hosted");
        assertEquals("starting", first.path("bots").path(0).path("state").asString(), first.toString());
        assertEquals(List.of(List.of("Alpha")), asked, "the token's characters");
        to.get().accept(java.util.Map.of("bots", List.of(java.util.Map.of("character", "Alpha", "state", "running")), "running", 1));
        assertEquals("running", p.event("hosted").path("bots").path(0).path("state").asString());
        p.close();
        assertTrue(stopped.await(10, java.util.concurrent.TimeUnit.SECONDS), "the watch stopped with the link");

        TestMapLink q = page();
        q.hello(publicToken());
        assertEquals(BotWire.WELCOME, q.next().type());
        q.msg("{\"op\":\"hosted\"}");
        q.msg("{\"op\":\"bot\",\"name\":\"Alpha\"}");
        q.event("character");
        assertEquals(1, asked.size(), "a public page watches no one's bots");
    }

    /**
     * A page's link over a raw socket that reads only when the test does, its receive buffer small: signed in and
     * watching world 1. Its stream is the WebSocket messages' payloads.
     */
    private InputStream rawPage(SocketChannel ch) throws Exception {
        ch.setOption(java.net.StandardSocketOptions.SO_RCVBUF, 16 * 1024);
        ch.connect(new InetSocketAddress(InetAddress.getLoopbackAddress(), endpoint.port()));
        java.io.OutputStream out = ch.socket().getOutputStream();
        InputStream in = ch.socket().getInputStream();
        out.write(("GET /ws/radium-1 HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                + "Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n"
                + "Sec-WebSocket-Protocol: fastrsc-map.1\r\n\r\n").getBytes(StandardCharsets.US_ASCII));
        StringBuilder head = new StringBuilder();
        while (!head.toString().endsWith("\r\n\r\n")) {
            head.append((char) in.read());
        }
        assertTrue(head.toString().startsWith("HTTP/1.1 101"), head.toString());
        BotWire.Out hello = new BotWire.Out(512).raw(BotWire.PREAMBLE, 0, BotWire.PREAMBLE.length).frame(
                BotWire.control(BotWire.HELLO), new BotWire.Out(512).str("test").str(publicToken()).uv(0));
        out.write(masked(hello));
        out.write(masked(new BotWire.Out(16).frame(BotWire.control(MapLink.WATCH), new BotWire.Out(4).uv(1))));
        return new InputStream() {
            int left;

            @Override
            public int read() throws IOException {
                byte[] one = new byte[1];
                return read(one, 0, 1) < 0 ? -1 : one[0] & 0xFF;
            }

            @Override
            public int read(byte[] b, int off, int len) throws IOException {
                while (left == 0) {
                    int b0 = in.read();
                    if (b0 < 0) {
                        return -1;
                    }
                    int n = in.read() & 0x7F;
                    if (n == 126) {
                        n = in.read() << 8 | in.read();
                    } else if (n == 127) {
                        long l = 0;
                        for (int i = 0; i < 8; i++) {
                            l = l << 8 | in.read();
                        }
                        n = (int) l;
                    }
                    left = n;
                }
                int r = in.read(b, off, Math.min(len, left));
                if (r > 0) {
                    left -= r;
                }
                return r;
            }
        };
    }

    /** {@code f} as one masked binary WebSocket message. */
    private static byte[] masked(BotWire.Out f) {
        java.io.ByteArrayOutputStream m = new java.io.ByteArrayOutputStream(f.size() + 8);
        m.write(0x82);
        if (f.size() < 126) {
            m.write(0x80 | f.size());
        } else {
            m.write(0x80 | 126);
            m.write(f.size() >> 8);
            m.write(f.size());
        }
        byte[] mask = {1, 2, 3, 4};
        m.writeBytes(mask);
        for (int i = 0; i < f.size(); i++) {
            m.write(f.array()[i] ^ mask[i & 3]);
        }
        return m.toByteArray();
    }

    /**
     * A page that stops reading has its link's queue run past {@link MapLink#QUEUE_BYTES}, its socket's buffers full:
     * what waits is dropped, and once the page reads again the link is seeded afresh, its world's hello and seed, and
     * goes on with the world's ticks.
     */
    @Test
    void anOverflowedQueueIsDroppedAndTheLinkSeededAfresh() throws Exception {
        try (SocketChannel ch = SocketChannel.open()) {
            InputStream page = rawPage(ch);
            WorldWire.Decoder d = new WorldWire.Decoder();
            assertEquals(new WorldWire.Hello(1, "radium", "W1", 1), decode(d, worldFrame(page)));
            decode(d, worldFrame(page));
            assertEquals(2, d.rows("players").size(), "seeded");

            MapLink link = endpoint.maps().up().iterator().next();
            byte[] junk = new byte[600 * 1024];
            java.util.Arrays.fill(junk, (byte) 'x');
            int offered = 40;
            for (int i = 0; i < offered; i++) {
                link.frame(junk);
            }
            endpoint.publish(one, MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":2,\"players\":{\"p\":[[1,2,121]]}}}"));

            byte[] f = worldFrame(page);
            int passed = 0;
            while (f.length == junk.length + 1) {
                passed++;
                f = worldFrame(page);
            }
            assertTrue(passed < offered, "the frames past the bound dropped: all " + passed + " came");
            WorldWire.Decoder again = new WorldWire.Decoder();
            assertEquals(new WorldWire.Hello(1, "radium", "W1", 1), decode(again, f), "seeded afresh: the hello");
            decode(again, worldFrame(page));
            assertEquals(2, again.rows("players").size(), "and the world's seed");
            endpoint.publish(one, MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":3,\"players\":{\"p\":[[1,3,121]]}}}"));
            decode(again, worldFrame(page));
        }
    }

    /** The next MAP frame of kind 0 read off {@code page}, its kind first. */
    private static byte[] worldFrame(InputStream page) throws IOException {
        while (true) {
            BotWire.Frame f = BotWire.read(page, 16 << 20);
            assertNotNull(f, "a frame");
            assertFalse(f.type() == BotWire.ERROR, () -> "an ERROR: " + TestMapLink.error(f));
            if (f.type() == MapLink.MAP && f.payload()[0] == MapLink.MAP_FRAME) {
                return f.payload();
            }
        }
    }

    private static WorldWire.Frame decode(WorldWire.Decoder d, byte[] frame) {
        return d.decode(frame, 1, frame.length - 1);
    }

    /** OPEN, DATA and BATCH are never taken: a map link is never a game session. */
    @Test
    void aMapLinkNeverOpensAChannel() throws Exception {
        for (int type : new int[] {BotWire.OPEN, BotWire.BATCH, BotWire.CLOSE}) {
            TestMapLink p = page();
            p.hello(publicToken());
            assertEquals(BotWire.WELCOME, p.next().type());
            p.control(type, new BotWire.Out(16).uv(1).str("Alpha"));
            assertEquals(BotWire.PROTOCOL_ERROR, p.error(), "control " + type);
        }
        TestMapLink p = page();
        p.hello(publicToken());
        assertEquals(BotWire.WELCOME, p.next().type());
        BotWire.Out data = new BotWire.Out(16).frame(2, new BotWire.Out(4).u8(0));
        p.send(java.util.Arrays.copyOf(data.array(), data.size()));
        assertEquals(BotWire.PROTOCOL_ERROR, p.error(), "DATA");
    }

    /** A bot link takes no map token: its HELLO's session is a session token, which a map token never is. */
    @Test
    void aBotLinkTakesNoMapToken() throws Exception {
        TestMapLink p = page("fastrsc-bot.1", null);
        p.hello(publicToken());
        BotWire.Frame f = p.next();
        assertEquals(BotWire.ERROR, f.type(), "refused before any WELCOME");
    }

    @Test
    void aPagesFramesAreHeldToTheirLimits() throws Exception {
        TestMapLink p = page();
        p.hello(publicToken());
        assertEquals(BotWire.WELCOME, p.next().type());
        p.control(MapLink.MSG, new BotWire.Out(32).raw("{\"op\":\"peek\",\"key\":1}".getBytes(StandardCharsets.UTF_8), 0, 21));
        assertEquals(BotWire.PROTOCOL_ERROR, p.error(), "MSG before WATCH");

        TestMapLink q = page();
        q.hello(publicToken());
        assertEquals(BotWire.WELCOME, q.next().type());
        q.control(MapLink.WATCH, new BotWire.Out(4).uv(9));
        assertEquals(BotWire.PROTOCOL_ERROR, q.error(), "a world the JVM has not");

        TestMapLink r = page();
        r.hello(publicToken());
        assertEquals(BotWire.WELCOME, r.next().type());
        for (int i = 0; i < 2 * MapLink.CONTROL_BURST && !r.closed; i++) {
            try {
                r.control(MapLink.WATCH, new BotWire.Out(4).uv(1 + i % 2));
            } catch (java.util.concurrent.ExecutionException e) {
                break;
            }
        }
        assertEquals(BotWire.TOO_MANY, r.error(), "a flood of WATCHes");
    }

    /** An OWN frame: its slot, kind and payload. */
    private record Own(int slot, int kind, byte[] payload) {}

    /** The next OWN frame, the world's taps ticked as the game thread does until one comes. */
    private static Own own(TestMapLink p, fastrsc.server.feed.OwnTaps taps) throws Exception {
        long until = System.nanoTime() + 10_000_000_000L;
        while (System.nanoTime() < until) {
            taps.tick();
            BotWire.Frame f = p.frames.poll(20, TimeUnit.MILLISECONDS);
            if (f == null || f.type() != MapLink.OWN) {
                assertFalse(f != null && f.type() == BotWire.ERROR, "an ERROR");
                continue;
            }
            BotWire.In in = new BotWire.In(f.payload());
            int slot = (int) in.uv();
            int kind = in.u8();
            byte[] b = f.payload();
            return new Own(slot, kind, java.util.Arrays.copyOfRange(b, 2, b.length));
        }
        throw new AssertionError("no OWN frame came");
    }

    private static void interest(TestMapLink p, String... names) throws Exception {
        BotWire.Out o = new BotWire.Out(128).uv(names.length);
        for (String n : names) {
            o.str(n);
        }
        p.control(MapLink.INTEREST, o);
    }

    /**
     * An owner's INTEREST in its own character online in the world it watches is a stream in the name's slot: a seed, the
     * bytes its client is sent each tick, and an end when it no longer asks; a name the token does not name is none.
     */
    @Test
    void anOwnersInterestIsItsCharactersStream() throws Exception {
        fastrsc.server.model.GameWorld world = fastrsc.server.TestWorld.of("uranium.conf");
        fastrsc.server.model.player.Player alpha = fastrsc.server.TestWorld.player(world, "Alpha", 1, 120, 650);
        fastrsc.server.model.player.Player bravo = fastrsc.server.TestWorld.player(world, "Bravo", 2, 122, 650);
        java.util.Map<Long, fastrsc.server.model.player.Player> online = java.util.Map.of(alpha.usernameHash, alpha,
                bravo.usernameHash, bravo);
        world.onlinePlayer = online::get;
        List<fastrsc.server.model.player.Player> roster = List.of(alpha, bravo);
        try (fastrsc.server.feed.OwnTaps taps = new fastrsc.server.feed.OwnTaps(world, 1, () -> roster, q -> List.of(), line -> {})) {
            endpoint.tap(taps);
            TestMapLink p = page();
            p.hello(signed(token(MapToken.Audience.OWNER, "wren", List.of("Alpha"), List.of(), now() + 60)));
            p.control(MapLink.WATCH, new BotWire.Out(4).uv(1));
            interest(p, "Bravo", "alpha");
            Own seed = own(p, taps);
            assertEquals(1, seed.slot(), "Bravo is not the token's");
            assertEquals(fastrsc.server.feed.OwnTaps.SEED, seed.kind());
            assertTrue(java.util.Arrays.equals(fastrsc.server.view.ViewSeed.of(world, alpha, List.of()), seed.payload()));
            alpha.out.send(new fastrsc.server.protocol.Outbound.LogoutConfirm());
            byte[] sent = alpha.out.take();
            Own bytes = own(p, taps);
            assertEquals(fastrsc.server.feed.OwnTaps.BYTES, bytes.kind());
            assertTrue(java.util.Arrays.equals(sent, bytes.payload()), "what its client was sent");
            interest(p, "Bravo");
            Own end = own(p, taps);
            assertEquals(1, end.slot());
            assertEquals(fastrsc.server.feed.OwnTaps.ENDED, end.kind());
            assertEquals(0, taps.tapped());
            interest(p, "Alpha");
            assertEquals(fastrsc.server.feed.OwnTaps.SEED, own(p, taps).kind());
            p.control(MapLink.WATCH, new BotWire.Out(4).uv(2));
            Own other = own(p, taps);
            assertEquals(0, other.slot());
            assertEquals(fastrsc.server.feed.OwnTaps.ENDED, other.kind(), "a WATCH of another world ends it");
            for (int i = 0; i < 5 && taps.tapped() > 0; i++) {
                taps.tick();
                Thread.sleep(20);
            }
            assertEquals(0, taps.tapped(), "and untaps it");
        }
    }

    /**
     * A staff member's INTEREST in its own characters is their streams as an owner's is; one of another login's, which its
     * token does not name, is none.
     * A deliberate deviation (design §2, D-map-link).
     */
    @Test
    void aStaffMembersInterestIsItsOwnCharactersStream() throws Exception {
        fastrsc.server.model.GameWorld world = fastrsc.server.TestWorld.of("uranium.conf");
        fastrsc.server.model.player.Player alpha = fastrsc.server.TestWorld.player(world, "Alpha", 1, 120, 650);
        fastrsc.server.model.player.Player bravo = fastrsc.server.TestWorld.player(world, "Bravo", 2, 122, 650);
        java.util.Map<Long, fastrsc.server.model.player.Player> online = java.util.Map.of(alpha.usernameHash, alpha,
                bravo.usernameHash, bravo);
        world.onlinePlayer = online::get;
        List<fastrsc.server.model.player.Player> roster = List.of(alpha, bravo);
        try (fastrsc.server.feed.OwnTaps taps = new fastrsc.server.feed.OwnTaps(world, 1, () -> roster, q -> List.of(), line -> {})) {
            endpoint.tap(taps);
            TestMapLink p = page();
            p.hello(signed(token(MapToken.Audience.STAFF, "kestrel", List.of("Alpha"), List.of("Bravo"), now() + 60)));
            p.control(MapLink.WATCH, new BotWire.Out(4).uv(1));
            interest(p, "Bravo", "Alpha");
            Own seed = own(p, taps);
            assertEquals(1, seed.slot(), "Bravo, followed but not the staff member's own, is not streamed");
            assertEquals(fastrsc.server.feed.OwnTaps.SEED, seed.kind());
            assertTrue(java.util.Arrays.equals(fastrsc.server.view.ViewSeed.of(world, alpha, List.of()), seed.payload()));
            interest(p);
            assertEquals(fastrsc.server.feed.OwnTaps.ENDED, own(p, taps).kind());
        }
    }

    @Test
    void aHostsLinksAreCapped() throws Exception {
        endpoint.close();
        TrustedPeers proxy = new TrustedPeers() {
            @Override
            public boolean trusts(InetAddress peer) {
                return peer.isLoopbackAddress();
            }

            @Override
            public ProxyProtocol proxyProtocol() {
                return ProxyProtocol.OFF;
            }

            @Override
            public boolean publicOnly() {
                return false;
            }

            @Override
            public boolean admits(InetAddress client) {
                return true;
            }

            @Override
            public Resolved resolve(InetAddress peer, java.util.function.Function<String, String> header) {
                String client = header.apply(CLIENT_HEADER);
                return new Resolved.Client(client == null ? peer : InetAddress.ofLiteral(client));
            }
        };
        endpoint = new MapEndpoint("radium", "radium-1", id -> id == 7 ? KEY : null, line -> {}, proxy, Set.of(CLIENT_HEADER));
        endpoint.world(1);
        List<TestMapLink> pages = new ArrayList<>();
        for (int i = 0; i < MapLinks.PER_HOST; i++) {
            TestMapLink p = page("fastrsc-map.1", "192.0.2.7");
            p.hello(publicToken());
            assertEquals(BotWire.WELCOME, p.next().type(), "link " + i);
            pages.add(p);
        }
        TestMapLink over = page("fastrsc-map.1", "192.0.2.7");
        over.hello(publicToken());
        assertEquals(BotWire.TOO_MANY, over.error(), "the one past the cap");
        TestMapLink elsewhere = page("fastrsc-map.1", "192.0.2.8");
        elsewhere.hello(publicToken());
        assertEquals(BotWire.WELCOME, elsewhere.next().type(), "another host's");
        TestMapLink site = page("fastrsc-map.1", "192.0.2.7");
        site.hello(signed(token(MapToken.Audience.SITE, null, List.of(), List.of(), now() + 60)));
        assertEquals(BotWire.WELCOME, site.next().type(), "the website's own link is held to no host's cap");
    }
}
