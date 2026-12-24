package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;

import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.HostedGenerator;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.view.PlayerView;
import fastrsc.server.view.ViewSeed;
import java.io.IOException;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;

/**
 * A world's owner taps (docs/2026-11-24-world-map.md §7.5): what a viewer is handed, when, and that no client is sent a
 * byte otherwise. A deliberate deviation (design §2, D-map-link).
 */
class OwnTapsTest {

    private static final int CUSTOM = 10010;
    private static final int R235 = 235;
    private static final int R203 = 203;

    private TapWorld w;

    @AfterEach
    void close() {
        if (w != null) {
            w.taps.close();
        }
    }

    private TapWorld world() throws IOException {
        w = new TapWorld("uranium.conf");
        return w;
    }

    private static TapWorld.Page watch(TapWorld w, int world, String... names) {
        TapWorld.Page page = new TapWorld.Page();
        OwnTaps.Viewer v = new OwnTaps.Viewer(page);
        v.set(world, names);
        w.taps.due(v);
        page.viewer = v;
        return page;
    }

    private static void ask(TapWorld w, TapWorld.Page page, int world, String... names) {
        page.viewer.set(world, names);
        w.taps.due(page.viewer);
    }

    /**
     * Each player of each family is sent the same bytes each tick whether or not it is tapped; a tapped character's
     * viewers are handed what its outbox gave its connection, before any ISAAC encoding, one copy for all of them.
     */
    @Test
    void a_tap_changes_no_byte_sent_and_copies_each_flush_once() throws Exception {
        TapWorld tapped = world();
        TapWorld plain = new TapWorld("uranium.conf");
        try {
            Player[] a = crowd(tapped);
            Player[] b = crowd(plain);
            TapWorld.Page one = watch(tapped, 1, "Alpha", "Bravo", "Charlie");
            TapWorld.Page two = watch(tapped, 1, "alpha");
            for (int t = 0; t < 6; t++) {
                for (TapWorld x : new TapWorld[] {tapped, plain}) {
                    Player[] ps = x == tapped ? a : b;
                    x.step(ps[0], ps[0].x + 1, ps[0].y, 2);
                    x.step(ps[1], ps[1].x, ps[1].y + (t % 2 == 0 ? 1 : -1), 4);
                    ps[2].actionBubble = 10 + t;
                }
                tapped.tick();
                plain.tick();
                for (int i = 0; i < a.length; i++) {
                    assertArrayEquals(plain.sent.get(b[i]), tapped.sent.get(a[i]), "player " + i + " tick " + t);
                }
            }
            int seeds = 0;
            byte[] lastAlpha = null;
            for (TapWorld.Own f; (f = one.poll(200)) != null; ) {
                if (f.kind() == OwnTaps.SEED) {
                    seeds++;
                } else if (f.kind() == OwnTaps.BYTES && f.slot() == 0) {
                    lastAlpha = f.payload();
                }
            }
            assertEquals(3, seeds);
            assertArrayEquals(tapped.sent.get(a[0]), lastAlpha, "a custom client's bytes have no cipher");
            byte[] twoLast = null;
            for (TapWorld.Own f; (f = two.poll(200)) != null; ) {
                if (f.kind() == OwnTaps.BYTES) {
                    twoLast = f.payload();
                }
            }
            assertSame(lastAlpha, twoLast, "one copy a flush");
        } finally {
            plain.taps.close();
        }
    }

    private static Player[] crowd(TapWorld w) {
        Player a = w.join("Alpha", 1, 120, 648, CUSTOM);
        Player b = w.join("Bravo", 2, 121, 649, R235);
        Player c = w.join("Charlie", 3, 122, 650, R203);
        w.npc(0, 11, 124, 648);
        return new Player[] {a, b, c};
    }

    /** A tap starts with a seed of the view after that tick's flush, then the next ticks' bytes. */
    @Test
    void a_tap_is_a_seed_then_each_ticks_bytes() throws Exception {
        TapWorld w = world();
        Player p = w.join("Alpha", 1, 120, 648, CUSTOM);
        w.tick();
        TapWorld.Page page = watch(w, 1, "Alpha");
        w.tick();
        TapWorld.Own seed = page.next();
        assertEquals(OwnTaps.SEED, seed.kind());
        assertEquals(0, seed.slot());
        assertArrayEquals(ViewSeed.of(w.world, p, w.state.apply(p)), seed.payload());
        w.step(p, 121, 648, 2);
        w.tick();
        TapWorld.Own bytes = page.next();
        assertEquals(OwnTaps.BYTES, bytes.kind());
        assertArrayEquals(w.sent.get(p), bytes.payload());
    }

