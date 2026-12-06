package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.stream.Viewer;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The lines over heads as each audience is sent them, by the source the feed marks: a public viewer is shown a line said
 * for a mob ({@link FeedWorld#DIALOGUE}), never one typed or one naming a player, and no chat or chat history at all;
 * staff are shown every line over heads and, in their chat, only the typed lines. And a row sent whole carries a hit,
 * line or bubble only while the game's client would show it and only if it came while the audience held the row.
 */
class PublicDialogueTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String HELLO =
            "{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"columns\":"
                    + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}";
    /** What no public frame may hold: the players' names, the typed lines, the line naming a player. */
    private static final List<String> SECRETS =
            List.of("Walker", "Talker", "Selling lobsters", "Possessed words", "Welcome, walker", "psst");

    private static final long TICK_MS = 640;

    private static final int DMG = WorldWire.DMG;
    private static final int MSG = WorldWire.MSG;
    private static final int BUBBLE = WorldWire.BUBBLE;

    /** A player row: key, place, name, look; group 10, the flags given. */
    private static String player(int key, int x, int z, String name, String look, int flags) {
        return "[" + key + ",0," + x + "," + z + ",\"" + name + "\",2,null,10,10,3,\"" + look
                + "\",null,null,null,null,null,null,null," + (flags == 0 ? "null" : flags) + ",10]";
    }

    private static String npc(int key, int x, int z) {
        return "[" + key + ",11," + x + "," + z + ",\"Man\",0,null,7,7,9]";
    }

    /** A feed of one world, read a tick each {@link #TICK_MS}. */
    private static final class Feed {
        final FeedWorld world = new FeedWorld(1);
        final WorldHub hub;
        long tick;

        Feed(PublicIds ids) {
            hub = new WorldHub(List.of(world), ViewScope.PUBLIC, MAPPER, ids, WorldHub.DEFLATE_TICKS);
            hub.publish(world, world.apply(MAPPER.readTree(HELLO), 0));
        }

        /** The next tick's frame of {@code body} (the classes and chat, after the tick). */
        void tick(String body) {
            tick++;
            String frame = "{\"e\":\"tick\",\"d\":{\"tick\":" + tick + (body.isEmpty() ? "" : "," + body) + "}}";
            hub.publish(world, world.apply(MAPPER.readTree(frame), tick * TICK_MS));
        }

        void full(String body) {
            tick++;
            String frame = "{\"e\":\"tick\",\"d\":{\"tick\":" + tick + ",\"full\":true," + body + "}}";
            hub.publish(world, world.apply(MAPPER.readTree(frame), tick * TICK_MS));
        }
    }

    @Test
    void aDialogueLineReachesThePublicOverHeadsAndATypedOneNever() throws Exception {
        Feed f = new Feed(new PublicIds());
        AnonymousViewer anon = new AnonymousViewer(f.hub, SECRETS);
        anon.nextWorld();
        Viewer staff = new Viewer(true);
        f.hub.join(Subs.of(staff.client), "token", WorldHub.FIRST);
        f.full("\"players\":{\"u\":[" + player(7, 200, 650, "Walker", "walker", 0) + ","
                + player(8, 210, 650, "Talker", "talker", 0) + "]},\"npcs\":{\"u\":[" + npc(3, 211, 650) + ","
                + npc(4, 199, 650) + "]}");
        anon.nextWorld();
        long t = f.tick + 1;
        f.tick("\"players\":{\"p\":[[7,14,\"Selling lobsters\",15," + t + "],[8,14,\"What's the problem?\",15," + t
                + ",18,8]]},\"npcs\":{\"p\":[[3,14,\"Please please help us\",15," + t
                + ",18,8],[4,14,\"Welcome, walker!\",15,"
                + t + ",18,24]]},\"chat\":[{\"k\":\"public\",\"f\":\"Walker\",\"i\":7,\"m\":\"Selling lobsters\"},"
                + "{\"k\":\"private\",\"f\":\"Walker\",\"i\":7,\"t\":\"Talker\",\"m\":\"psst\"}]");
        anon.nextWorld();
        long talker = anon.keyOf("talker");
        long walker = anon.keyOf("walker");
        assertEquals(
                "What's the problem?", anon.rows.get("players").get(talker).get(MSG), "a player's side of a dialogue");
        assertEquals(t, anon.rows.get("players").get(talker).get(MSG + 1));
        assertEquals("Please please help us", anon.rows.get("npcs").get(3L).get(MSG), "an NPC's line");
        assertNull(at(anon.rows.get("players").get(walker), MSG), "a typed line over a head");
        assertNull(at(anon.rows.get("npcs").get(4L), MSG), "a line naming a player");

        f.tick("\"npcs\":{\"p\":[[3,14,\"Possessed words\",15," + (t + 1) + ",18,null]]}");
        anon.nextWorld();
        assertNull(
                at(anon.rows.get("npcs").get(3L), MSG),
                "a moderator's words typed through an NPC: its line taken back");
        f.tick("\"players\":{\"p\":[[8,14,\"Selling lobsters\",15," + (t + 2) + ",18,null]],\"u\":[]},\"chat\":[{\"k\":"
                + "\"public\",\"f\":\"Talker\",\"i\":8,\"m\":\"Selling lobsters\"}]");
        anon.nextWorld();
        assertNull(at(anon.rows.get("players").get(talker), MSG), "a typed line after a dialogue one");

        AnonymousViewer reconnect = new AnonymousViewer(f.hub, SECRETS);
        reconnect.nextWorld();
        assertNull(at(reconnect.rows.get("players").get(reconnect.keyOf("walker")), MSG), "nor in a seed");
        anon.drainQuiet();
        reconnect.drainQuiet();

        JsonNode seed = staff.next("world");
        assertTrue(seed.get("full").asBoolean());
        assertEquals(0, staff.next("chat-history").get("lines").size());
        staff.next("world");
        String overHeads = staff.next("world").toString();
        for (String line : List.of("What's the problem?", "Please please help us", "Welcome, walker!")) {
            assertTrue(overHeads.contains(line), "staff are shown every line over heads: " + line);
        }
        List<String> heard = new ArrayList<>();
        for (JsonNode l : staff.next("chat").get("lines")) {
            heard.add(l.get("kind").asString() + " " + l.get("text").asString());
        }
        assertEquals(List.of("public Selling lobsters", "private psst"), heard, "staff's chat: the typed lines alone");
        Viewer late = new Viewer(true);
        f.hub.join(Subs.of(late.client), "token2", WorldHub.FIRST);
        late.next("world");
        List<String> history = new ArrayList<>();
        for (JsonNode l : late.next("chat-history").get("lines")) {
            history.add(l.get("text").asString());
        }
        assertEquals(
                List.of("Selling lobsters", "psst", "Selling lobsters"),
                history,
                "and their history: no dialogue line");
    }

    /**
     * A new viewer's seed: a dialogue line still shown goes with the row; a typed one never; and one from a feed that
     * does not mark its lines (format 1, or 2 as first built) is a typed one.
     */
    @Test
    void aDialogueLineGoesWithASeedAndAnUnmarkedOneNever() throws Exception {
        Feed f = new Feed(new PublicIds());
        AnonymousViewer anon = new AnonymousViewer(f.hub, SECRETS);
        anon.nextWorld();
        f.full("\"players\":{\"u\":[" + player(7, 200, 650, "Walker", "walker", 0) + ","
                + player(8, 210, 650, "Talker", "talker", 0) + "]}");
        anon.nextWorld();
        long t = f.tick + 1;
        f.tick("\"players\":{\"p\":[[7,14,\"Selling lobsters\",15," + t + "],[8,14,\"Hello there\",15," + t
                + ",18,8]]}");
        anon.nextWorld();
        AnonymousViewer seeded = new AnonymousViewer(f.hub, SECRETS);
        seeded.nextWorld();
        assertEquals(anon.keyOf("talker"), seeded.keyOf("talker"), "every viewer is sent the same id");
        assertEquals(
                "Hello there",
                seeded.rows.get("players").get(seeded.keyOf("talker")).get(MSG),
                "the line still shown goes with the seed");
        assertNull(at(seeded.rows.get("players").get(seeded.keyOf("walker")), MSG), "the typed one never");
        anon.drainQuiet();
        seeded.drainQuiet();

        FeedWorld unmarked = new FeedWorld(1);
        WorldHub hub = new WorldHub(List.of(unmarked), ViewScope.PUBLIC, MAPPER);
        AnonymousViewer viewer = new AnonymousViewer(hub, SECRETS);
        viewer.nextWorld();
        hub.publish(unmarked, unmarked.apply(MAPPER.readTree(HELLO), 0));
        hub.publish(
                unmarked,
                unmarked.apply(
                        MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,\"players\":{\"u\":["
                                + player(8, 210, 650, "Talker", "talker", 0) + "]},\"npcs\":{\"u\":[" + npc(3, 211, 650)
                                + "]}}}"),
                        0));
        viewer.nextWorld();
        hub.publish(
                unmarked,
                unmarked.apply(
                        MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":2,\"players\":{\"p\":[[8,14,\"Selling"
                                + " lobsters\",15,2]]},\"npcs\":{\"p\":[[3,14,\"Possessed words\",15,2]]}}}"),
                        0));
        viewer.drainQuiet();
        assertNull(at(viewer.rows.get("npcs").get(3L), MSG), "an unmarked line is not shown");
    }

    /**
     * A row sent whole carries a hit only while its splat shows (1 s) and the hit's tick while its bar shows (4 s), a
     * line and a bubble only while they show (3 s),
     * and none that came while its audience did not hold the row: a new viewer's seed and a later one, a row back from
     * an opt-out and from the wilderness, a new login at the index, for staff and the public alike. A patch carries each
     * once, when it comes; a jump and a floor's change are patches.
     */
    @Test
    void aRowSentWholeCarriesOnlyWhatIsStillShownAndCameWhileItWasHeld() throws Exception {
        Feed f = new Feed(new PublicIds());
        f.full("\"players\":{\"u\":[" + player(7, 200, 650, "Walker", "walker", 0) + "]}");
        long t = f.tick + 1;
        f.tick("\"players\":{\"p\":[[7,12,3,13," + t + ",14,\"Hello there\",15," + t + ",16,33,17," + t + ",18,8]]}");

        // Seeds: the hit at 0 and 640 ms, not 1,280, its tick to 3,840 ms, not 4,480; the line and bubble to 2,560 ms,
        // not 3,200.
        for (long age = 0; age <= 7; age++) {
            AnonymousViewer anon = new AnonymousViewer(f.hub, SECRETS);
            anon.nextWorld();
            Viewer staff = new Viewer(true);
            f.hub.join(Subs.of(staff.client), "s" + age, WorldHub.FIRST);
            List<@Nullable Object> pub = anon.rows.get("players").get(anon.keyOf("walker"));
            List<@Nullable Object> all =
                    row(staff.next("world").get("players").get("u").get(0));
            boolean hit = age * TICK_MS < 1_000;
            boolean bar = age * TICK_MS < 4_000;
            boolean line = age * TICK_MS < 3_000;
            List<@Nullable Object> dmg = hit ? List.of(3L, t) : bar ? Arrays.asList(null, t) : nulls();
            assertEquals(dmg, pair(pub, DMG), "the public's hit at age " + age);
            assertEquals(dmg, pair(all, DMG), "staff's hit at age " + age);
            assertEquals(line ? List.of("Hello there", t) : nulls(), pair(pub, MSG), "the public's line at age " + age);
            assertEquals(line ? List.of("Hello there", t) : nulls(), pair(all, MSG), "staff's line at age " + age);
            assertEquals(line ? List.of(33L, t) : nulls(), pair(all, BUBBLE), "staff's bubble at age " + age);
            assertEquals(line ? List.of(33L, t) : nulls(), pair(pub, BUBBLE), "the public's bubble at age " + age);
            f.hub.leave(anon.watcher);
            f.tick("");
        }

        // Back from a stretch hidden: what came while hidden is not shown, though the client still shows it.
        AnonymousViewer anon = new AnonymousViewer(f.hub, SECRETS);
        anon.nextWorld();
        record Hidden(String why, String hide, String show) {}
        for (Hidden h : List.of(
                new Hidden("an opt-out", "[7,18,10]", "[7,18,8]"),
                new Hidden("the wilderness", "[7,3,300,18,9]", "[7,3,650,18,8]"))) {
            f.tick("\"players\":{\"p\":[" + h.hide() + "]}");
            anon.nextWorld();
            assertNull(anon.keyOf("walker"), h.why());
            long said = f.tick + 1;
            f.tick("\"players\":{\"p\":[[7,12,4,13," + said + ",14,\"While hidden\",15," + said + ",16,34,17," + said
                    + "]]}");
            anon.drainQuiet();
            f.tick("\"players\":{\"p\":[" + h.show() + "]}");
            anon.nextWorld();
            List<@Nullable Object> back = anon.rows.get("players").get(anon.keyOf("walker"));
            assertEquals(nulls(), pair(back, DMG), h.why() + ": the hit while hidden");
            assertEquals(nulls(), pair(back, MSG), h.why() + ": the line while hidden");
            assertEquals(nulls(), pair(back, BUBBLE), h.why() + ": the bubble while hidden");
            AnonymousViewer seeded = new AnonymousViewer(f.hub, SECRETS);
            seeded.nextWorld();
            assertEquals(
                    nulls(),
                    pair(seeded.rows.get("players").get(seeded.keyOf("walker")), MSG),
                    h.why() + ": nor in a seed");
            assertEquals(
                    nulls(),
                    pair(seeded.rows.get("players").get(seeded.keyOf("walker")), BUBBLE),
                    h.why() + ": nor its bubble");
            f.hub.leave(seeded.watcher);
        }

        // A jump and a floor's change: the same id, a patch of the place alone, so the row keeps what it had.
        long said = f.tick + 1;
        f.tick("\"players\":{\"p\":[[7,12,5,13," + said + ",14,\"Up we go\",15," + said + "]]}");
        anon.nextWorld();
        long walker = anon.keyOf("walker");
        assertEquals(List.of(5L, said), pair(anon.rows.get("players").get(walker), DMG), "a patch carries the hit");
        f.tick("\"players\":{\"p\":[[7,2,206]]}");
        JsonNode jump = anon.nextWorld();
        assertEquals(
                MAPPER.readTree("[[" + walker + ",2,206]]"),
                jump.path("players").path("p"),
                "a jump: its place");
        f.tick("\"players\":{\"p\":[[7,3,1594]]}");
        JsonNode floor = anon.nextWorld();
        assertEquals(
                MAPPER.readTree("[[" + walker + ",3,1594]]"),
                floor.path("players").path("p"),
                "a floor's change too");
        assertEquals(walker, anon.keyOf("walker"));
        assertEquals(List.of("Up we go", said), pair(anon.rows.get("players").get(walker), MSG));

        // Another player logged in at the index: nothing of the one before.
        Viewer staff = new Viewer(true);
        f.hub.join(Subs.of(staff.client), "later", WorldHub.FIRST);
        staff.next("world");
        f.tick("\"players\":{\"u\":[" + player(7, 206, 1594, "Talker", "talker", 8) + "]}");
        anon.nextWorld();
        List<@Nullable Object> other = anon.rows.get("players").get(anon.keyOf("talker"));
        assertEquals(nulls(), pair(other, MSG), "a new login has no line");
        JsonNode d = staff.next("world");
        assertEquals(nulls(), pair(row(d.get("players").get("u").get(0)), MSG), "for staff too");
    }

    private static List<@Nullable Object> nulls() {
        return Arrays.asList(null, null);
    }

    private static List<@Nullable Object> pair(List<@Nullable Object> row, int col) {
        return Arrays.asList(at(row, col), at(row, col + 1));
    }

    private static @Nullable Object at(@Nullable List<@Nullable Object> row, int col) {
        assertNotNull(row, "the row");
        return col < row.size() ? row.get(col) : null;
    }

    private static List<@Nullable Object> row(JsonNode row) {
        List<@Nullable Object> out = new ArrayList<>();
        row.forEach(n -> out.add(n.isNull() ? null : n.isIntegralNumber() ? (Object) n.asLong() : n.asString()));
        return out;
    }
}
