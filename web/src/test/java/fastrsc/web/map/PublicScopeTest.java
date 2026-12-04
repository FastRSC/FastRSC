package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.Set;
import openrsc.gamedata.geometry.HiddenArea;
import openrsc.gamedata.world.CollisionMap;
import openrsc.livemap.stream.Viewer;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/** The public map's scope ({@link PublicScope}) through the hub, as anonymous viewers are sent it. */
class PublicScopeTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String HELLO_COLUMNS = MAPPER.writeValueAsString(FeedWorld.COLUMNS);
    private static final String LOOK = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";
    /**
     * What fastrsc's golden frames say that an anonymous viewer may not hear: names, typed lines, messages, and the
     * Man's dialogue line naming a player.
     */
    private static final List<String> GOLDEN_SECRETS = List.of(
            "Alpha", "Bravo", "Wilder", "Hider", "Staff", "Charlie", "Clan", "Hi all", "psst", "everyone", "Welcome");

    private static void publish(WorldHub hub, FeedWorld w, String frame) {
        hub.publish(w, w.apply(MAPPER.readTree(frame), 1_000));
    }

    private static String hello(int world) {
        return "{\"e\":\"hello\",\"d\":{\"world\":" + world + ",\"realm\":\"r\",\"name\":\"W" + world
                + "\",\"interval\":1,\"columns\":" + HELLO_COLUMNS + "}}";
    }

    /** A player row: key, position and name, the look {@code look}, of group 10 and the flags given. */
    private static String player(int key, int x, int z, String name, String look, int flags) {
        return "[" + key + ",0," + x + "," + z + ",\"" + name + "\",2,null,10,10,3,\"" + look
                + "\",null,null,null,null,null,null,null," + (flags == 0 ? "null" : flags) + ",10]";
    }

    @Test
    void everyGoldenFrameReachesAnAnonymousViewerFiltered() throws Exception {
        FeedWorld w = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(w), ViewScope.PUBLIC, MAPPER);
        AnonymousViewer anon = new AnonymousViewer(hub, GOLDEN_SECRETS);
        assertTrue(anon.nextWorld().path("full").asBoolean());
        List<String> lines = GoldenFramesTest.golden();
        publish(hub, w, lines.getFirst());
        publish(hub, w, lines.get(1));

        anon.nextWorld();
        assertEquals(2, anon.rows.get("players").size(), "Alpha and Bravo: not Wilder, Hider or invisible Staff");
        assertEquals(Set.of(0L), anon.rows.get("npcs").keySet(), "the Man outside the wilderness");
        assertEquals(Set.of(0L), anon.rows.get("ground").keySet());
        List<@Nullable Object> alpha = anon.rows.get("players").get(keyAt(anon, 120));
        assertEquals(
                Arrays.asList(0L, 120L, 648L, null, 4L, null, null, null, null, LOOK),
                alpha.subList(1, alpha.size()),
                "Alpha's place, facing and look; no name, no hits without a hit, no max hits, no combat level, nothing"
                        + " after the look");
        assertEquals(
                Arrays.asList(0L, 11L, 126L, 649L, "Man", 0L, null, 7L, 7L, 9L),
                anon.rows.get("npcs").get(0L));
        assertEquals(25L, anon.rows.get("ground").get(0L).get(19), "the amount");

        publish(hub, w, lines.get(2));
        publish(hub, w, lines.get(3));
        assertEquals(
                121L, anon.nextWorld().get("players").get("p").get(0).get(2).asLong(), "Alpha's step");
        publish(hub, w, lines.get(4));
        JsonNode t103 = anon.nextWorld();
        assertEquals(
                MAPPER.readTree("[[" + keyAt(anon, 125) + ",7,21,12,3,13,103,14,\"hello\",15,103]]"),
                t103.path("players").path("p"),
                "Bravo's hits as its bar shows them, 7 of 10 as 21 of 30, its splat and its dialogue line: " + t103);
        assertEquals(
                MAPPER.readTree("[[0,2,127]]"),
                t103.path("npcs").path("p"),
                "the Man's step, not its line naming Alpha: " + t103);
        assertEquals(127L, anon.rows.get("npcs").get(0L).get(2));
        for (String line : lines.subList(5, lines.size())) {
            publish(hub, w, line);
        }
        anon.nextWorld();
        anon.nextWorld();
        JsonNode t106 = anon.nextWorld();
        assertEquals(1, t106.get("players").get("r").size(), "Bravo logged out");
        assertEquals(1, anon.rows.get("players").size());
        assertEquals(0, anon.rows.get("npcs").size());
        JsonNode t107 = anon.nextWorld();
        assertEquals(1, t107.get("players").get("u").size(), "Delta logged in; Hider's and Staff's steps are not sent");
        assertEquals(2, anon.rows.get("players").size());
        JsonNode t110 = anon.nextWorld();
        assertEquals(
                MAPPER.readTree(
                        "{\"u\":[[2,10,132,652,null,null,null,null,null,null,null,null,null,null,null,null,null,"
                                + "null,null,3]]}"),
                t110.path("ground"),
                "Alpha's drop, not while it was Alpha's alone, then as an add once public");
        JsonNode t111 = anon.nextWorld();
        assertEquals(
                "3:1:1",
                t111.path("players").path("p").path(0).path(2).asString(),
                "Alpha wields an item: its worn items go to the public as its look does: " + t111);
        assertEquals(21, t111.path("players").path("p").path(0).path(1).asInt());
        assertEquals(
                "[[121,648,0,0,121,648]]",
                anon.nextWorld().get("bubbles").toString(),
                "Alpha's teleport's bubble, without the opted-out player's telegrab");
        JsonNode t114 = anon.nextWorld();
        assertEquals(0, anon.rows.get("objects").size(), "not the fire in the wilderness: " + t114);
        assertEquals(1, anon.rows.get("walls").size(), "the doorframe: " + t114);
        List<@Nullable Object> doorframe = anon.rows.get("walls").values().iterator().next();
        assertEquals(
                Arrays.asList(1L, 134L, 654L, "Doorframe", 1L),
                doorframe.subList(1, doorframe.size()),
                "its id, place, name and direction");
        assertEquals(
                "[[115,4321,12,1464,null]]",
                anon.nextWorld().get("ticks").toString(),
                "a live tick's time, in a frame of nothing else, without the players online");
        JsonNode timed = anon.nextWorld();
        assertEquals(
                "[[116,650123,0,null,null],[117,2000,0,0,null],[118,3000,1,2,null]]",
                timed.get("ticks").toString());
        assertEquals(
                "[[116,307200,524288,0,0,null],[118,286720,524288,3,4,1]]",
                timed.get("memory").toString());
        anon.drainQuiet();

        hub.broadcastWorlds();
        anon.drainQuiet();
        assertNotNull(anon.worlds);
        assertEquals(
                MAPPER.readTree("[{\"world\":1,\"name\":\"1\",\"live\":true,\"players\":4,\"npcs\":1,\"ground\":2}]"),
                anon.worlds,
                "Alpha, Wilder, Hider and Delta are of the default group; Staff is not, and Bravo left");

        AnonymousViewer late = new AnonymousViewer(hub, GOLDEN_SECRETS);
        assertEquals(4, late.nextWorld().get("ticks").size(), "a late viewer's seed holds the ticks timed");
        assertEquals(2, late.rows.get("players").size());
        assertEquals(
                anon.rows.get("players").keySet(),
                late.rows.get("players").keySet(),
                "a viewer joining later is sent the ids the others were");
        late.drainQuiet();
    }

    private static long keyAt(AnonymousViewer v, long x) {
        for (Map.Entry<Long, List<@Nullable Object>> e : v.rows.get("players").entrySet()) {
            if (e.getValue().get(2).equals(x)) {
                return e.getKey();
            }
        }
        throw new AssertionError("no player at x " + x);
    }

    /**
     * On every tile of every floor, the service hides exactly the tiles the map draws as hidden and those fastrsc's feed
     * flags as in the wilderness ({@code NpcAi.inWilderness}, written out here). A row is also hidden by any hiding
     * flag, and when it has no place on the map.
     */
    @Test
    void theServiceHidesWhatThePublicMapDrawsAsHiddenAndTheWilderness() {
        int marked = 0;
        for (int x = 0; x < CollisionMap.WIDTH; x++) {
            for (int y = 0; y < 4 * 944; y++) {
                int wild = 2203 - (y + (1776 - (944 * (y / 944))));
                boolean feed = x + 2304 < 2640 && wild > 0;
                boolean shown = HiddenArea.DRAWN.covers(x, y % 944);
                boolean hidden = PublicScope.hidden(row(x, y, 0));
                if (hidden != (shown || feed)) {
                    throw new AssertionError("at " + x + "," + y + ": drawn " + shown + ", hidden " + hidden
                            + ", in the feed's wilderness " + feed);
                }
                marked += hidden ? 1 : 0;
            }
        }
        assertEquals(4 * (336 * 427 + 336 + 289 * 4), marked, "the wilderness and the drawn margin, on every floor");
        for (int floor = 0; floor < 4; floor++) {
            int z = floor * 944;
            assertTrue(PublicScope.hidden(row(205, z + 430, 0)), "the drawn margin south of the wilderness");
            assertTrue(PublicScope.hidden(row(336, z + 200, 0)), "and west of it");
            assertTrue(PublicScope.hidden(row(66, z + 19, 0)), "the wilderness past the drawn rectangle");
            assertFalse(PublicScope.hidden(row(205, z + 431, 0)));
            assertFalse(PublicScope.hidden(row(337, z + 200, 0)));
            assertFalse(PublicScope.hidden(row(20, z + 430, 0)), "neither drawn nor the wilderness");
        }
        assertTrue(PublicScope.hidden(row(200, 500, 1)), "the feed's wilderness flag is enough");
        assertTrue(PublicScope.hidden(row(200, 500, 2)));
        assertTrue(PublicScope.hidden(row(200, 500, 4)));
        assertTrue(PublicScope.hidden(row(-1, 500, 0)), "off the map");
        List<@Nullable Object> noPlace = new ArrayList<>(row(200, 500, 0));
        noPlace.set(3, null);
        assertTrue(PublicScope.hidden(noPlace), "a row without a place is not sent");
    }

    /**
     * Floor-local tiles of the hidden area: the wilderness's past the drawn rectangle, along its north and east, and
     * the drawn margin south and west of the wilderness.
     */
    private static final List<long[]> HIDDEN_TILES = List.of(
            new long[] {0, 0},
            new long[] {46, 300},
            new long[] {200, 50},
            new long[] {66, 19},
            new long[] {0, 426},
            new long[] {335, 95},
            new long[] {205, 430},
            new long[] {336, 200});

    /**
     * No player, NPC or ground item the feed flags as in the wilderness, or whose tile is in the hidden area, reaches an
     * anonymous viewer, wherever it stands: in the wilderness past the drawn rectangle, in the drawn margin past the
     * wilderness's edge (205,430 among them), on a tile the rule calls outside but the flag does not, or by stepping
     * there; nor does a viewer who joins afterwards get it in the snapshot.
     */
    @Test
    void nothingInTheWildernessIsSentWhereverItStands() throws Exception {
        List<long[]> hidden = new ArrayList<>();
        for (int floor = 0; floor < 4; floor++) {
            long base = floor * 944L;
            for (long[] at : HIDDEN_TILES) {
                hidden.add(new long[] {at[0], base + at[1], 1});
                hidden.add(new long[] {at[0], base + at[1], 0});
            }
        }
        hidden.add(new long[] {700, 20, 1});
        hidden.add(new long[] {500, 650, 1});
        List<long[]> shown = List.of(
                new long[] {120, 648, 0},
                new long[] {337, 200, 0},
                new long[] {205, 431, 0},
                new long[] {20, 430, 0},
                new long[] {130, 1594, 0});

        FeedWorld w = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(w), ViewScope.PUBLIC, MAPPER);
        AnonymousViewer anon = new AnonymousViewer(hub, List.of("Hidden", "Shown"));
        anon.nextWorld();
        publish(hub, w, hello(1));
        StringBuilder players = new StringBuilder();
        StringBuilder npcs = new StringBuilder();
        StringBuilder ground = new StringBuilder();
        List<long[]> all = new ArrayList<>(hidden);
        all.addAll(shown);
        for (int i = 0; i < all.size(); i++) {
            long[] at = all.get(i);
            String sep = i == 0 ? "" : ",";
            String name = i < hidden.size() ? "Hidden" : "Shown";
            players.append(sep).append(player(i, (int) at[0], (int) at[1], name + i, "look" + i, (int) at[2]));
            String flags = at[2] == 0 ? "null" : String.valueOf(at[2]);
            String nulls = ",null".repeat(8);
            String place = "," + at[0] + "," + at[1];
            npcs.append(sep).append("[" + i + ",11" + place + ",\"Man\",0,null,7,7,9" + nulls + "," + flags + "]");
            long itemFlags = at[2] | FeedWorld.PUBLIC_ITEM;
            ground.append(sep).append("[" + i + ",10" + place + ",null".repeat(14) + "," + itemFlags + ",5]");
        }
        String classes = "\"players\":{\"u\":[" + players + "]},\"npcs\":{\"u\":[" + npcs + "]},\"ground\":{\"u\":["
                + ground + "]}";
        publish(hub, w, "{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true," + classes + "}}");
        anon.nextWorld();
        for (int i = 0; i < all.size(); i++) {
            boolean sent = i >= hidden.size();
            String where = Arrays.toString(all.get(i));
            assertEquals(sent, anon.keyOf("look" + i) != null, "player at " + where);
            assertEquals(sent, anon.rows.get("npcs").containsKey((long) i), "NPC at " + where);
            assertEquals(sent, anon.rows.get("ground").containsKey((long) i), "ground item at " + where);
        }

        int first = hidden.size();
        Long seen = anon.keyOf("look" + first);
        assertNotNull(seen);
        publish(
                hub,
                w,
                "{\"e\":\"tick\",\"d\":{\"tick\":2,\"players\":{\"p\":[[" + first + ",2,46,3,95]]},\"npcs\":{\"p\":[["
                        + first + ",2,46,3,95]]}}}");
        JsonNode in = anon.nextWorld();
        assertEquals(
                MAPPER.readTree("{\"players\":{\"r\":[" + seen + "]},\"npcs\":{\"r\":[" + first + "]}}"),
                in,
                "gone on stepping onto a wilderness tile past the drawn rectangle");

        AnonymousViewer late = new AnonymousViewer(hub, List.of("Hidden", "Shown"));
        late.nextWorld();
        assertEquals(shown.size() - 1, late.rows.get("players").size());
        assertEquals(shown.size() - 1, late.rows.get("npcs").size());
        assertEquals(shown.size(), late.rows.get("ground").size());
        late.drainQuiet();
        anon.drainQuiet();
    }

    private static List<@Nullable Object> row(long x, long z, long flags) {
        List<@Nullable Object> r = new ArrayList<>(Collections.nCopies(FeedWorld.COLUMNS.size(), null));
        r.set(0, 1L);
        r.set(1, 0L);
        r.set(2, x);
        r.set(3, z);
        r.set(18, flags == 0 ? null : flags);
        return r;
    }

    /**
     * A frame that fails partway leaves the world's rows half applied: the loss that follows drops every row each viewer
     * was sent, those the half-applied world no longer lists too, and a player later at the same index is a new one.
     */
    @Test
    void aFrameThatFailsPartwayLeavesNoRowBehind() throws Exception {
        FeedWorld w = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(w), ViewScope.PUBLIC, MAPPER);
        Viewer staff = new Viewer(true);
        hub.join(staff.client, "token", WorldHub.FIRST);
        staff.next("world");
        AnonymousViewer anon = new AnonymousViewer(hub, List.of());
        anon.nextWorld();
        publish(hub, w, hello(1));
        publish(
                hub,
                w,
                "{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,\"players\":{\"u\":["
                        + player(7, 120, 650, "Gone", "gone", 0) + "]}}}");
        anon.nextWorld();
        staff.next("world");
        long gone = anon.keyOf("gone");
        assertThrows(
                FeedWorld.BadFrame.class,
                () -> w.apply(
                        MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":2,\"full\":true,\"players\":{\"u\":["
                                + player(1, 121, 650, "One", "one", 0) + ",[2,0,1.5]]}}}"),
                        0));
        hub.publish(w, w.lost());
        assertEquals(MAPPER.readTree("{\"players\":{\"r\":[" + gone + "]}}"), anon.nextWorld());
        assertEquals(
                List.of(7L),
                List.of(staff.next("world").get("players").get("r").get(0).asLong()));

        publish(hub, w, hello(1));
        publish(
                hub,
                w,
                "{\"e\":\"tick\",\"d\":{\"tick\":3,\"full\":true,\"players\":{\"u\":["
                        + player(7, 120, 650, "Next", "next", 0) + "]}}}");
        anon.nextWorld();
        assertNotEquals(gone, anon.keyOf("next"), "a player at the index after the loss is a new one");
        assertNull(anon.keyOf("gone"));
    }

    /** On the surface and in the dungeons beneath: gone on the tick it steps in, back under the key it had. */
    @Test
    void aPlayerWalkingIntoTheHiddenAreaIsGoneThatTickAndBackUnderItsKey() throws Exception {
        for (int floor : List.of(0, 3)) {
            int edge = floor * 944 + 431;
            FeedWorld w = new FeedWorld(1);
            WorldHub hub = new WorldHub(List.of(w), ViewScope.PUBLIC, MAPPER);
            AnonymousViewer anon = new AnonymousViewer(hub, List.of("Walker"));
            anon.nextWorld();
            publish(hub, w, hello(1));
            publish(
                    hub,
                    w,
                    "{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,\"players\":{\"u\":["
                            + player(7, 200, edge + 1, "Walker", "walker", 0) + "]}}}");
            anon.nextWorld();
            long before = anon.keyOf("walker");
            publish(hub, w, "{\"e\":\"tick\",\"d\":{\"tick\":2,\"players\":{\"p\":[[7,3," + edge + "]]}}}");
            assertEquals(
                    before,
                    anon.nextWorld().get("players").get("p").get(0).get(0).asLong());
            assertEquals(edge + 0L, anon.rows.get("players").get(before).get(3), "on the edge, still outside");

            publish(hub, w, "{\"e\":\"tick\",\"d\":{\"tick\":3,\"players\":{\"p\":[[7,3," + (edge - 1) + ",18,1]]}}}");
            JsonNode in = anon.nextWorld();
            assertEquals(MAPPER.readTree("{\"players\":{\"r\":[" + before + "]}}"), in, "gone on the tick it steps in");
            publish(hub, w, "{\"e\":\"tick\",\"d\":{\"tick\":4,\"players\":{\"p\":[[7,3," + (edge - 5) + "]]}}}");
            anon.drainQuiet();

            publish(hub, w, "{\"e\":\"tick\",\"d\":{\"tick\":5,\"players\":{\"p\":[[7,3," + edge + ",18,null]]}}}");
            JsonNode out = anon.nextWorld();
            assertEquals(1, out.get("players").get("u").size());
            assertEquals(before, out.get("players").get("u").get(0).get(0).asLong(), "back in sight under its key");
            assertEquals(before, anon.keyOf("walker"));
        }
    }

    @Test
    void publicIdsAreEveryViewersAndSayNothingOfTheFeed() throws Exception {
        FeedWorld w = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(w), ViewScope.PUBLIC, MAPPER);
        AnonymousViewer a = new AnonymousViewer(hub, List.of("Walker"));
        AnonymousViewer b = new AnonymousViewer(hub, List.of("Walker"));
        a.nextWorld();
        b.nextWorld();
        publish(hub, w, hello(1));
        StringBuilder rows = new StringBuilder();
        for (int i = 0; i < 20; i++) {
            rows.append(i == 0 ? "" : ",").append(player(i, 120 + i, 650, "Walker" + i, "look" + i, 0));
        }
        publish(hub, w, "{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,\"players\":{\"u\":[" + rows + "]}}}");
        a.nextWorld();
        b.nextWorld();
        Map<Long, List<@Nullable Object>> rowsA = a.rows.get("players");
        assertEquals(20, rowsA.size());
        assertEquals(rowsA, b.rows.get("players"), "every public viewer is sent the same ids");
        assertEquals(hex(a.viewer.binary), hex(b.viewer.binary), "byte for byte");
        Set<Long> ids = Set.copyOf(rowsA.keySet());
        assertFalse(
                ids.containsAll(Set.of(0L, 1L, 2L)) || ids.stream().allMatch(k -> k < 20),
                "the feed's indexes are not the ids");
        List<Long> order = new ArrayList<>();
        for (JsonNode row :
                MAPPER.readTree(a.frames.getLast()).get("d").get("players").get("u")) {
            order.add(row.get(0).asLong());
        }
        assertEquals(order.stream().sorted().toList(), order, "rows go out in id order, not the feed's");

        for (int t = 2; t < 102; t++) {
            publish(
                    hub,
                    w,
                    "{\"e\":\"tick\",\"d\":{\"tick\":" + t + ",\"players\":{\"p\":[[3,2," + (124 + t % 2) + "]]}}}");
            a.nextWorld();
            b.nextWorld();
        }
        assertEquals(ids, a.rows.get("players").keySet(), "kept while the players walk in sight");

        hub.leave(a.watcher);
        AnonymousViewer again = new AnonymousViewer(hub, List.of("Walker"));
        again.nextWorld();
        assertEquals(ids, again.rows.get("players").keySet(), "a new socket is sent the same ids");
    }

    /**
     * A page carries its selected player across logging in and out, and only staff map one key to the other: a public
     * id to the key staff hold the player by, whether the public is shown the player or not (staff see everyone), and
     * back only while the public is shown the player, so leaving staff names no one the public could not see. The
     * public is never answered ({@link AuthEndpoints} refuses a viewer not logged in).
     */
    @Test
    void staffMapAPublicIdToTheirKeyAndBackOnlyWhileThePublicSeesThePlayer() throws Exception {
        FeedWorld w = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(w), ViewScope.PUBLIC, MAPPER);
        AnonymousViewer anon = new AnonymousViewer(hub, List.of("Walker"));
        anon.nextWorld();
        publish(hub, w, hello(1));
        publish(
                hub,
                w,
                "{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,\"players\":{\"u\":["
                        + player(7, 200, 650, "Walker", "walker", 0) + "]}}}");
        anon.nextWorld();
        long id = anon.keyOf("walker");
        assertEquals(7, hub.staffKeyOf(1, id, ViewScope.EVERYTHING), "logging in: the public id to staff's key");
        assertEquals(id, hub.publicIdOf(1, 7, ViewScope.EVERYTHING), "logging out: staff's key to the public id");
        assertEquals(-1, hub.staffKeyOf(1, id ^ 1, ViewScope.EVERYTHING), "an id no login has");
        assertEquals(-1, hub.staffKeyOf(2, id, ViewScope.EVERYTHING), "another world's");

        publish(hub, w, "{\"e\":\"tick\",\"d\":{\"tick\":2,\"players\":{\"p\":[[7,3,300,18,1]]}}}");
        anon.nextWorld();
        assertNull(anon.keyOf("walker"), "in the wilderness, hidden from the public");
        assertEquals(7, hub.staffKeyOf(1, id, ViewScope.EVERYTHING), "staff still find the player the public knew");
        assertEquals(-1, hub.publicIdOf(1, 7, ViewScope.EVERYTHING), "and leaving staff learns no id the public is not shown");

        publish(hub, w, "{\"e\":\"tick\",\"d\":{\"tick\":3,\"players\":{\"r\":[7]}}}");
        assertEquals(-1, hub.staffKeyOf(1, id, ViewScope.EVERYTHING), "logged out");
        assertEquals(-1, hub.publicIdOf(1, 7, ViewScope.EVERYTHING));
    }

    /**
     * A player's public id is its login's: kept through a walk, a jump, a floor's change, the wilderness and back, an
     * opt-out and back, invisibility and back, and any time, each hidden stretch a removal and a return under the same
     * id; a logout and login, or another login at the index between two samples, give a new id never given before.
     */
    @Test
    void aPublicIdLastsItsWholeLogin() throws Exception {
        FeedWorld w = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(w), ViewScope.PUBLIC, MAPPER);
        AnonymousViewer anon = new AnonymousViewer(hub, List.of("Walker", "Other"));
        anon.nextWorld();
        publish(hub, w, hello(1));
        publish(
                hub,
                w,
                "{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,\"players\":{\"u\":["
                        + player(7, 200, 650, "Walker", "walker", 0) + "," + player(8, 300, 650, "Other", "other", 0)
                        + "]}}}");
        anon.nextWorld();
        Set<Long> ids = new java.util.HashSet<>(anon.rows.get("players").keySet());
        assertEquals(2, ids.size());
        long[] tick = {2};
        java.util.function.Consumer<String> patch = p ->
                publish(hub, w, "{\"e\":\"tick\",\"d\":{\"tick\":" + tick[0]++ + ",\"players\":{\"p\":[" + p + "]}}}");
        long id = anon.keyOf("walker");
        long other = anon.keyOf("other");

        record Moved(String why, String change, long x, long z) {}
        for (Moved m : List.of(
                new Moved("a step", "[7,2,201]", 201, 650),
                new Moved("a jump of three tiles", "[7,2,204]", 204, 650),
                new Moved("a floor's change", "[7,3,1594]", 204, 1594),
                new Moved("a teleport across the world", "[7,2,130,3,650]", 130, 650))) {
            patch.accept(m.change());
            JsonNode d = anon.nextWorld().get("players");
            assertTrue(longs(d.get("r")).isEmpty(), m.why() + ": nothing removed");
            assertEquals(id, anon.keyOf("walker"), m.why() + ": the same id");
            assertEquals(List.of(m.x(), m.z()), anon.rows.get("players").get(id).subList(2, 4), m.why());
        }

        record Hidden(String why, String hide, String show) {}
        for (Hidden h : List.of(
                new Hidden("the wilderness", "[7,3,300,18,1]", "[7,3,650,18,null]"),
                new Hidden("an opt-out", "[7,18,2]", "[7,18,null]"),
                new Hidden("invisibility", "[7,18,4]", "[7,18,null]"))) {
            patch.accept(h.hide());
            JsonNode gone = anon.nextWorld().get("players");
            assertEquals(List.of(id), longs(gone.get("r")), h.why() + ": removed");
            assertNull(anon.keyOf("walker"));
            patch.accept("[7,5,3]");
            patch.accept(h.show());
            JsonNode back = anon.nextWorld().get("players");
            assertEquals(1, back.get("u").size(), h.why() + ": one add");
            assertEquals(id, back.get("u").get(0).get(0).asLong(), h.why() + ": back under its id");
            assertEquals(id, anon.keyOf("walker"));
            assertEquals(3L, anon.rows.get("players").get(id).get(5), h.why() + ": as it is now");
        }

        for (int i = 0; i < 5_700; i++) {
            patch.accept("[7,2," + (i % 2 == 0 ? 131 : 130) + "]");
            anon.nextWorld();
        }
        assertEquals(id, anon.keyOf("walker"), "an id has no lifetime: an hour's ticks");
        assertEquals(other, anon.keyOf("other"), "nor one standing still");

        publish(hub, w, "{\"e\":\"tick\",\"d\":{\"tick\":" + tick[0]++ + ",\"players\":{\"r\":[7]}}}");
        anon.nextWorld();
        publish(
                hub,
                w,
                "{\"e\":\"tick\",\"d\":{\"tick\":" + tick[0]++ + ",\"players\":{\"u\":["
                        + player(7, 130, 650, "Walker", "walker", 0) + "]}}}");
        anon.nextWorld();
        id = anon.keyOf("walker");
        assertTrue(ids.add(id), "a new id at a new login");
        publish(
                hub,
                w,
                "{\"e\":\"tick\",\"d\":{\"tick\":" + tick[0]++ + ",\"players\":{\"u\":["
                        + player(7, 130, 650, "Walker", "walker", 0) + "]}}}");
        JsonNode relog = anon.nextWorld().get("players");
        assertEquals(List.of(id), longs(relog.get("r")), "the login before it ends");
        id = anon.keyOf("walker");
        assertTrue(ids.add(id), "and a new one at a login at the index between two samples");

        patch.accept("[7,18,2]");
        anon.nextWorld();
        publish(hub, w, "{\"e\":\"tick\",\"d\":{\"tick\":" + tick[0]++ + ",\"players\":{\"r\":[7]}}}");
        publish(
                hub,
                w,
                "{\"e\":\"tick\",\"d\":{\"tick\":" + tick[0]++ + ",\"players\":{\"u\":["
                        + player(7, 130, 650, "Walker", "walker", 0) + "]}}}");
        anon.nextWorld();
        assertTrue(ids.add(anon.keyOf("walker")), "a login that ended out of sight: the next has a new id");
        assertEquals(other, anon.keyOf("other"));
    }

    /**
     * A full snapshot in the middle of a feed, which a feed sends a reader that fell behind: a player under the same name
     * at its index keeps its id, out of sight or not; another player at the index is given a new one.
     */
    @Test
    void aFullSnapshotMidwayKeepsEachPlayersIdAndGivesAnotherPlayerANewOne() throws Exception {
        FeedWorld w = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(w), ViewScope.PUBLIC, MAPPER);
        AnonymousViewer anon = new AnonymousViewer(hub, List.of("Walker", "Hider", "Newcomer"));
        anon.nextWorld();
        publish(hub, w, hello(1));
        publish(
                hub,
                w,
                "{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,\"players\":{\"u\":["
                        + player(7, 200, 650, "Walker", "walker", 0) + "," + player(8, 210, 650, "Hider", "hider", 0)
                        + "," + player(9, 220, 650, "Other", "other", 0) + "]}}}");
        anon.nextWorld();
        long walker = anon.keyOf("walker");
        long hider = anon.keyOf("hider");
        long other = anon.keyOf("other");
        publish(hub, w, "{\"e\":\"tick\",\"d\":{\"tick\":2,\"players\":{\"p\":[[8,18,2]]}}}");
        anon.nextWorld();
        assertNull(anon.keyOf("hider"));

        publish(
                hub,
                w,
                "{\"e\":\"tick\",\"d\":{\"tick\":50,\"full\":true,\"players\":{\"u\":["
                        + "[7,0,201,650,\"Walker\",2,null,10,10,3,\"walker\",null,4,49,null,null,null,null,null,10],"
                        + player(8, 210, 650, "Hider", "hider", 2) + ","
                        + player(9, 220, 650, "Newcomer", "newcomer", 0)
                        + "]}}}");
        JsonNode d = anon.nextWorld().get("players");
        assertEquals(List.of(other), longs(d.get("r")), "the player gone from the index in the gap");
        assertEquals(walker, anon.keyOf("walker"), "the same player at the same index, under its id");
        assertEquals(MAPPER.readTree("[[" + walker + ",2,201]]"), d.get("p"), "its step, not a hit from the gap");
        publish(hub, w, "{\"e\":\"tick\",\"d\":{\"tick\":51,\"players\":{\"p\":[[7,12,5,13,51]]}}}");
        JsonNode hit = anon.nextWorld().get("players");
        assertEquals(
                MAPPER.readTree("[[" + walker + ",7,30,12,5,13,51]]"),
                hit.get("p"),
                "a hit after it is sent, with its bar: none was sent for the one from the gap");
        Long newcomer = anon.keyOf("newcomer");
        assertNotNull(newcomer);
        assertNotEquals(other, newcomer, "another player at the index, under a new id");
        publish(hub, w, "{\"e\":\"tick\",\"d\":{\"tick\":52,\"players\":{\"p\":[[8,18,null]]}}}");
        anon.nextWorld();
        assertEquals(hider, anon.keyOf("hider"), "a player out of sight through the snapshot, back under its id");
    }

    /**
     * A rebuild after a frame failed partway, which may have left a login at a key unended: each login still at its key
     * under the same name keeps its id, and another one there is given a new id.
     */
    @Test
    void aRebuildKeepsEachLoginsIdAndGivesAnotherLoginANewOne() throws Exception {
        FeedWorld w = new FeedWorld(1);
        ScopedPool pool = new ScopedPool(ViewScope.PUBLIC, new PublicIds());
        pool.delta(w, w.apply(MAPPER.readTree(hello(1)), 0));
        pool.delta(
                w,
                w.apply(
                        MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,\"players\":{\"u\":["
                                + player(7, 200, 650, "Walker", "walker", 0) + ","
                                + player(8, 210, 650, "Other", "other", 0) + "]}}}"),
                        1_000));
        long walker = pool.key("players", 7);
        long other = pool.key("players", 8);
        assertTrue(walker > 0 && other > 0);
        w.apply(
                MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":2,\"players\":{\"u\":["
                        + player(8, 210, 650, "Newcomer", "newcomer", 0) + "]}}}"),
                2_000);
        pool.rebuild(w);
        assertEquals(walker, pool.key("players", 7), "the login still there, under its id");
        long newcomer = pool.key("players", 8);
        assertTrue(newcomer > 0);
        assertNotEquals(other, newcomer, "another login at the key the failed frame brought, under a new id");
    }

    private static List<String> hex(java.util.Collection<byte[]> frames) {
        return frames.stream().map(java.util.HexFormat.of()::formatHex).toList();
    }

    private static List<Long> longs(@Nullable JsonNode a) {
        List<Long> out = new ArrayList<>();
        if (a != null) {
            a.forEach(n -> out.add(n.asLong()));
        }
        return out;
    }

    @Test
    void aPlayerAtAnotherPlayersIndexIsANewRowForStaffToo() throws Exception {
        FeedWorld w = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(w), ViewScope.PUBLIC, MAPPER);
        Viewer staff = new Viewer(true);
        hub.join(staff.client, "token", WorldHub.FIRST);
        staff.next("world");
        publish(hub, w, hello(1));
        publish(
                hub,
                w,
                "{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,\"players\":{\"u\":["
                        + player(3, 120, 650, "One", "one", 0) + "]}}}");
        staff.next("world");
        publish(
                hub,
                w,
                "{\"e\":\"tick\",\"d\":{\"tick\":2,\"players\":{\"u\":[" + player(3, 130, 650, "Two", "two", 0)
                        + "]}}}");
        JsonNode d = staff.next("world");
        assertEquals("Two", d.get("players").get("u").get(0).get(4).asString(), "a whole row, not a patch: " + d);

        publish(
                hub,
                w,
                "{\"e\":\"tick\",\"d\":{\"tick\":3,\"full\":true,\"players\":{\"u\":["
                        + player(3, 131, 650, "Three", "three", 0) + "]}}}");
        assertEquals(
                Set.of(3L),
                w.apply(
                                MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":4,\"full\":true,"
                                        + "\"players\":{\"u\":[" + player(3, 131, 650, "Four", "four", 0) + "]}}}"),
                                0)
                        .renewed()
                        .get("players"),
                "a full snapshot's row of another name at a key is another player's");
    }

    @Test
    void theWorldSwitcherListsEachWorldsCountAndSwitchesInOneStep() throws Exception {
        FeedWorld one = new FeedWorld(1);
        FeedWorld two = new FeedWorld(2);
        FeedWorld down = new FeedWorld(3);
        WorldHub hub = new WorldHub(List.of(one, two, down), ViewScope.PUBLIC, MAPPER);
        AnonymousViewer anon = new AnonymousViewer(hub, List.of("Walker"));
        anon.nextWorld();
        assertNotNull(anon.worlds);
        assertEquals(3, anon.worlds.size(), "every world is listed, read or not");
        publish(hub, one, hello(1));
        publish(hub, two, hello(2));
        publish(
                hub,
                one,
                "{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,\"players\":{\"u\":["
                        + player(0, 120, 650, "Walker1", "a", 0) + "," + player(1, 121, 650, "Walker2", "b", 2)
                        + "," + player(2, 200, 300, "Walker3", "c", 1) + "]}}}");
        publish(
                hub,
                two,
                "{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,\"players\":{\"u\":["
                        + player(0, 300, 650, "Walker4", "d", 0) + "]}}}");
        anon.nextWorld();
        assertEquals(1, anon.rows.get("players").size(), "world 1's one shown player");
        hub.broadcastWorlds();
        anon.drainQuiet();
        assertEquals(
                MAPPER.readTree("[{\"world\":1,\"name\":\"W1\",\"live\":true,\"players\":3,\"npcs\":0,\"ground\":0},"
                        + "{\"world\":2,\"name\":\"W2\",\"live\":true,\"players\":1,\"npcs\":0,\"ground\":0},"
                        + "{\"world\":3,\"name\":\"3\",\"live\":false,\"players\":0,\"npcs\":0,\"ground\":0}]"),
                anon.worlds,
                "the hidden count too: the count says how many, the map hides who and where");

        long keyA = anon.keyOf("a");
        assertTrue(hub.watch(anon.watcher, 2));
        JsonNode seed = anon.nextWorld();
        assertTrue(seed.get("full").asBoolean());
        assertEquals(1, anon.rows.get("players").size());
        assertNotNull(anon.keyOf("d"));
        publish(hub, one, "{\"e\":\"tick\",\"d\":{\"tick\":2,\"players\":{\"p\":[[0,2,122]]}}}");
        anon.drainQuiet();

        assertTrue(hub.watch(anon.watcher, 1));
        anon.nextWorld();
        assertEquals(keyA, anon.keyOf("a"), "a world watched again shows the ids it showed, which every viewer shares");
        assertEquals(122L, anon.rows.get("players").get(anon.keyOf("a")).get(2));
        assertFalse(hub.watch(anon.watcher, 9));
    }
}