    /** A name asked for before the character is online is tapped once it is, and ended when it leaves. */
    @Test
    void a_name_waits_for_its_character_and_ends_with_it() throws Exception {
        TapWorld w = world();
        TapWorld.Page page = watch(w, 1, null, "Alpha");
        w.tick();
        assertNull(page.poll(100));
        Player p = w.join("Alpha", 1, 120, 648, CUSTOM);
        w.tick();
        TapWorld.Own seed = page.next();
        assertEquals(OwnTaps.SEED, seed.kind());
        assertEquals(1, seed.slot());
        w.leave(p);
        w.tick();
        TapWorld.Own end = page.next();
        assertEquals(OwnTaps.ENDED, end.kind());
        assertEquals(1, end.slot());
        assertNull(p.out.tap);
        assertEquals(0, w.taps.tapped());
        Player again = w.join("Alpha", 1, 120, 648, CUSTOM);
        w.tick();
        assertEquals(OwnTaps.SEED, page.next().kind(), "tapped again when back");
        assertNotNull(again.out.tap);
    }

    /** An INTEREST without the name, a WATCH of another world and a link gone each end the stream, and untap it. */
    @Test
    void a_tap_ends_when_it_is_no_longer_asked_for() throws Exception {
        TapWorld w = world();
        Player p = w.join("Alpha", 1, 120, 648, CUSTOM);
        w.join("Bravo", 2, 121, 648, CUSTOM);
        TapWorld.Page page = watch(w, 1, "Alpha", "Bravo");
        w.tick();
        assertEquals(OwnTaps.SEED, page.next().kind());
        assertEquals(OwnTaps.SEED, page.next().kind());
        ask(w, page, 1, null, "Bravo");
        w.tick();
        TapWorld.Own end = next(page, OwnTaps.ENDED);
        assertEquals(0, end.slot());
        assertNull(p.out.tap);
        ask(w, page, 2, null, "Bravo");
        w.tick();
        assertEquals(1, next(page, OwnTaps.ENDED).slot());
        assertEquals(0, w.taps.tapped());
        ask(w, page, 1, "Alpha");
        w.tick();
        next(page, OwnTaps.SEED);
        page.viewer.gone();
        w.taps.due(page.viewer);
        w.tick();
        assertEquals(0, next(page, OwnTaps.ENDED).slot());
        assertEquals(0, w.taps.tapped());
    }

    /** A viewer's reseed seeds each of its streams again, and the others' not. */
    @Test
    void a_reseed_seeds_that_viewer_again() throws Exception {
        TapWorld w = world();
        w.join("Alpha", 1, 120, 648, CUSTOM);
        TapWorld.Page one = watch(w, 1, "Alpha");
        TapWorld.Page two = watch(w, 1, "Alpha");
        w.tick();
        assertEquals(OwnTaps.SEED, one.next().kind());
        assertEquals(OwnTaps.SEED, two.next().kind());
        one.viewer.reseed();
        w.taps.due(one.viewer);
        w.tick();
        next(one, OwnTaps.SEED);
        for (TapWorld.Own f; (f = two.poll(200)) != null; ) {
            assertEquals(OwnTaps.BYTES, f.kind());
        }
    }

    /** A character's tick past the tap's bound is not handed over: its viewers are seeded again instead. */
    @Test
    void a_tick_past_the_bound_is_a_reseed() throws Exception {
        TapWorld w = world();
        Player p = w.join("Alpha", 1, 120, 648, CUSTOM);
        TapWorld.Page page = watch(w, 1, "Alpha");
        w.tick();
        assertEquals(OwnTaps.SEED, page.next().kind());
        for (int i = 0; i < 20; i++) {
            p.out.send(new Outbound.Built(48, new byte[60_000]));
        }
        w.tick();
        TapWorld.Own f = page.next();
        assertEquals(OwnTaps.SEED, f.kind(), "the overflowed tick's bytes are dropped");
        assertNull(page.poll(100));
    }

