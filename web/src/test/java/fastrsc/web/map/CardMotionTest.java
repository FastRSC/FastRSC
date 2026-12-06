package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.web.map.card3d.CardRender;
import openrsc.bot.render.MobGait;
import openrsc.bot.render.Overhead;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The cards' players and NPCs as the public's game client has them between the feed's frames: a mob walks from the
 * tile it was sent to the next at the client's pace, through a full snapshot too, and is placed afresh when it shows
 * again after a stretch the public is not sent; its line, bubble, hits bar and splat show for as long as the client
 * shows each, timed from when the frame of its tick was read, the bar as of the hit, and none from before the public
 * held the mob, nor one a full snapshot brings.
 */
class CardMotionTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String LOOK = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";
    private static final int TILE = FeedWorld.TILE_UNITS;
    private static final long READ = 1_000_000;

    private final FeedWorld world = new FeedWorld(1);

    private void apply(long readMs, String frame) {
        world.apply(MAPPER.readTree(frame), readMs);
    }

    private static String player(int key, int x, int z, int dir, long flags) {
        return "[" + key + ",0," + x + "," + z + ",\"Walker\"," + dir + ",null,99,99,90,\"" + LOOK
                + "\",null,null,null,null,null,null,null," + flags + "]";
    }

    private static String npc(int key, int x, int z, int dir) {
        return "[" + key + ",95," + x + "," + z + ",\"Man\"," + dir + ",null,7,7,2]";
    }

    private static String tick(long tick, boolean full, String players, String npcs) {
        return "{\"e\":\"tick\",\"d\":{\"tick\":" + tick + (full ? ",\"full\":true" : "") + ",\"players\":{" + players
                + "},\"npcs\":{" + npcs + "}}}";
    }

    private void start(String players, String npcs) {
        apply(READ, "{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"columns\":"
                + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}");
        apply(READ, tick(100, true, "\"u\":[" + players + "]", "\"u\":[" + npcs + "]"));
    }

    private static int centre(int tile) {
        return tile * TILE + TILE / 2;
    }

    private CardRender.Mob mob(CardRender.Kind kind, long nowMs) {
        return RealmCard3d.mobs(world, nowMs).stream()
                .filter(m -> m.kind() == kind)
                .findFirst()
                .orElseThrow();
    }

    @Test
    void aMobWalksBetweenTilesAtTheClientsPaceAndStandsInTheStrideItStoppedIn() {
        start(player(0, 130, 652, 4, 0), npc(0, 140, 652, 4));
        apply(READ + 640, tick(101, false, "\"p\":[[0,2,131,5,2]]", "\"p\":[[0,3,651,5,0]]"));
        CardRender.Mob p = mob(CardRender.Kind.PLAYER, READ + 640 + 16 * MobGait.FRAME_MS);
        assertEquals(centre(130) + 64, p.unitX(), "half way to the next tile after 16 frames");
        assertEquals(centre(652), p.unitZ());
        assertEquals(131, p.x(), "half way is the next tile's edge");
        assertEquals(16, p.stepFrame());
        assertEquals(2, p.dir(), "facing the way it walks");
        CardRender.Mob n = mob(CardRender.Kind.NPC, READ + 640 + 8 * MobGait.FRAME_MS);
        assertEquals(centre(652) - 32, n.unitZ());
        assertEquals(0, n.dir(), "north");

        CardRender.Mob stopped = mob(CardRender.Kind.PLAYER, READ + 640 + 100 * MobGait.FRAME_MS);
        assertEquals(centre(131), stopped.unitX());
        assertEquals(32, stopped.stepFrame(), "in the stride it stopped in");

        apply(READ + 1_280, tick(102, true, "\"u\":[" + player(0, 132, 652, 2, 0) + "]", "\"u\":[" + npc(0, 140, 651, 0) + "]"));
        CardRender.Mob on = mob(CardRender.Kind.PLAYER, READ + 1_280 + 8 * MobGait.FRAME_MS);
        assertEquals(centre(131) + 32, on.unitX(), "a full snapshot walks it on");
        assertEquals(40, on.stepFrame());
    }

    @Test
    void aMobThePublicIsNotSentIsPlacedAfreshWhenItShowsAgain() {
        start(player(0, 130, 652, 4, 0), npc(0, 140, 652, 4));
        apply(READ + 640, tick(101, false, "\"p\":[[0,18," + FeedWorld.OPTED_OUT + ",2,131]]", ""));
        assertTrue(RealmCard3d.mobs(world, READ + 700).stream().noneMatch(m -> m.kind() == CardRender.Kind.PLAYER),
                "not drawn while hidden");
        assertNull(world.gait("players", 0, READ + 700));
        apply(READ + 1_280, tick(102, false, "\"p\":[[0,18,0,2,132]]", ""));
        CardRender.Mob p = mob(CardRender.Kind.PLAYER, READ + 1_280 + 8 * MobGait.FRAME_MS);
        assertEquals(centre(132), p.unitX(), "placed where it shows, not walked from where it hid");
        assertEquals(0, p.stepFrame());

        assertTrue(PublicScope.hiddenTile(205, 430));
        apply(READ + 1_920, tick(103, false, "\"p\":[[0,2,205,3,430]]", ""));
        assertNull(world.gait("players", 0, READ + 2_000), "on a hidden tile");
        apply(READ + 2_560, tick(104, false, "\"u\":[" + player(0, 133, 652, 4, 0) + "]", ""));
        assertEquals(centre(133), mob(CardRender.Kind.PLAYER, READ + 2_600).unitX());
    }

    @Test
    void aLineABubbleABarAndASplatShowAsLongAsTheClientShowsThem() {
        start(player(0, 130, 652, 4, FeedWorld.DIALOGUE), npc(0, 140, 652, 4));
        apply(READ + 640, tick(101, false,
                "\"p\":[[0,14,\"Hello\",15,101,16,156,17,101,7,50,12,4,13,101]]",
                "\"p\":[[0,7,3,12,4,13,101,14,\"Hi\",15,101,18," + FeedWorld.DIALOGUE + "]]"));
        Overhead p = mob(CardRender.Kind.PLAYER, READ + 640 + 500).over();
        assertEquals(new Overhead("Hello", 156, 15, 4), p, "the bar's steps of 30 from the public's hits");
        Overhead n = mob(CardRender.Kind.NPC, READ + 640 + 500).over();
        assertEquals(new Overhead("Hi", -1, 12, 4), n, "3 of 7 hits: 12 steps of 30; an NPC has no bubble");

        Overhead later = mob(CardRender.Kind.PLAYER, READ + 640 + 1_000).over();
        assertEquals(-1, later.damage(), "the splat shows for 50 frames");
        assertEquals(15, later.healthStep());
        Overhead gone = mob(CardRender.Kind.PLAYER, READ + 640 + 3_000).over();
        assertNull(gone.message(), "a line shows for 150 frames");
        assertEquals(-1, gone.bubbleItem());
        assertEquals(15, gone.healthStep(), "the bar for 200");
        assertEquals(-1, mob(CardRender.Kind.PLAYER, READ + 640 + 4_000).over().healthStep());
    }

    @Test
    void theBarIsAsOfTheHit() {
        start(player(0, 130, 652, 4, 0), npc(0, 140, 652, 4));
        apply(READ + 640, tick(101, false, "\"p\":[[0,7,50,12,4,13,101]]", ""));
        apply(READ + 1_280, tick(102, false, "\"p\":[[0,7,99]]", ""));
        assertEquals(15, mob(CardRender.Kind.PLAYER, READ + 1_300).over().healthStep(),
                "the client learns a mob's hits only with a hit");
    }

    @Test
    void nothingFromAHiddenStretchShows() {
        assertTrue(PublicScope.hiddenTile(205, 430));
        start(player(0, 205, 430, 4, FeedWorld.DIALOGUE), npc(0, 140, 652, 4));
        apply(READ + 640, tick(101, false,
                "\"p\":[[0,14,\"Help\",15,101,16,156,17,101,7,50,12,4,13,101]]", ""));
        apply(READ + 1_280, tick(102, false, "\"p\":[[0,2,130,3,652]]", ""));
        assertEquals(Overhead.NONE, mob(CardRender.Kind.PLAYER, READ + 1_300).over(),
                "no line, bubble, bar or splat from the wilderness");

        String full = player(0, 130, 652, 4, FeedWorld.DIALOGUE)
                .replace("null,null,null,null,null,null,null," + FeedWorld.DIALOGUE,
                        "null,3,102,\"Psst\",102,null,null," + FeedWorld.DIALOGUE);
        apply(READ + 1_920, tick(103, true, "\"u\":[" + full + "]", ""));
        assertEquals(Overhead.NONE, mob(CardRender.Kind.PLAYER, READ + 1_940).over(),
                "none a full snapshot brings: it may have come while the mob was hidden");
    }

    @Test
    void aLineSaidInPublicChatIsNotDrawn() {
        start(player(0, 130, 652, 4, 0), npc(0, 140, 652, 4));
        apply(READ + 640, tick(101, false, "\"p\":[[0,14,\"Selling\",15,101]]", ""));
        assertNull(mob(CardRender.Kind.PLAYER, READ + 700).over().message());
    }
}
