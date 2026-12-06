package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.staff.StaffRules;
import fastrsc.web.map.Feeds;
import fastrsc.web.map.StaffAuth;
import java.net.URI;
import java.net.http.WebSocket;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The staff character page's live view of a character, topic {@code staff/character} on the page's socket: refused to
 * a staff member without {@code character}, an owner and the public, whose map goes on beside it; the records, as
 * changes after the first, to one with it, none for invisible staff of a senior group; ended when the session's scope
 * loses {@code character}, the map on the same socket going on; and the staff row each subscription writes.
 */
class CharacterTopicTest {

    @TempDir
    Path dir;

    private WebFixture f;
    private TestFeed feed;
    private final List<Page> pages = new ArrayList<>();

    @BeforeEach
    void up() throws Exception {
        feed = new TestFeed();
        f = new WebFixture(dir, "map.worlds = 1=" + feed.address());
        f.operator.accounts().create("Owl", WebFixture.PASSWORD, "10.5.5.5");
        f.operator.accounts().setGroup("Owl", Integer.toString(StaffRules.PLAYER_MOD), false);
        f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
        f.operator.accounts().setGroup("Heron", "Admin", false);
        f.start();
        StaffEndpointsTest.character(f, "Wren");
        StaffEndpointsTest.character(f, "Heron");
        feed.send(Feeds.hello(1, "radium"));
        feed.send(Feeds.full(100, Feeds.player(0, 120, 648, "Wren", 0, 10),
                Feeds.player(1, 200, 1600, "Heron", Feeds.HIDDEN_STAFF, StaffRules.ADMIN)));
    }

    @AfterEach
    void down() {
        pages.forEach(Page::close);
        if (f != null) {
            f.close();
        }
        if (feed != null) {
            feed.close();
        }
    }

    private String cookie(String name) throws Exception {
        return WebFixture.cookie(WebFixture.token(f.login(name)));
    }

    /** How many {@code character_live} staff rows there are, and how many of them name {@code account}. */
    private List<String> audited(String account) throws Exception {
        return f.query("SELECT count(*), count(*) FILTER (WHERE a.username = '" + account + "') FROM staff_actions s"
                + " LEFT JOIN accounts a ON a.id = s.account_id WHERE s.action = 'staff_read'"
                + " AND s.detail ->> 'op' = 'character_live'");
    }

    private static final String WREN = "{\"realm\":\"radium\",\"name\":\"wren\"}";

    @Test
    void aModeratorIsSentTheCharacterAsItChangesAndEachSubscriptionIsAStaffRow() throws Exception {
        Page p = open(cookie("Kestrel"));
        p.sub(1, "map", "{}");
        p.sub(2, "staff/character", WREN);
        JsonNode first = p.next(2, "rec");
        Map<String, JsonNode> now = records(first.path("f"));
        assertEquals(1, now.get("world").asInt(), first.toString());
        assertEquals(120, now.get("x").asInt());
        assertEquals(648, now.get("y").asInt());
        assertEquals(0, now.get("floor").asInt());
        assertEquals(List.of("1 1"), audited("Wren"), "the subscription is a staff row naming the account");

        feed.send(Feeds.update(101, Feeds.player(0, 121, 648, "Wren", 0, 10)));
        JsonNode step = p.next(2, "rec");
        assertEquals(Map.of("x", 121), ints(step.path("u")), "a step sends the tile's x alone: " + step);

        feed.send(Feeds.removed(102, 0));
        JsonNode gone = p.next(2, "rec");
        assertTrue(gone.path("r").size() >= 10 && gone.path("u").isEmpty(), "logged out: every record gone: " + gone);

        feed.send(Feeds.update(103, Feeds.player(4, 130, 650, "Wren", 0, 10)));
        assertEquals(130, records(p.next(2, "rec").path("u")).get("x").asInt(), "a login shows up in place");
        assertTrue(p.binaries.get() > 0, "the map's frames beside it");

        Page again = open(cookie("Kestrel"));
        again.sub(7, "staff/character", WREN);
        again.next(7, "rec");
        assertEquals(List.of("2 2"), audited("Wren"), "each subscription is a row of its own");
    }