    /**
     * A session attached beside the first leaves the stream as it is; where the first goes and the attached one is first,
     * as {@code GameServer.detached} hands it over, the stream is that session's, seeded afresh from its view at the
     * cleanup, the tick's bytes dropped, then its bytes.
     */
    @Test
    void a_promoted_session_is_seeded_afresh() throws Exception {
        TapWorld w = world();
        Player p = w.join("Alpha", 1, 120, 648, CUSTOM);
        w.join("Bravo", 2, 121, 649, CUSTOM);
        TapWorld.Page page = watch(w, 1, "Alpha");
        w.tick();
        assertEquals(OwnTaps.SEED, page.next().kind());
        Outbox first = p.out;
        Player.Attached beside = new Player.Attached(null, new Outbox(), new PlayerView());
        beside.view.reset();
        p.attached.add(beside);
        w.step(p, 121, 648, 2);
        w.update();
        beside.out.take();
        w.cleanup();
        TapWorld.Own bytes = page.next();
        assertEquals(OwnTaps.BYTES, bytes.kind());
        assertArrayEquals(w.sent.get(p), bytes.payload(), "the first session's bytes");
        assertNull(beside.out.tap);

        p.attached.remove(0);
        p.out = beside.out;
        p.view = beside.view;
        w.step(p, 122, 648, 2);
        w.tick();
        TapWorld.Own seed = page.next();
        assertEquals(OwnTaps.SEED, seed.kind(), "the promoted session's view is seeded, its tick's bytes dropped");
        assertArrayEquals(ViewSeed.of(w.world, p, w.state.apply(p)), seed.payload());
        assertNull(first.tap);
        assertNotNull(p.out.tap);
        w.step(p, 123, 648, 2);
        w.tick();
        bytes = page.next();
        assertEquals(OwnTaps.BYTES, bytes.kind());
        assertArrayEquals(w.sent.get(p), bytes.payload(), "the promoted session's bytes");
        assertNull(page.poll(100));
    }

    /**
     * A seat first, which is sent no client's bytes, ends the stream and is never seeded, a reseed asked or not; a
     * client's session first again is seeded and streamed.
     */
    @Test
    void a_seat_as_first_session_ends_the_stream_until_a_client_is_first() throws Exception {
        TapWorld w = world();
        Player p = w.join("Alpha", 1, 120, 648, CUSTOM);
        TapWorld.Page page = watch(w, 1, "Alpha");
        w.tick();
        assertEquals(OwnTaps.SEED, page.next().kind());

        Outbox seat = new Outbox();
        seat.plain(Codecs.Framing.CUSTOM, HostedGenerator.INSTANCE);
        p.out = seat;
        p.view.keepNpcsOnly();
        p.hosted = true;
        p.viewNpcsOnly = true;
        w.step(p, 121, 648, 2);
        w.tick();
        TapWorld.Own end = page.next();
        assertEquals(OwnTaps.ENDED, end.kind());
        assertEquals(0, end.slot());
        assertNull(seat.tap, "a seat's outbox is not tapped");
        page.viewer.reseed();
        w.taps.due(page.viewer);
        w.step(p, 122, 648, 2);
        w.tick();
        assertNull(page.poll(100), "nothing while a seat is first");

        Outbox client = new Outbox();
        PlayerView view = new PlayerView();
        view.reset();
        p.out = client;
        p.view = view;
        p.hosted = false;
        p.viewNpcsOnly = false;
        w.tick();
        TapWorld.Own seed = page.next();
        assertEquals(OwnTaps.SEED, seed.kind());
        assertArrayEquals(ViewSeed.of(w.world, p, w.state.apply(p)), seed.payload());
        w.step(p, 123, 648, 2);
        w.tick();
        TapWorld.Own bytes = page.next();
        assertEquals(OwnTaps.BYTES, bytes.kind());
        assertArrayEquals(w.sent.get(p), bytes.payload());
    }

    /** A character asked for while a seat is its first session is seeded once a client's is. */
    @Test
    void a_seat_only_character_is_seeded_once_a_client_is_first() throws Exception {
        TapWorld w = world();
        Player p = w.join("Alpha", 1, 120, 648, CUSTOM);
        p.out.plain(Codecs.Framing.CUSTOM, HostedGenerator.INSTANCE);
        p.hosted = true;
        p.viewNpcsOnly = true;
        TapWorld.Page page = watch(w, 1, "Alpha");
        w.tick();
        w.tick();
        assertNull(page.poll(100));
        assertNull(p.out.tap);

        p.out = new Outbox();
        p.view = new PlayerView();
        p.view.reset();
        p.hosted = false;
        p.viewNpcsOnly = false;
        w.tick();
        TapWorld.Own seed = page.next();
        assertEquals(OwnTaps.SEED, seed.kind());
        assertArrayEquals(ViewSeed.of(w.world, p, w.state.apply(p)), seed.payload());
    }

    private static TapWorld.Own next(TapWorld.Page page, int kind) throws InterruptedException {
        for (;;) {
            TapWorld.Own f = page.next();
            if (f.kind() == kind) {
                return f;
            }
        }
    }
}
