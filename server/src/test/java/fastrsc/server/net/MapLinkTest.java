package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.map.FeedWorld;
import fastrsc.map.MapToken;
import java.io.IOException;
import java.io.PipedInputStream;
import java.io.PipedOutputStream;
import java.net.InetAddress;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.WebSocket;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.LinkedBlockingQueue;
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
    private final List<WebSocket> open = new ArrayList<>();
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
        open.forEach(WebSocket::abort);
        endpoint.close();
    }

    private static MapToken token(MapToken.Audience a, @Nullable String login, List<String> characters, List<String> follows,
            long expires) {
        return new MapToken("radium", a, login, characters, a == MapToken.Audience.STAFF ? 1 : -1, false, false, false, follows,
                expires);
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

    /** A link's frames as the page reads them. */
    private final class Page implements WebSocket.Listener {
        final BlockingQueue<BotWire.Frame> frames = new LinkedBlockingQueue<>();
        private final PipedOutputStream to = new PipedOutputStream();
        private final PipedInputStream from = new PipedInputStream(to, 4 << 20);
        volatile boolean closed;
        WebSocket ws;

        Page(String subprotocol) throws Exception {
            this(subprotocol, null);
        }

        /** A link whose client the endpoint's trusted proxy names {@code client}, when given. */
        Page(String subprotocol, @Nullable String client) throws Exception {
            Thread.ofVirtual().start(() -> {
                try {
                    for (BotWire.Frame f; (f = BotWire.read(from, 16 << 20)) != null; ) {
                        frames.add(f);
                    }
                } catch (IOException e) {
                    // the link ended
                }
            });
            WebSocket.Builder b = http.newWebSocketBuilder().subprotocols(subprotocol);
            if (client != null) {
                b.header(CLIENT_HEADER, client);
            }
            ws = b.buildAsync(URI.create("ws://127.0.0.1:" + endpoint.port() + "/ws/radium-1"), this)
                    .get(10, TimeUnit.SECONDS);
            open.add(ws);
        }

        Page() throws Exception {
            this("fastrsc-map.1");
        }

        @Override
        public @Nullable CompletionStage<?> onBinary(WebSocket w, ByteBuffer data, boolean last) {
            byte[] b = new byte[data.remaining()];
            data.get(b);
            try {
                to.write(b);
                to.flush();
            } catch (IOException e) {
                // the reader gone
            }
            w.request(1);
            return null;
        }

        @Override
        public @Nullable CompletionStage<?> onClose(WebSocket w, int code, String reason) {
            closed = true;
            try {
                to.close();
            } catch (IOException e) {
                // closing anyway
            }
            return null;
        }

        void send(byte[] bytes) throws Exception {
            ws.sendBinary(ByteBuffer.wrap(bytes), true).get(5, TimeUnit.SECONDS);
        }

        void control(int type, BotWire.Out body) throws Exception {
            BotWire.Out f = new BotWire.Out(body.size() + 8).frame(BotWire.control(type), body);
            send(java.util.Arrays.copyOf(f.array(), f.size()));
        }

        void hello(String token) throws Exception {
            send(BotWire.PREAMBLE);
            control(BotWire.HELLO, new BotWire.Out(64).str("test").str(token).uv(0));
        }

        BotWire.Frame next() throws InterruptedException {
            BotWire.Frame f = frames.poll(10, TimeUnit.SECONDS);
            assertNotNull(f, "a frame");
            return f;
        }

        /** The next MAP frame's body, its kind first. */
        byte[] map() throws InterruptedException {
            while (true) {
                BotWire.Frame f = next();
                if (f.type() == MapLink.MAP) {
                    return f.payload();
                }
                assertFalse(f.type() == BotWire.ERROR, "an ERROR: " + MapLinkTest.error(f));
            }
        }

        /** The next event named {@code name}'s data. */
        JsonNode event(String name) throws InterruptedException {
            while (true) {
                byte[] m = map();
                if (m[0] == MapLink.MAP_EVENT) {
                    JsonNode e = MAPPER.readTree(new String(m, 1, m.length - 1, StandardCharsets.UTF_8));
                    if (e.path("e").asString().equals(name)) {
                        return e.get("d");
                    }
                }
            }
        }

        /** The next MAP frame of kind 0, a world frame, its kind first; events passed over. */
        byte[] frame() throws InterruptedException {
            while (true) {
                byte[] m = map();
                if (m[0] == MapLink.MAP_FRAME) {
                    return m;
                }
            }
        }

        /** The code of the ERROR the link ends with, the frames before it passed over. */
        long error() throws Exception {
            while (true) {
                BotWire.Frame f = next();
                if (f.type() == BotWire.ERROR) {
                    return new BotWire.In(f.payload()).uv();
                }
            }
        }
    }

    private static String error(BotWire.Frame f) {
        try {
            BotWire.In in = new BotWire.In(f.payload());
            return in.uv() + " " + in.str(1024);
        } catch (BotWire.ProtocolException e) {
            return e.toString();
        }
    }

    /** The header a trusted proxy names a link's client in, in {@link #aHostsLinksAreCapped}. */
    private static final String CLIENT_HEADER = "x-test-client";

    @Test
    void aPublicLinkIsWelcomedAndSentTheWorldItWatches() throws Exception {
        Page p = new Page();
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
                        List.of(), now() + 60), 7, KEY, MAPPER));
        for (String t : tokens) {
            Page p = new Page();
            p.hello(t);
            assertEquals(BotWire.SESSION_REJECTED, p.error(), t);
        }
    }

    @Test
    void aLinkWhoseTokenLapsesEnds() throws Exception {
        Page p = new Page();
        p.hello(signed(token(MapToken.Audience.PUBLIC, null, List.of(), List.of(), now() + 2)));
        assertEquals(BotWire.WELCOME, p.next().type());
        assertEquals(BotWire.SESSION_REJECTED, p.error(), "no TOKEN came before it lapsed");
    }

    @Test
    void aRenewedTokenKeepsTheLinkAnotherLoginsEndsIt() throws Exception {
        Page p = new Page();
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
        Page p = new Page();
        p.hello(signed(token(MapToken.Audience.OWNER, "wren", List.of("Alpha"), List.of(), now() + 60)));
        p.control(MapLink.WATCH, new BotWire.Out(4).uv(1));
        JsonNode own = p.event("own");
        assertEquals(1, own.path("world").asInt());
        assertEquals("Alpha", own.path("characters").get(0).path("name").asString());
        assertEquals(1, own.path("characters").size(), "its own alone");
    }

    @Test
    void aStaffPageFollowsOnlyWhatItsTokenNames() throws Exception {
        Page p = new Page();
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

    /** OPEN, DATA and BATCH are never taken: a map link is never a game session. */
    @Test
    void aMapLinkNeverOpensAChannel() throws Exception {
        for (int type : new int[] {BotWire.OPEN, BotWire.BATCH, BotWire.CLOSE}) {
            Page p = new Page();
            p.hello(publicToken());
            assertEquals(BotWire.WELCOME, p.next().type());
            p.control(type, new BotWire.Out(16).uv(1).str("Alpha"));
            assertEquals(BotWire.PROTOCOL_ERROR, p.error(), "control " + type);
        }
        Page p = new Page();
        p.hello(publicToken());
        assertEquals(BotWire.WELCOME, p.next().type());
        BotWire.Out data = new BotWire.Out(16).frame(2, new BotWire.Out(4).u8(0));
        p.send(java.util.Arrays.copyOf(data.array(), data.size()));
        assertEquals(BotWire.PROTOCOL_ERROR, p.error(), "DATA");
    }

    /** A bot link takes no map token: its HELLO's session is a session token, which a map token never is. */
    @Test
    void aBotLinkTakesNoMapToken() throws Exception {
        Page p = new Page("fastrsc-bot.1");
        p.hello(publicToken());
        BotWire.Frame f = p.next();
        assertEquals(BotWire.ERROR, f.type(), "refused before any WELCOME");
    }

    @Test
    void aPagesFramesAreHeldToTheirLimits() throws Exception {
        Page p = new Page();
        p.hello(publicToken());
        assertEquals(BotWire.WELCOME, p.next().type());
        p.control(MapLink.MSG, new BotWire.Out(32).raw("{\"op\":\"peek\",\"key\":1}".getBytes(StandardCharsets.UTF_8), 0, 21));
        assertEquals(BotWire.PROTOCOL_ERROR, p.error(), "MSG before WATCH");

        Page q = new Page();
        q.hello(publicToken());
        assertEquals(BotWire.WELCOME, q.next().type());
        q.control(MapLink.WATCH, new BotWire.Out(4).uv(9));
        assertEquals(BotWire.PROTOCOL_ERROR, q.error(), "a world the JVM has not");

        Page r = new Page();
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
    private static Own own(Page p, fastrsc.server.feed.OwnTaps taps) throws Exception {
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

    private static void interest(Page p, String... names) throws Exception {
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
        try (fastrsc.server.feed.OwnTaps taps = new fastrsc.server.feed.OwnTaps(world, 1, () -> roster, line -> {})) {
            endpoint.tap(taps);
            Page p = new Page();
            p.hello(signed(token(MapToken.Audience.OWNER, "wren", List.of("Alpha"), List.of(), now() + 60)));
            p.control(MapLink.WATCH, new BotWire.Out(4).uv(1));
            interest(p, "Bravo", "alpha");
            Own seed = own(p, taps);
            assertEquals(1, seed.slot(), "Bravo is not the token's");
            assertEquals(fastrsc.server.feed.OwnTaps.SEED, seed.kind());
            assertTrue(java.util.Arrays.equals(fastrsc.server.view.ViewSeed.of(world, alpha), seed.payload()));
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
        List<Page> pages = new ArrayList<>();
        for (int i = 0; i < MapLinks.PER_HOST; i++) {
            Page p = new Page("fastrsc-map.1", "192.0.2.7");
            p.hello(publicToken());
            assertEquals(BotWire.WELCOME, p.next().type(), "link " + i);
            pages.add(p);
        }
        Page over = new Page("fastrsc-map.1", "192.0.2.7");
        over.hello(publicToken());
        assertEquals(BotWire.TOO_MANY, over.error(), "the one past the cap");
        Page elsewhere = new Page("fastrsc-map.1", "192.0.2.8");
        elsewhere.hello(publicToken());
        assertEquals(BotWire.WELCOME, elsewhere.next().type(), "another host's");
        Page site = new Page("fastrsc-map.1", "192.0.2.7");
        site.hello(signed(token(MapToken.Audience.SITE, null, List.of(), List.of(), now() + 60)));
        assertEquals(BotWire.WELCOME, site.next().type(), "the website's own link is held to no host's cap");
    }
}