    @Test
    void anyoneWithoutCharacterIsRefusedAndTheirMapGoesOn() throws Exception {
        for (String who : new String[] {"Owl", "Wren", null}) {
            Page p = open(who == null ? null : cookie(who));
            p.sub(1, "map", "{}");
            p.sub(2, "staff/character", WREN);
            JsonNode err = p.next(2, "err");
            assertEquals(403, err.path("code").asInt(), who + ": " + err);
            p.next(1, "worlds");
            int before = p.binaries.get();
            feed.send(Feeds.update(101 + pages.size(), Feeds.player(0, 120 + pages.size(), 648, "Wren", 0, 10)));
            WebFixture.eventually(() -> p.binaries.get() > before, 5_000, who + "'s map goes on");
        }
        assertEquals("1", audited("Wren").getFirst().split(" ")[0],
                "the Player Moderator's refusal is a staff row; the owner and the public ask no staff read");
        Page p = open(cookie("Kestrel"));
        p.sub(3, "staff/character", "{\"realm\":\"radium\",\"name\":\"nobody\"}");
        assertEquals(404, p.next(3, "err").path("code").asInt(), "no such character");
        p.sub(4, "staff/character", "{\"realm\":\"nowhere\",\"name\":\"wren\"}");
        assertEquals(404, p.next(4, "err").path("code").asInt(), "no such realm");
        p.sub(5, "staff/character", "{\"realm\":\"radium\"}");
        assertEquals(400, p.next(5, "err").path("code").asInt());
    }

    @Test
    void invisibleSeniorStaffAreNotShown() throws Exception {
        Page mod = open(cookie("Kestrel"));
        mod.sub(1, "staff/character", "{\"realm\":\"radium\",\"name\":\"heron\"}");
        assertEquals(0, mod.next(1, "rec").path("f").size(), "a Moderator is sent no records of a hidden Admin");
        Page admin = open(cookie("Heron"));
        admin.sub(1, "staff/character", "{\"realm\":\"radium\",\"name\":\"heron\"}");
        assertEquals(1, records(admin.next(1, "rec").path("f")).get("floor").asInt(), "an Admin sees itself");
    }

    @Test
    void aScopeThatLosesCharacterEndsTheSubscriptionAndTheMapSubscribesAgain() throws Exception {
        String kestrel = cookie("Kestrel");
        Page p = open(kestrel);
        p.sub(1, "map", "{}");
        p.sub(2, "staff/character", WREN);
        p.next(2, "rec");
        p.next(1, "worlds");
        f.operator.accounts().setGroup("Kestrel", Integer.toString(StaffRules.PLAYER_MOD), false);
        f.web.map().context().getBean(StaffAuth.class).revalidate();
        JsonNode session = p.nextConnection("session");
        assertEquals(2, p.sessions.get(), "the session is told again, in its new scope: " + session);
        assertEquals(403, p.next(2, "err").path("code").asInt(), "the capability went");
        assertEquals(503, p.next(1, "err").path("code").asInt(), "the map is to be subscribed again, in the new scope");
        p.sub(1, "map", "{}");
        p.next(1, "worlds");
        assertNull(p.closed, "the socket stays open");
    }

    /**
     * A viewer whose group no longer reads characters, with no change of scope to tell the page (what a group may do
     * changed): the asking again a while on refuses it, the records sent meanwhile. Each asking is a staff row.
     */
    @Test
    void aSubscriptionIsAuthorisedAgainAWhileOn() throws Exception {
        f.web.map().context().getBean(CharacterTopic.class).authorisedForNanos = 0;
        Page p = open(cookie("Kestrel"));
        p.sub(2, "staff/character", WREN);
        p.next(2, "rec");
        feed.send(Feeds.update(101, Feeds.player(0, 121, 648, "Wren", 0, 10)));
        assertEquals(121, ints(p.next(2, "rec").path("u")).get("x"), "the records go on while it is asked again");
        WebFixture.eventually(() -> {
            try {
                return !audited("Wren").equals(List.of("1 1"));
            } catch (Exception e) {
                return false;
            }
        }, 10_000, "asked again");
        f.operator.accounts().setGroup("Kestrel", Integer.toString(StaffRules.PLAYER_MOD), false);
        for (int t = 102; !p.ended(2) && t < 140; t++) {
            feed.send(Feeds.update(t, Feeds.player(0, 120 + t % 2, 648, "Wren", 0, 10)));
            Thread.sleep(100);
        }
        assertEquals(403, p.next(2, "err").path("code").asInt(), "refused once the group no longer reads characters");
    }

