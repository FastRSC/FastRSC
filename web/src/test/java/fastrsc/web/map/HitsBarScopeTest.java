package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.TimeUnit;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.stream.Viewer;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * What each audience is sent of a player's hits: staff every player's exact hits and max hits, an owner its own
 * characters' too; the public, and an owner for every other player, only the bar's steps ({@link PublicScope#barStep})
 * and only while the game's client draws the bar, for {@link FeedWorld#BAR_SHOWN_MS} after a hit, never the max hits,
 * and a patch only when the steps change.
 */
class HitsBarScopeTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String LOOK_OWNER = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";
    private static final String LOOK_TOWNIE = "1,2,4,0,0,0,0,0,0,0,0,0|2,8,14,0";
    private static final int HP = WorldWire.HP;
    private static final int MAX_HP = WorldWire.MAX_HP;
    private static final int DMG = WorldWire.DMG;
    private static final int DMG_TICK = WorldWire.DMG_TICK;

    private final FeedWorld world = new FeedWorld(1);
    private final WorldHub hub = new WorldHub(List.of(world), ViewScope.PUBLIC, MAPPER);

    private void publish(long readMs, String frame) {
        hub.publish(world, world.apply(MAPPER.readTree(frame), readMs));
    }

    private static String player(int key, int x, String name, String look) {
        return "[" + key + ",0," + x + ",652,\"" + name + "\",2,null,99,99,90,\"" + look
                + "\",null,null,null,null,null,null,null,null,10]";
    }

    /** A delta at {@code tick} of the players' patches given, each {@code [key, column, value, ...]}. */
    private static String patches(long tick, String... patches) {
        return "{\"e\":\"tick\",\"d\":{\"tick\":" + tick + ",\"players\":{\"p\":[" + String.join(",", patches) + "]}}}";
    }

    /** Owner at key 0, owned by the owner's session; Townie at key 1, owned by nobody; both at 99 of 99 hits. */
    private void start() {
        publish(
                1_000,
                "{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"columns\":"
                        + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}");
        publish(
                1_000,
                "{\"e\":\"tick\",\"d\":{\"tick\":100,\"full\":true,\"players\":{\"u\":["
                        + player(0, 130, "Owner", LOOK_OWNER) + "," + player(1, 133, "Townie", LOOK_TOWNIE) + "]}}}");
    }

    /**
     * A viewer's player rows, by their appearance, rebuilt from its world frames, a session's own layer's over the
     * public's, and its frames' patches.
     */
    private static final class Seen {
        final java.util.concurrent.BlockingQueue<String> sent;
        final openrsc.livemap.stream.StreamClient client;
        final Map<Long, List<@Nullable Object>> rows = new LinkedHashMap<>();
        final Map<Long, List<@Nullable Object>> own = new LinkedHashMap<>();
        /** Each world frame's player patches, as sent. */
        final List<JsonNode> patches = new ArrayList<>();

        Seen(Viewer viewer) {
            this.sent = viewer.sent;
            this.client = viewer.client;
        }

        Seen(LayerViewer viewer) {
            this.sent = viewer.sent;
            this.client = viewer.client;
        }

        /** Reads every frame sent within 300 ms of the last. */
        Seen read() throws InterruptedException {
            for (String f; (f = sent.poll(300, TimeUnit.MILLISECONDS)) != null; ) {
                JsonNode n = MAPPER.readTree(f);
                switch (n.get("e").asString()) {
                    case "world" -> apply(n.get("d"), rows);
                    case "own" -> apply(n.get("d"), own);
                    default -> {}
                }
            }
            return this;
        }

        private void apply(JsonNode d, Map<Long, List<@Nullable Object>> rows) {
            if (d.path("full").asBoolean()) {
                rows.clear();
            }
            JsonNode c = d.path("players");
            for (JsonNode row : c.path("u")) {
                List<@Nullable Object> r = new ArrayList<>();
                row.forEach(v -> r.add(value(v)));
                rows.put(row.get(0).asLong(), r);
            }
            for (JsonNode p : c.path("p")) {
                patches.add(p);
                List<@Nullable Object> r = rows.get(p.get(0).asLong());
                assertNotNull(r, "a patch of a row not sent: " + p);
                for (int k = 1; k + 1 < p.size(); k += 2) {
                    while (r.size() <= p.get(k).asInt()) {
                        r.add(null);
                    }
                    r.set(p.get(k).asInt(), value(p.get(k + 1)));
                }
            }
            for (JsonNode r : c.path("r")) {
                rows.remove(r.asLong());
            }
        }

        /** The column of the player whose look is {@code look}; null when it has none. */
        @Nullable
        Object col(String look, int col) {
            Map<Long, List<@Nullable Object>> shown = new LinkedHashMap<>(rows);
            shown.putAll(own);
            for (List<@Nullable Object> r : shown.values()) {
                if (r.size() > WorldWire.LOOK && look.equals(r.get(WorldWire.LOOK))) {
                    return col < r.size() ? r.get(col) : null;
                }
            }
            throw new AssertionError("no player " + look + ": " + rows);
        }

        /** The patches since the last call that changed {@code col}. */
        List<JsonNode> patchesOf(int col) {
            List<JsonNode> out = new ArrayList<>();
            for (JsonNode p : patches) {
                for (int k = 1; k + 1 < p.size(); k += 2) {
                    if (p.get(k).asInt() == col) {
                        out.add(p);
                    }
                }
            }
            patches.clear();
            return out;
        }

        private static @Nullable Object value(JsonNode v) {
            return v.isNull() ? null : v.isString() ? v.asString() : v.asLong();
        }
    }

    private Seen anonymous() throws InterruptedException {
        Seen s = new Seen(new Viewer(false));
        hub.join(Subs.of(s.client), null, WorldHub.FIRST);
        return s.read();
    }

    private Seen owner() throws InterruptedException {
        Seen s = new Seen(new LayerViewer());
        hub.joinOwner(Subs.of(s.client), "own", Set.of("owner"), WorldHub.FIRST);
        return s.read();
    }

    private Seen staff() throws InterruptedException {
        Seen s = new Seen(new Viewer(true));
        hub.join(Subs.of(s.client), "token", WorldHub.FIRST);
        return s.read();
    }

    /** Asserts what each viewer holds of {@code look}'s hits: {@code bar} steps without max hits, or exact. */
    private static void bar(@Nullable Long bar, String look, Seen... viewers) {
        for (Seen s : viewers) {
            assertEquals(bar, s.col(look, HP), look + "'s bar's steps");
            assertNull(s.col(look, MAX_HP), look + "'s max hits are not sent");
        }
    }

    private static void exact(long hp, String look, Seen... viewers) {
        for (Seen s : viewers) {
            assertEquals(hp, s.col(look, HP), look + "'s hits");
            assertEquals(99L, s.col(look, MAX_HP), look + "'s max hits");
        }
    }

    @Test
    void theBarStepsAreTheClientsThirtiethsClamped() {
        assertEquals(30L, PublicScope.barStep(99L, 99L));
        assertEquals(26L, PublicScope.barStep(89L, 99L), "89 * 30 / 99, cut as the client cuts it");
        assertEquals(0L, PublicScope.barStep(3L, 99L));
        assertEquals(30L, PublicScope.barStep(120L, 99L), "boosted hits fill the bar");
        assertEquals(0L, PublicScope.barStep(-1L, 99L));
        assertNull(PublicScope.barStep(null, 99L));
        assertNull(PublicScope.barStep(10L, 0L));
    }

    @Test
    void eachAudienceIsSentTheHitsItsViewersMaySee() throws Exception {
        start();
        Seen anon = anonymous();
        Seen own = owner();
        Seen staff = staff();
        bar(null, LOOK_TOWNIE, anon, own);
        bar(null, LOOK_OWNER, anon);
        exact(99, LOOK_OWNER, own, staff);
        exact(99, LOOK_TOWNIE, staff);

        // Townie takes 10, read at 1.64 s: the bar shows, 89 * 30 / 99 = 26 steps, with its splat.
        publish(1_640, patches(101, "[1," + HP + ",89," + DMG + ",10," + DMG_TICK + ",101]"));
        anon.read();
        own.read();
        staff.read();
        bar(26L, LOOK_TOWNIE, anon, own);
        assertEquals(10L, anon.col(LOOK_TOWNIE, DMG), "the hit's damage: the splat every player near it sees");
        assertEquals(101L, anon.col(LOOK_TOWNIE, DMG_TICK));
        exact(89, LOOK_TOWNIE, staff);
        anon.patchesOf(HP);
        own.patchesOf(HP);

        // Two hits' worth of eating and regeneration within the same step: nothing for the public or another owner.
        publish(2_280, patches(102, "[1," + HP + ",88]"));
        publish(2_920, patches(103, "[1," + HP + ",86]"));
        assertEquals(List.of(), anon.read().patchesOf(HP), "a change the bar does not show");
        assertEquals(List.of(), own.read().patchesOf(HP));
        exact(86, LOOK_TOWNIE, staff.read());

        // A viewer that comes 1.28 s after the hit: the bar, and the hit's tick the page times it by; not its splat.
        Seen late = anonymous();
        bar(26L, LOOK_TOWNIE, late);
        assertNull(late.col(LOOK_TOWNIE, DMG), "the splat is over");
        assertEquals(101L, late.col(LOOK_TOWNIE, DMG_TICK));

        // Down a step, still within the 4 s: a patch to 25.
        publish(3_560, patches(104, "[1," + HP + ",85]"));
        assertEquals(1, anon.read().patchesOf(HP).size());
        assertEquals(1, own.read().patchesOf(HP).size());
        bar(25L, LOOK_TOWNIE, anon, own);

        // The Owner steps at 5.7 s, 4.06 s after the hit: the bar is gone, so are the hits, though Townie's are as they
        // were.
        publish(5_000, patches(105, "[0,2,131]"));
        bar(25L, LOOK_TOWNIE, anon.read(), own.read());
        publish(5_700, patches(106, "[0,2,132]"));
        bar(null, LOOK_TOWNIE, anon.read(), own.read());
        assertEquals(1, anon.patchesOf(HP).size(), "the bar's going, at its time");
        own.patchesOf(HP);

        // Hits that change with no bar are not sent; staff and the owner of its own character are sent them exactly.
        publish(6_400, patches(107, "[1," + HP + ",40]", "[0," + HP + ",50]"));
        assertEquals(List.of(), anon.read().patchesOf(HP), "a change of hits without a bar");
        assertEquals(1, own.read().patchesOf(HP).size(), "the owner's own character's only");
        exact(40, LOOK_TOWNIE, staff.read());
        exact(50, LOOK_OWNER, own, staff);
        bar(null, LOOK_TOWNIE, own);
        Seen after = anonymous();
        bar(null, LOOK_TOWNIE, after);
        bar(null, LOOK_OWNER, after);
        assertNull(after.col(LOOK_TOWNIE, DMG_TICK), "nothing left of the hit");

        // The Owner is hit: its owner and staff see 49 of 99, everyone else its bar of 14 steps.
        publish(7_040, patches(108, "[0," + HP + ",49," + DMG + ",1," + DMG_TICK + ",108]"));
        exact(49, LOOK_OWNER, own.read(), staff.read());
        bar(14L, LOOK_OWNER, anon.read(), after.read());
        assertTrue(anon.patchesOf(MAX_HP).isEmpty(), "no max hits, ever");
    }

    @Test
    void aPlayerHitWhileHiddenComesBackWithoutItsBar() throws Exception {
        start();
        Seen anon = anonymous();
        // Townie steps into the wilderness, is hit there, and steps out within the bar's time.
        publish(1_640, patches(101, "[1,18,1]"));
        anon.read();
        assertEquals(1, anon.rows.size(), "Townie is not sent in the wilderness");
        publish(2_280, patches(102, "[1," + HP + ",50," + DMG + ",49," + DMG_TICK + ",102]"));
        publish(2_920, patches(103, "[1,18,null]"));
        anon.read();
        bar(null, LOOK_TOWNIE, anon);
        assertNull(anon.col(LOOK_TOWNIE, DMG_TICK), "the hit came while it was hidden");
        publish(3_560, patches(104, "[1," + HP + ",20]"));
        assertEquals(List.of(), anon.read().patchesOf(HP), "nor a bar for a change of hits after it");
    }

    /**
     * A full snapshot that brings a hit from frames the audience was not sent: no bar for it, neither as it comes nor
     * at a change of hits after it, and the next hit's bar in full, though it leaves the steps where they were.
     */
    @Test
    void aHitAFullSnapshotBringsGivesNoBarButTheNextHitDoes() throws Exception {
        start();
        Seen anon = anonymous();
        publish(
                1_640,
                "{\"e\":\"tick\",\"d\":{\"tick\":102,\"full\":true,\"players\":{\"u\":["
                        + player(0, 130, "Owner", LOOK_OWNER) + ",[1,0,133,652,\"Townie\",2,null,50,99,90,\""
                        + LOOK_TOWNIE + "\",null,49,101,null,null,null,null,null,10]]}}}");
        anon.read();
        bar(null, LOOK_TOWNIE, anon);
        assertNull(anon.col(LOOK_TOWNIE, DMG_TICK), "the hit in the frames it was not sent");
        anon.patchesOf(HP);

        publish(2_280, patches(103, "[1," + HP + ",60]"));
        assertEquals(List.of(), anon.read().patchesOf(HP), "a change of hits after that hit");

        // A miss leaves 60 of 99 at 18 steps: its bar, in full.
        publish(2_920, patches(104, "[1," + DMG + ",0," + DMG_TICK + ",104]"));
        anon.read();
        bar(18L, LOOK_TOWNIE, anon);
        assertEquals(104L, anon.col(LOOK_TOWNIE, DMG_TICK));
    }
}
