// SPDX-License-Identifier: MIT
package openrsc.botlink;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.net.SocketTimeoutException;
import java.net.URI;
import java.time.Duration;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import org.junit.jupiter.api.Test;

class BotLinkTest {

    private static final String SESSION = FakeBotServer.SESSION;

    private static BotLink.Options options() {
        return BotLink.Options.defaults("test/1").openTimeout(Duration.ofSeconds(10));
    }

    private static BotLink.OpenRequest open(String name) {
        return new BotLink.OpenRequest(1002, 10010, name, 42L, new byte[] {1, 2, 3});
    }

    /** Answers every OPEN with OK, code 64. */
    private static void acceptAll(FakeBotServer s) {
        s.onFrame = (c, f) -> {
            if (!f.data() && f.type() == Wire.OPEN) {
                c.opened(FakeBotServer.Open.of(f).channel(), 0, 64, 0);
            }
        };
    }

    @Test
    void the_handshake_says_hello_and_takes_the_welcome() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, options())) {
            FakeBotServer.Conn c = s.next();
            assertEquals("test/1", c.client);
            assertEquals(SESSION, c.session, "HELLO carries the session");
            BotLink.Welcome w = link.welcome();
            assertEquals(2, w.protocol());
            assertEquals("Kimchi", w.realm());
            assertEquals(java.util.List.of(1002), w.worlds());
            assertEquals(256, w.maxChannels());
            assertEquals(15, w.holdS());
            assertArrayEquals(new byte[] {0, 4, 19, 7}, w.configs());
        }
    }

    @Test
    void an_open_carries_its_fields_and_its_channel_carries_both_ways() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, options())) {
            acceptAll(s);
            FakeBotServer.Conn c = s.next();
            Channel ch = link.open(open("Alice"));
            FakeBotServer.Open o = FakeBotServer.Open.of(c.take());
            assertEquals(0, o.channel());
            assertEquals(1002, o.world());
            assertEquals(10010, o.version());
            assertEquals("Alice", o.username());
            assertEquals(42L, o.uid());
            assertArrayEquals(new byte[] {1, 2, 3}, o.limits());
            assertEquals(-1, o.flags(), "no flags: the frame ends after the limits");
            assertEquals(64, ch.code());

            c.data(0, new byte[] {0, 5, 25, 1, 2});
            c.data(0, new byte[] {9});
            byte[] got = ch.in().readNBytes(6);
            assertArrayEquals(new byte[] {0, 5, 25, 1, 2, 9}, got);

            ch.out().write(new byte[] {0, 1, 67});
            ch.out().flush();
            ch.out().write(new byte[] {0, 1, 68});
            ch.out().flush();
            Wire.Reader.Frame data = c.take();
            assertTrue(data.data());
            assertEquals(0, data.channel());
            assertArrayEquals(new byte[] {0, 1, 67, 0, 1, 68}, data.payload(), "writes coalesced into one DATA");
            Wire.Reader.Frame batch = c.take();
            assertEquals(Wire.BATCH, batch.type(), "and ended by a BATCH");

            c.ack(new Wire.In(batch.payload()).uv());
            c.data(0, new byte[] {7});
            assertArrayEquals(new byte[] {7}, ch.in().readNBytes(1), "the batch's ACK taken, the link playing on");
        }
    }

    @Test
    void the_servers_batch_sends_what_is_held_at_once() throws Exception {
        BotLink.Options slow = new BotLink.Options(
                "t", Duration.ofSeconds(5), Duration.ofSeconds(5), 60_000, false, x -> {}, BotLink.Compression.AUTO);
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, slow)) {
            acceptAll(s);
            FakeBotServer.Conn c = s.next();
            Channel ch = link.open(open("Alice"));
            c.take();
            ch.out().write(new byte[] {0, 1, 67});
            ch.out().flush();
            assertEquals(null, c.frames.poll(200, TimeUnit.MILLISECONDS), "held for the server's batch");
            c.batch(1);
            assertTrue(c.take().data());
        }
    }

    /** The custom family's login code for each OPENED status, by its wire number. */
    private static final int[] CODES = {64, 4, 3, 6, 7, 5, 24};

    @Test
    void refusals_map_to_their_statuses_and_free_the_id() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, options())) {
            AtomicInteger status = new AtomicInteger();
            s.onFrame = (c, f) -> {
                if (!f.data() && f.type() == Wire.OPEN) {
                    int st = status.get();
                    c.opened(FakeBotServer.Open.of(f).channel(), st, CODES[st], 0);
                }
            };
            s.next();
            for (BotLink.Status st : new BotLink.Status[] {
                BotLink.Status.REFUSED,
                BotLink.Status.NOT_YOURS,
                BotLink.Status.BOT_LIMIT,
                BotLink.Status.NOT_TAKEN,
                BotLink.Status.NO_WORLD
            }) {
                status.set(st.ordinal());
                BotLink.OpenRefused e = assertThrows(BotLink.OpenRefused.class, () -> link.open(open("Bob")));
                assertEquals(st, e.status());
                assertEquals(CODES[st.ordinal()], e.code());
                assertEquals(0, link.load(), "the id is free again");
            }
        }
    }

    @Test
    void a_throttled_open_waits_its_retry_and_opens_again() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, options())) {
            AtomicInteger opens = new AtomicInteger();
            s.onFrame = (c, f) -> {
                if (!f.data() && f.type() == Wire.OPEN) {
                    int ch = FakeBotServer.Open.of(f).channel();
                    if (opens.incrementAndGet() == 1) {
                        c.opened(ch, BotLink.Status.THROTTLED.ordinal(), 7, 300);
                    } else {
                        c.opened(ch, 0, 64, 0);
                    }
                }
            };
            s.next();
            long t0 = System.nanoTime();
            Channel ch = link.open(open("Carol"));
            assertTrue(System.nanoTime() - t0 >= TimeUnit.MILLISECONDS.toNanos(290), "waited retry_after_ms");
            assertEquals(2, opens.get());
            assertNotNull(ch);
        }
    }

    @Test
    void opens_throttled_together_retry_apart_and_never_before_the_hint() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, options())) {
            Map<String, Long> throttledAt = new ConcurrentHashMap<>();
            Map<String, Long> retriedAt = new ConcurrentHashMap<>();
            s.onFrame = (c, f) -> {
                if (!f.data() && f.type() == Wire.OPEN) {
                    FakeBotServer.Open o = FakeBotServer.Open.of(f);
                    if (throttledAt.putIfAbsent(o.username(), System.nanoTime()) == null) {
                        c.opened(o.channel(), BotLink.Status.THROTTLED.ordinal(), 7, 200);
                    } else {
                        retriedAt.put(o.username(), System.nanoTime());
                        c.opened(o.channel(), 0, 64, 0);
                    }
                }
            };
            s.next();
            CompletableFuture<?>[] opens = new CompletableFuture<?>[16];
            for (int i = 0; i < opens.length; i++) {
                String name = "T" + i;
                opens[i] = CompletableFuture.runAsync(() -> {
                    try {
                        link.open(open(name));
                    } catch (IOException e) {
                        throw new RuntimeException(e);
                    }
                });
            }
            CompletableFuture.allOf(opens).get(10, TimeUnit.SECONDS);
            long min = Long.MAX_VALUE;
            long max = 0;
            for (String name : retriedAt.keySet()) {
                long waited = retriedAt.get(name) - throttledAt.get(name);
                assertTrue(
                        waited >= TimeUnit.MILLISECONDS.toNanos(195),
                        name + " retried after " + waited / 1_000_000 + " ms");
                min = Math.min(min, waited);
                max = Math.max(max, waited);
            }
            assertEquals(16, retriedAt.size());
            assertTrue(max - min > TimeUnit.MILLISECONDS.toNanos(40), "spread over " + (max - min) / 1_000_000 + " ms");
        }
    }

    @Test
    void a_throttled_open_is_the_callers_when_the_options_say_so() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, options().waitOutThrottled(false))) {
            LinkedBlockingQueue<String> opened = new LinkedBlockingQueue<>();
            s.onFrame = (c, f) -> {
                if (!f.data() && f.type() == Wire.OPEN) {
                    FakeBotServer.Open o = FakeBotServer.Open.of(f);
                    opened.add(o.username());
                    if (o.username().equals("Carol")) {
                        c.opened(o.channel(), BotLink.Status.THROTTLED.ordinal(), 7, 1000);
                    } else {
                        c.opened(o.channel(), 0, 64, 0);
                    }
                }
            };
            s.next();
            BotLink.OpenRefused e = assertThrows(BotLink.OpenRefused.class, () -> link.open(open("Carol")));
            assertEquals(BotLink.Status.THROTTLED, e.status());
            assertEquals(7, e.code(), "the login code a socket would have read");
            assertEquals(1000, e.retryAfterMs());
            link.open(open("Dan"));
            assertEquals(java.util.List.of("Carol", "Dan"), java.util.List.copyOf(opened), "Carol's open made once");
        }
    }

    @Test
    void a_retry_waits_its_hint_and_up_to_as_long_again_within_what_the_deadline_leaves() {
        long min = Long.MAX_VALUE;
        long max = 0;
        for (int i = 0; i < 2000; i++) {
            long w = BotLink.retryWaitMs(200, 10_000);
            assertTrue(w >= 200 && w < 400, String.valueOf(w));
            min = Math.min(min, w);
            max = Math.max(max, w);
            long near = BotLink.retryWaitMs(200, 300);
            assertTrue(near >= 200 && near < 250, "half of what the hint leaves: " + near);
        }
        assertTrue(max - min > 100, "spread over " + (max - min) + " ms");
        assertEquals(200, BotLink.retryWaitMs(200, 200), "no time left for any more");
    }

    @Test
    void opens_in_flight_are_held_to_the_welcomes_number() throws Exception {
        try (FakeBotServer s = new FakeBotServer()) {
            s.opensInFlight = 2;
            LinkedBlockingQueue<Integer> waiting = new LinkedBlockingQueue<>();
            s.onFrame = (c, f) -> {
                if (!f.data() && f.type() == Wire.OPEN) {
                    waiting.add(FakeBotServer.Open.of(f).channel());
                }
            };
            try (BotLink link = BotLink.connect(s.uri(), SESSION, options())) {
                FakeBotServer.Conn c = s.next();
                CompletableFuture<?>[] opens = new CompletableFuture<?>[3];
                for (int i = 0; i < 3; i++) {
                    String name = "B" + i;
                    opens[i] = CompletableFuture.runAsync(() -> {
                        try {
                            link.open(open(name));
                        } catch (IOException e) {
                            throw new RuntimeException(e);
                        }
                    });
                }
                int a = waiting.take();
                int b = waiting.take();
                assertEquals(null, waiting.poll(300, TimeUnit.MILLISECONDS), "a third waits for a slot");
                c.opened(a, 0, 64, 0);
                int third = waiting.poll(5, TimeUnit.SECONDS);
                c.opened(b, 0, 64, 0);
                c.opened(third, 0, 64, 0);
                CompletableFuture.allOf(opens).get(5, TimeUnit.SECONDS);
                assertEquals(3, link.load());
            }
        }
    }

    @Test
    void a_lost_link_ends_its_channels_and_their_reads() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, options())) {
            acceptAll(s);
            FakeBotServer.Conn c = s.next();
            Channel ch = link.open(open("Dave"));
            ch.readTimeout(200);
            assertThrows(SocketTimeoutException.class, () -> ch.in().read());
            ch.readTimeout(0);
            c.drop();
            assertEquals(-1, ch.in().read());
            assertEquals(Channel.End.LINK_LOST, ch.ended().get(5, TimeUnit.SECONDS));
            assertTrue(link.lost().isDone());
            assertThrows(IOException.class, () -> link.open(open("Eve")));
        }
    }

    @Test
    void closed_ends_a_channel_with_its_reason_and_pings_are_answered() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, options())) {
            acceptAll(s);
            FakeBotServer.Conn c = s.next();
            Channel ch = link.open(open("Fay"));
            c.take();
            c.send(new Wire.Out().uv(77).control(Wire.PING));
            Wire.Reader.Frame pong = c.take();
            assertEquals(Wire.PONG, pong.type());
            assertEquals(77, new Wire.In(pong.payload()).uv());
            ch.close();
            Wire.Reader.Frame close = c.take();
            assertEquals(Wire.CLOSE, close.type());
            assertEquals(ch.id(), new Wire.In(close.payload()).uv());
            c.closed(ch.id(), Wire.CLOSED_ANSWER);
            assertEquals(Channel.End.CLOSED, ch.ended().get(5, TimeUnit.SECONDS));
            // The reader frees the id just after it ends the channel.
            long until = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
            while (link.load() != 0 && System.nanoTime() < until) {
                Thread.sleep(1);
            }
            assertEquals(0, link.load());
        }
    }

    @Test
    void a_closed_channel_refuses_writes_before_the_server_answers() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, options())) {
            acceptAll(s);
            FakeBotServer.Conn c = s.next();
            Channel ch = link.open(open("Gus"));
            c.take();
            ch.out().write(new byte[] {0, 1, 67});
            ch.out().flush();
            ch.close();
            assertThrows(IOException.class, () -> ch.out().write(1), "a write after close fails, as a socket's");
            assertThrows(IOException.class, () -> ch.out().flush());
            ch.close();
            Wire.Reader.Frame data = c.take();
            assertTrue(data.data(), "what was written before the close still goes");
            Wire.Reader.Frame close = c.take();
            assertEquals(Wire.CLOSE, close.type());
            assertEquals(null, c.frames.poll(500, TimeUnit.MILLISECONDS), "one CLOSE, and nothing after it");
        }
    }

    @Test
    void a_server_error_ends_the_link() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, options())) {
            FakeBotServer.Conn c = s.next();
            c.send(new Wire.Out().uv(6).str("too many links").control(Wire.ERROR));
            Throwable t = link.lost().get(5, TimeUnit.SECONDS);
            assertTrue(t instanceof BotLink.LinkError e && e.code() == 6, String.valueOf(t));
        }
    }

    @Test
    void a_managed_channel_reattaches_on_a_new_link_and_stays_out_once_taken_over() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                LinkPool pool = new LinkPool(s.uri(), SESSION, options(), 4)) {
            acceptAll(s);
            LinkedBlockingQueue<Channel> reattached = new LinkedBlockingQueue<>();
            CompletableFuture<Channel.End> ended = new CompletableFuture<>();
            LinkPool.Managed m = pool.openManaged(open("Gil"), new LinkPool.Managed.Listener() {
                @Override
                public void reattached(Channel c) {
                    reattached.add(c);
                }

                @Override
                public void ended(Channel.End why, IOException error) {
                    ended.complete(why);
                }
            });
            FakeBotServer.Conn first = s.next();
            Channel before = m.current();
            first.drop();
            FakeBotServer.Conn second = s.next();
            Channel after = reattached.poll(10, TimeUnit.SECONDS);
            assertNotNull(after, "opened again on a new link");
            assertTrue(after != before);
            assertEquals("Gil", FakeBotServer.Open.of(second.take()).username());
            second.closed(after.id(), Wire.CLOSED_TAKEN_OVER);
            assertEquals(Channel.End.TAKEN_OVER, ended.get(5, TimeUnit.SECONDS));
            assertEquals(null, second.frames.poll(500, TimeUnit.MILLISECONDS), "never reopened");
        }
    }

    @Test
    void a_reattach_only_open_carries_its_flag_after_the_limits() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, options())) {
            acceptAll(s);
            FakeBotServer.Conn c = s.next();
            link.open(new BotLink.OpenRequest(1002, 10010, "Alice", 42L, new byte[] {1, 2, 3}, true));
            FakeBotServer.Open o = FakeBotServer.Open.of(c.take());
            assertArrayEquals(new byte[] {1, 2, 3}, o.limits());
            assertEquals(Wire.REATTACH_ONLY, o.flags());
        }
    }

    @Test
    void a_managed_reopen_reattaches_a_held_player_and_is_refused_one_no_longer_held() throws Exception {
        java.util.Set<String> players = ConcurrentHashMap.newKeySet();
        try (FakeBotServer s = new FakeBotServer();
                LinkPool pool = new LinkPool(s.uri(), SESSION, options(), 4)) {
            s.onFrame = FakeBotServer.holding(players);
            Outcome o = new Outcome();
            pool.openManaged(open("Gil"), o);
            FakeBotServer.Conn first = s.next();
            assertEquals(-1, FakeBotServer.Open.of(first.take()).flags(), "the first open logs in");

            first.drop();
            FakeBotServer.Conn second = s.next();
            assertTrue(FakeBotServer.Open.of(second.take()).reattachOnly());
            assertNotNull(o.reattached.poll(10, TimeUnit.SECONDS), "the held player reattached");

            players.clear();
            second.drop();
            FakeBotServer.Conn third = s.next();
            assertTrue(FakeBotServer.Open.of(third.take()).reattachOnly());
            IOException e = o.ended.get(10, TimeUnit.SECONDS);
            assertTrue(
                    e instanceof BotLink.OpenRefused r && r.status() == BotLink.Status.REFUSED && r.code() == 3,
                    String.valueOf(e));
            assertTrue(players.isEmpty(), "not logged in afresh");
            assertTrue(o.reattached.isEmpty());
            assertEquals(null, third.frames.poll(500, TimeUnit.MILLISECONDS), "never reopened");
        }
    }

    @Test
    void managed_reopens_end_at_once_when_their_connect_is_refused() throws Exception {
        for (boolean webSocket : new boolean[] {false, true}) {
            try (FakeBotServer s = new FakeBotServer(webSocket);
                    LinkPool pool = new LinkPool(s.uri(), SESSION, options(), 1)) {
                acceptAll(s);
                java.util.List<Outcome> outcomes = new java.util.ArrayList<>();
                for (String name : new String[] {"Gil", "Hob", "Ivo", "Jon", "Kit", "Lea"}) {
                    Outcome o = new Outcome();
                    pool.openManaged(open(name), o);
                    outcomes.add(o);
                }
                s.next();
                long goneAt = System.nanoTime();
                s.close();
                for (Outcome o : outcomes) {
                    IOException e = o.ended.get(10, TimeUnit.SECONDS);
                    assertTrue(LinkPool.refused(e), String.valueOf(e));
                    assertTrue(o.reattached.isEmpty());
                }
                long took = System.nanoTime() - goneAt;
                assertTrue(
                        took < TimeUnit.SECONDS.toNanos(2),
                        "every channel ended by " + took / 1_000_000 + " ms on, not one backoff after another, "
                                + webSocket);
            }
        }
    }

    @Test
    void a_connect_refused_is_told_from_one_timed_out() throws Exception {
        int port;
        try (java.net.ServerSocket closed =
                new java.net.ServerSocket(0, 1, java.net.InetAddress.getLoopbackAddress())) {
            port = closed.getLocalPort();
        }
        for (String u : new String[] {"tcp://127.0.0.1:" + port, "ws://127.0.0.1:" + port + "/ws/kimchi-1"}) {
            IOException e = assertThrows(IOException.class, () -> BotLink.connect(URI.create(u), SESSION, options()));
            assertTrue(LinkPool.refused(e), u + ": " + e);
        }
        assertTrue(!LinkPool.refused(new SocketTimeoutException("Connect timed out")));
        java.net.http.HttpConnectTimeoutException wsTimeout =
                new java.net.http.HttpConnectTimeoutException("HTTP connect timed out");
        wsTimeout.initCause(new java.net.ConnectException("HTTP connect timed out"));
        assertTrue(!LinkPool.refused(new IOException("WebSocket failed", wsTimeout)));
        assertTrue(!LinkPool.refused(new IOException("no WELCOME")));
        assertTrue(!LinkPool.refused(new IOException(
                "WebSocket failed",
                new java.net.ConnectException().initCause(new java.nio.channels.UnresolvedAddressException()))));
        assertTrue(!LinkPool.refused(new IOException(
                "WebSocket failed",
                new java.net.ConnectException("Network is unreachable")
                        .initCause(new java.net.SocketException("Network is unreachable")))));
        assertTrue(!LinkPool.refused(new java.net.NoRouteToHostException("No route to host")));
        assertTrue(!LinkPool.refused(new java.net.ConnectException("Connection timed out")));
    }

    /** A managed channel's listener, its outcomes kept. */
    private static final class Outcome implements LinkPool.Managed.Listener {
        final LinkedBlockingQueue<Channel> reattached = new LinkedBlockingQueue<>();
        final CompletableFuture<IOException> ended = new CompletableFuture<>();

        @Override
        public void reattached(Channel c) {
            reattached.add(c);
        }

        @Override
        public void ended(Channel.End why, IOException error) {
            ended.complete(error);
        }
    }

    /** OPENs past the first link's, by when each came; each answered THROTTLED with {@code retryMs} until it is OK. */
    private static Map<Integer, Long> throttleReopens(FakeBotServer s, long retryMs, AtomicInteger throttles) {
        Map<Integer, Long> at = new ConcurrentHashMap<>();
        s.onFrame = (c, f) -> {
            if (!f.data() && f.type() == Wire.OPEN) {
                int ch = FakeBotServer.Open.of(f).channel();
                if (s.conns.indexOf(c) == 0) {
                    c.opened(ch, 0, 64, 0);
                    return;
                }
                at.put(at.size(), System.nanoTime());
                if (throttles.getAndDecrement() > 0) {
                    c.opened(ch, BotLink.Status.THROTTLED.ordinal(), 7, retryMs);
                } else {
                    c.opened(ch, 0, 64, 0);
                }
            }
        };
        return at;
    }

    @Test
    void a_managed_reopen_left_throttled_waits_the_hint_and_reattaches() throws Exception {
        AtomicInteger throttles = new AtomicInteger(1);
        try (FakeBotServer s = new FakeBotServer();
                LinkPool pool = new LinkPool(s.uri(), SESSION, options().waitOutThrottled(false), 4)) {
            Map<Integer, Long> at = throttleReopens(s, 600, throttles);
            Outcome o = new Outcome();
            pool.openManaged(open("Gil"), o);
            s.next().drop();
            assertNotNull(o.reattached.poll(15, TimeUnit.SECONDS), "reattached after the THROTTLED");
            assertEquals(2, at.size());
            long waited = at.get(1) - at.get(0);
            assertTrue(waited >= TimeUnit.MILLISECONDS.toNanos(590), "retried after " + waited / 1_000_000 + " ms");
            assertTrue(!o.ended.isDone());
        }
    }

    @Test
    void a_managed_reopen_throttled_to_its_deadline_ends_the_channel() throws Exception {
        AtomicInteger throttles = new AtomicInteger(Integer.MAX_VALUE);
        try (FakeBotServer s = new FakeBotServer()) {
            s.holdS = 1;
            try (LinkPool pool = new LinkPool(s.uri(), SESSION, options().waitOutThrottled(false), 4)) {
                Map<Integer, Long> at = throttleReopens(s, 100, throttles);
                Outcome o = new Outcome();
                pool.openManaged(open("Hob"), o);
                long lostAt = System.nanoTime();
                s.next().drop();
                IOException e = o.ended.get(20, TimeUnit.SECONDS);
                assertTrue(
                        e instanceof BotLink.OpenRefused r && r.status() == BotLink.Status.THROTTLED,
                        String.valueOf(e));
                assertTrue(
                        System.nanoTime() - lostAt < TimeUnit.SECONDS.toNanos(4 + 10),
                        "ended by four hold times, give or take a slow open");
                assertTrue(at.size() >= 3, "retried: " + at.size() + " opens");
                long backoff = 250;
                for (int i = 1; i < at.size(); i++) {
                    long waited = at.get(i) - at.get(i - 1);
                    assertTrue(
                            waited >= TimeUnit.MILLISECONDS.toNanos(backoff - 10),
                            "open " + i + " after " + waited / 1_000_000 + " ms, under the backoff of " + backoff);
                    backoff = Math.min(4_000, backoff * 2);
                }
                assertTrue(o.reattached.isEmpty());
            }
        }
    }

    @Test
    void a_managed_reopen_throttled_past_the_open_timeout_ends_the_channel_by_default() throws Exception {
        AtomicInteger throttles = new AtomicInteger(Integer.MAX_VALUE);
        try (FakeBotServer s = new FakeBotServer();
                LinkPool pool = new LinkPool(s.uri(), SESSION, options(), 4)) {
            Map<Integer, Long> at = throttleReopens(s, 60_000, throttles);
            Outcome o = new Outcome();
            pool.openManaged(open("Ivo"), o);
            s.next().drop();
            IOException e = o.ended.get(15, TimeUnit.SECONDS);
            assertTrue(
                    e instanceof BotLink.OpenRefused r
                            && r.status() == BotLink.Status.THROTTLED
                            && r.retryAfterMs() == 60_000,
                    String.valueOf(e));
            assertEquals(1, at.size(), "the open waited it out as far as it could: not retried");
        }
    }

    @Test
    void the_pool_spreads_channels_over_links_up_to_its_bound() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                LinkPool pool = new LinkPool(s.uri(), SESSION, options(), 2)) {
            s.maxChannels = 2;
            acceptAll(s);
            for (int i = 0; i < 4; i++) {
                pool.open(open("P" + i));
            }
            assertEquals(2, pool.links());
            assertThrows(IOException.class, () -> pool.open(open("P4")), "both links full");
        }
    }

    @Test
    void many_channels_write_at_once_without_losing_a_byte() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, options())) {
            acceptAll(s);
            FakeBotServer.Conn c = s.next();
            int n = 100;
            Channel[] chs = new Channel[n];
            for (int i = 0; i < n; i++) {
                chs[i] = link.open(open("M" + i));
            }
            for (int i = 0; i < n; i++) {
                c.take();
            }
            CountDownLatch done = new CountDownLatch(n);
            for (Channel ch : chs) {
                Thread.ofVirtual().start(() -> {
                    try {
                        for (int k = 0; k < 50; k++) {
                            ch.out().write(new byte[] {(byte) ch.id(), (byte) k});
                            ch.out().flush();
                        }
                    } catch (IOException e) {
                        throw new RuntimeException(e);
                    } finally {
                        done.countDown();
                    }
                });
            }
            assertTrue(done.await(10, TimeUnit.SECONDS));
            ByteArrayOutputStream[] got = new ByteArrayOutputStream[n];
            for (int i = 0; i < n; i++) {
                got[i] = new ByteArrayOutputStream();
            }
            int total = 0;
            while (total < n * 100) {
                Wire.Reader.Frame f = c.take();
                if (f.data()) {
                    got[f.channel()].writeBytes(f.payload());
                    total += f.payload().length;
                }
            }
            for (int i = 0; i < n; i++) {
                byte[] b = got[i].toByteArray();
                assertEquals(100, b.length);
                for (int k = 0; k < 50; k++) {
                    assertEquals((byte) i, b[2 * k]);
                    assertEquals((byte) k, b[2 * k + 1], "in order");
                }
            }
        }
    }

    @Test
    void the_link_runs_over_a_websocket_with_the_bot_subprotocol() throws Exception {
        try (FakeBotServer s = new FakeBotServer(true);
                BotLink link = BotLink.connect(s.uri(), SESSION, options())) {
            acceptAll(s);
            FakeBotServer.Conn c = s.next();
            assertEquals("test/1", c.client);
            Channel ch = link.open(open("Wes"));
            assertEquals("Wes", FakeBotServer.Open.of(c.take()).username());
            byte[] big = new byte[200_000];
            for (int i = 0; i < big.length; i++) {
                big[i] = (byte) (i * 31);
            }
            ch.out().write(big);
            ch.out().flush();
            ByteArrayOutputStream got = new ByteArrayOutputStream();
            while (got.size() < big.length) {
                Wire.Reader.Frame f = c.take();
                if (f.data()) {
                    got.writeBytes(f.payload());
                }
            }
            assertArrayEquals(big, got.toByteArray(), "split into messages the server takes, the stream whole");
            c.data(ch.id(), new byte[] {4, 5, 6});
            assertArrayEquals(new byte[] {4, 5, 6}, ch.in().readNBytes(3));
        }
    }

    @Test
    void a_channel_the_server_closed_sends_nothing_more() throws Exception {
        BotLink.Options slow = new BotLink.Options(
                "t", Duration.ofSeconds(5), Duration.ofSeconds(5), 60_000, false, x -> {}, BotLink.Compression.AUTO);
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, slow)) {
            acceptAll(s);
            FakeBotServer.Conn c = s.next();
            Channel ch = link.open(open("Hal"));
            c.take();
            ch.out().write(new byte[] {0, 1, 67});
            ch.out().flush();
            c.closed(ch.id(), Wire.CLOSED_BY_SERVER);
            assertEquals(Channel.End.CLOSED_BY_SERVER, ch.ended().get(5, TimeUnit.SECONDS));
            assertThrows(IOException.class, () -> ch.out().write(1));
            ch.close();
            c.batch(1);
            assertEquals(null, c.frames.poll(500, TimeUnit.MILLISECONDS), "no DATA and no CLOSE on the closed id");
        }
    }

    /** Liveness checks quick enough for a test. */
    private static BotLink.Options quick() {
        return options()
                .liveness(new BotLink.Liveness(
                        Duration.ofMillis(100), Duration.ofSeconds(1), Duration.ofSeconds(1), Duration.ofSeconds(1)));
    }

    @Test
    void a_pool_of_one_link_connects_a_new_one_after_its_link_dies_mid_use() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                LinkPool pool = new LinkPool(s.uri(), SESSION, options(), 1)) {
            acceptAll(s);
            Channel a = pool.open(open("Ann"));
            FakeBotServer.Conn first = s.next();
            first.take();
            first.drop();
            assertEquals(Channel.End.LINK_LOST, a.ended().get(5, TimeUnit.SECONDS));
            Channel b = pool.open(open("Ben"));
            FakeBotServer.Conn second = s.next();
            assertEquals("Ben", FakeBotServer.Open.of(second.take()).username());
            assertTrue(b.link() != a.link());
            assertEquals(1, pool.links());
        }
    }

    @Test
    void a_link_whose_bytes_arrive_but_whose_pongs_do_not_is_lost_and_replaced() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                LinkPool pool = new LinkPool(s.uri(), SESSION, quick(), 1)) {
            acceptAll(s);
            s.deafLinks.set(1);
            Channel a = pool.open(open("Cid"));
            FakeBotServer.Conn first = s.next();
            Thread feeder = Thread.ofVirtual().start(() -> {
                try {
                    while (true) {
                        first.data(a.id(), new byte[] {1});
                        Thread.sleep(100);
                    }
                } catch (IOException | InterruptedException e) {
                    // the link went, or the test ended
                }
            });
            try {
                Throwable t = a.link().lost().get(10, TimeUnit.SECONDS);
                assertTrue(t.getMessage().startsWith("no PONG"), t.getMessage());
                assertEquals(Channel.End.LINK_LOST, a.ended().get(5, TimeUnit.SECONDS));
                Channel b = pool.open(open("Dot"));
                assertTrue(b.link().alive());
                assertTrue(s.next() != first, "on a new link");
            } finally {
                feeder.interrupt();
            }
        }
    }

    @Test
    void an_open_whose_opened_never_comes_loses_its_link_and_opens_on_a_new_one() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                LinkPool pool = new LinkPool(s.uri(), SESSION, quick(), 1)) {
            s.onFrame = (c, f) -> {
                if (!f.data() && f.type() == Wire.OPEN && s.conns.indexOf(c) > 0) {
                    c.opened(FakeBotServer.Open.of(f).channel(), 0, 64, 0);
                }
            };
            long start = System.nanoTime();
            Channel ch = pool.open(open("Eli"));
            assertEquals(2, s.conns.size(), "the first link's open went unanswered");
            assertTrue(System.nanoTime() - start < TimeUnit.SECONDS.toNanos(8), "long before the open timeout");
            assertEquals(64, ch.code());
        }
    }

    @Test
    void a_link_with_channels_open_and_no_data_on_any_is_lost() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, quick())) {
            acceptAll(s);
            Channel ch = link.open(open("Flo"));
            Throwable t = link.lost().get(10, TimeUnit.SECONDS);
            assertTrue(t.getMessage().startsWith("no DATA on any of 1 channels"), t.getMessage());
            assertEquals(Channel.End.LINK_LOST, ch.ended().get(5, TimeUnit.SECONDS));
        }
    }

    @Test
    void an_open_waiting_long_on_a_link_whose_channels_carry_data_keeps_the_link() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, quick())) {
            AtomicInteger opens = new AtomicInteger();
            s.onFrame = (c, f) -> {
                if (!f.data() && f.type() == Wire.OPEN && opens.getAndIncrement() == 0) {
                    c.opened(FakeBotServer.Open.of(f).channel(), 0, 64, 0);
                }
            };
            Channel ch = link.open(open("Hal"));
            FakeBotServer.Conn c = s.next();
            var _ = CompletableFuture.runAsync(() -> {
                try {
                    link.open(open("Ida"));
                } catch (IOException e) {
                    // ended with the link at the test's close
                }
            });
            for (int i = 0; i < 25; i++) {
                c.data(ch.id(), new byte[] {1});
                Thread.sleep(100);
            }
            assertTrue(
                    link.alive(),
                    "a slow login is no sign of a broken link: " + link.lost().getNow(null));
        }
    }

    @Test
    void a_link_that_answers_its_probes_and_carries_data_stays_up() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, quick())) {
            acceptAll(s);
            Channel ch = link.open(open("Gia"));
            FakeBotServer.Conn c = s.next();
            for (int i = 0; i < 30; i++) {
                c.data(ch.id(), new byte[] {1});
                Thread.sleep(100);
            }
            assertTrue(link.alive(), String.valueOf(link.lost().getNow(null)));
        }
    }

    @Test
    void closing_a_link_closes_each_channel_as_a_leaving_client_would() throws Exception {
        try (FakeBotServer s = new FakeBotServer()) {
            acceptAll(s);
            BotLink link = BotLink.connect(s.uri(), SESSION, options());
            FakeBotServer.Conn c = s.next();
            Channel a = link.open(open("Ada"));
            Channel b = link.open(open("Bo"));
            Channel d = link.open(open("Di"));
            for (int i = 0; i < 3; i++) {
                c.take();
            }
            b.close();
            Wire.Reader.Frame early = c.take();
            assertEquals(Wire.CLOSE, early.type());
            a.out().write(new byte[] {0, 1, 67});
            a.out().flush();
            link.close();
            assertTrue(c.take().data(), "what was written goes first");
            assertEquals(Wire.BATCH, c.take().type());
            assertEquals(a.id(), new Wire.In(c.take().payload()).uv(), "a CLOSE for each channel still open");
            assertEquals(d.id(), new Wire.In(c.take().payload()).uv());
            assertEquals(null, c.frames.poll(300, TimeUnit.MILLISECONDS), "none again for one closed already");
            assertEquals(Channel.End.CLOSED, a.ended().get(5, TimeUnit.SECONDS), "closed by this side, not lost");
            assertEquals(Channel.End.CLOSED, d.ended().get(5, TimeUnit.SECONDS));
            assertTrue(link.lost().get(5, TimeUnit.SECONDS) instanceof IOException);
        }
    }

    @Test
    void a_link_lost_abruptly_ends_its_channels_lost_and_sends_no_close() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, options())) {
            acceptAll(s);
            FakeBotServer.Conn c = s.next();
            Channel a = link.open(open("Ada"));
            c.take();
            c.send(new Wire.Out().uv(7).str("server stopping").control(Wire.ERROR));
            assertEquals(Channel.End.LINK_LOST, a.ended().get(5, TimeUnit.SECONDS), "held for a reattach");
            assertEquals(null, c.frames.poll(300, TimeUnit.MILLISECONDS), "no CLOSE");
        }
    }

    @Test
    void plaintext_goes_only_to_loopback_unless_allowed() throws Exception {
        for (String u : new String[] {"tcp://192.0.2.1:43594", "ws://192.0.2.1:43594/ws/kimchi-1"}) {
            long t0 = System.nanoTime();
            IOException e = assertThrows(IOException.class, () -> BotLink.connect(URI.create(u), SESSION, options()));
            assertTrue(e.getMessage().contains("in the clear"), e.getMessage());
            assertTrue(System.nanoTime() - t0 < TimeUnit.SECONDS.toNanos(1), "refused before any connect");
        }
        BotLink.Options anywhere = new BotLink.Options(
                        "t", Duration.ofMillis(300), Duration.ofSeconds(1), 5, false, x -> {}, BotLink.Compression.AUTO)
                .plaintextAnywhere(true);
        IOException tried = assertThrows(
                IOException.class, () -> BotLink.connect(URI.create("tcp://192.0.2.1:43594"), SESSION, anywhere));
        String why = tried.getMessage() == null ? "" : tried.getMessage();
        assertTrue(!why.contains("in the clear"), "connected, or tried to: " + tried);
        assertTrue(Pipe.plaintext(URI.create("ws://x/ws/1")) && Pipe.plaintext(URI.create("tcp://x:1")));
        assertTrue(!Pipe.plaintext(URI.create("wss://x/ws/1")) && !Pipe.plaintext(URI.create("tls://x:1")));
        assertTrue(Pipe.loopback(URI.create("tcp://localhost:1")) && Pipe.loopback(URI.create("ws://[::1]:1/")));
    }
}