    private static Map<String, JsonNode> records(JsonNode pairs) {
        Map<String, JsonNode> out = new HashMap<>();
        pairs.forEach(kv -> out.put(kv.get(0).asString(), kv.get(1)));
        return out;
    }

    private static Map<String, Integer> ints(JsonNode pairs) {
        Map<String, Integer> out = new HashMap<>();
        records(pairs).forEach((k, v) -> out.put(k, v.asInt()));
        return out;
    }

    private Page open(@Nullable String cookie) throws Exception {
        Page p = new Page();
        WebSocket.Builder b = f.http.newWebSocketBuilder();
        if (cookie != null) {
            b.header("Cookie", cookie);
        }
        p.ws = b.buildAsync(URI.create("ws://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/api/ws"), p)
                .get(10, TimeUnit.SECONDS);
        pages.add(p);
        p.nextConnection("session");
        return p;
    }

    /** A page's socket: its text frames, its binary frames counted. */
    private static final class Page implements WebSocket.Listener {
        final BlockingQueue<JsonNode> texts = new LinkedBlockingQueue<>();
        /** Frames read and not yet matched, in the order they came. */
        private final List<JsonNode> unread = new ArrayList<>();
        final AtomicInteger binaries = new AtomicInteger();
        final AtomicInteger sessions = new AtomicInteger();
        volatile @Nullable String closed;
        @Nullable WebSocket ws;
        private final StringBuilder text = new StringBuilder();

        void sub(int id, String topic, String args) throws Exception {
            Objects.requireNonNull(ws)
                    .sendText("{\"op\":\"sub\",\"id\":" + id + ",\"topic\":\"" + topic + "\",\"args\":" + args + "}", true)
                    .get(5, TimeUnit.SECONDS);
        }

        /** The next frame of subscription {@code s} of event {@code e}, its data; others before it skipped. */
        JsonNode next(int s, String e) throws InterruptedException {
            return next(n -> n.path("s").asInt(-1) == s && n.path("e").asString().equals(e), s + " " + e);
        }

        /** Whether subscription {@code s} was ended, of the frames come so far. */
        boolean ended(int s) {
            texts.drainTo(unread);
            return unread.stream().anyMatch(n -> n.path("s").asInt(-1) == s && n.path("e").asString().equals("err"));
        }

        /** The next connection-level frame of event {@code e}, its data. */
        JsonNode nextConnection(String e) throws InterruptedException {
            return next(n -> !n.has("s") && n.path("e").asString().equals(e), e);
        }

        private JsonNode next(java.util.function.Predicate<JsonNode> which, String what) throws InterruptedException {
            long until = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
            for (int i = 0; ; i++) {
                if (i == unread.size()) {
                    JsonNode n = texts.poll(100, TimeUnit.MILLISECONDS);
                    if (n != null) {
                        unread.add(n);
                    } else if (System.nanoTime() > until) {
                        break;
                    }
                    i--;
                    continue;
                }
                if (which.test(unread.get(i))) {
                    return unread.remove(i).path("d");
                }
            }
            throw new AssertionError("no " + what + " frame" + (closed != null ? "; closed " + closed : ""));
        }

        @Override
        public @Nullable CompletionStage<?> onText(WebSocket w, CharSequence data, boolean last) {
            text.append(data);
            if (last) {
                JsonNode n = WebFixture.MAPPER.readTree(text.toString());
                if (!n.has("s") && n.path("e").asString().equals("session")) {
                    sessions.incrementAndGet();
                }
                texts.add(n);
                text.setLength(0);
            }
            w.request(1);
            return null;
        }

        @Override
        public @Nullable CompletionStage<?> onBinary(WebSocket w, ByteBuffer data, boolean last) {
            if (last) {
                binaries.incrementAndGet();
            }
            w.request(1);
            return null;
        }

        @Override
        public @Nullable CompletionStage<?> onClose(WebSocket w, int code, String reason) {
            closed = code + " " + reason;
            return null;
        }

        void close() {
            if (ws != null) {
                ws.abort();
            }
        }
    }
}
