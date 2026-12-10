package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.map.FeedWorld;
import fastrsc.map.PublicScope;
import fastrsc.testing.TestInputs;
import fastrsc.web.map.card3d.CardAngle;
import fastrsc.web.map.card3d.CardCamera;
import fastrsc.web.map.card3d.CardRender;
import java.awt.image.BufferedImage;
import java.nio.file.Path;
import java.util.List;
import java.util.Objects;
import openrsc.bot.render.MobGait;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The cards' skulls, projectiles and teleport bubbles as the public's game client has them: a player's skull over its
 * head; a projectile from where its caster's walk has brought it to where its victim's has, for its 40 frames from when
 * the frame of its tick was read, a caster's new one replacing it, and none from or at a mob the public did not hold
 * since its tick; a teleport bubble for its 51 frames. Nothing in the hidden area or the wilderness: no player or NPC there, no projectile from or at one,
 * no bubble there or giving one away, and a card of the hidden area with such a crowd is the card of the land alone.
 */
class CardEventsTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final String LOOK = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";
    private static final int TILE = FeedWorld.TILE_UNITS;
    private static final long READ = 1_000_000;
    private static final long FRAME = MobGait.FRAME_MS;

    private final FeedWorld world = new FeedWorld(1);

    private void apply(long readMs, String frame) {
        world.apply(MAPPER.readTree(frame), readMs);
    }

    private static String player(int key, int x, int z, long skull, long flags) {
        return "[" + key + ",0," + x + "," + z + ",\"P" + key + "\",4,null,99,99,90,\"" + LOOK + "\","
                + (skull == 0 ? "null" : skull) + ",null,null,null,null,null,null," + flags + "]";
    }

    private static String npc(int key, int x, int z, long flags) {
        return "[" + key + ",95," + x + "," + z + ",\"Man\",4,null,7,7,2,null,null,null,null,null,null,null,null,"
                + flags + "]";
    }

    private void start(String players, String npcs) {
        apply(READ, "{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"columns\":"
                + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}");
        apply(READ, "{\"e\":\"tick\",\"d\":{\"tick\":100,\"full\":true,\"players\":{\"u\":[" + players
                + "]},\"npcs\":{\"u\":[" + npcs + "]}}}");
    }

    private void events(long readMs, long tick, String body) {
        apply(readMs, "{\"e\":\"tick\",\"d\":{\"tick\":" + tick + "," + body + "}}");
    }

    private static int centre(int tile) {
        return tile * TILE + TILE / 2;
    }

    @Test
    void aSkullAProjectileAndATeleportBubbleShowAsLongAsTheClientShowsThem() {
        start(player(0, 130, 652, 1, 0) + "," + player(1, 134, 652, 0, 0), npc(0, 140, 652, 0));
        events(READ + 640, 101, "\"projectiles\":[[\"players\",0,\"npcs\",0,2],[\"npcs\",0,\"players\",1,1]],"
                + "\"bubbles\":[[132,652,0,0,132,652]]");

        List<CardRender.Mob> mobs = RealmCard3d.mobs(world, READ + 700);
        assertEquals(1, mobs.stream().filter(m -> m.unitX() == centre(130)).findFirst().orElseThrow().over().skull(),
                "the skulled player's skull");
        assertEquals(0, mobs.stream().filter(m -> m.unitX() == centre(134)).findFirst().orElseThrow().over().skull());

        long at = READ + 640 + 10 * FRAME;
        assertEquals(
                List.of(
                        new CardRender.Shot(centre(130), centre(652), centre(140), centre(652), 0, 2, 30),
                        new CardRender.Shot(centre(140), centre(652), centre(134), centre(652), 95, 1, 30)),
                RealmCard3d.shots(world, at),
                "10 frames into their 40, from caster to victim; an NPC's from its own height");
        assertEquals(List.of(new CardRender.Bubble(132, 652, 0, 10)), RealmCard3d.bubbles(world, at));

        assertEquals(1, RealmCard3d.shots(world, READ + 640 + 39 * FRAME).getFirst().range(), "its last frame");
        assertEquals(List.of(), RealmCard3d.shots(world, READ + 640 + 40 * FRAME), "landed");
        assertEquals(50, RealmCard3d.bubbles(world, READ + 640 + 50 * FRAME).getFirst().time(), "its last frame");
        assertEquals(List.of(), RealmCard3d.bubbles(world, READ + 640 + 51 * FRAME), "gone");
    }

    @Test
    void aCastersNewProjectileReplacesTheOneInFlight() {
        start(player(0, 130, 652, 0, 0) + "," + player(1, 134, 652, 0, 0), npc(0, 140, 652, 0));
        events(READ + 640, 101, "\"projectiles\":[[\"players\",0,\"npcs\",0,2]]");
        events(READ + 1280, 102, "\"projectiles\":[[\"players\",0,\"players\",1,3]]");
        assertEquals(List.of(new CardRender.Shot(centre(130), centre(652), centre(134), centre(652), 0, 3, 38)),
                RealmCard3d.shots(world, READ + 1280 + 2 * FRAME), "only the newer");
    }

    @Test
    void noProjectileFromOrAtAMobThePublicDidNotHoldSinceItsTick() {
        start(player(0, 130, 652, 0, 0), npc(0, 140, 652, 0));
        events(READ + 20, 101, "\"projectiles\":[[\"players\",0,\"npcs\",0,2]],"
                + "\"players\":{\"p\":[[0,18," + FeedWorld.OPTED_OUT + "]]}");
        assertEquals(List.of(), RealmCard3d.shots(world, READ + 40), "its caster hidden");
        events(READ + 40, 102, "\"players\":{\"p\":[[0,18,0]]}");
        assertEquals(List.of(), RealmCard3d.shots(world, READ + 60), "its caster shown again only after it");
    }

    @Test
    void nothingInTheHiddenAreaOrTheWildernessIsDrawn() throws Exception {
        assertTrue(PublicScope.hiddenTile(205, 430));
        assertTrue(PublicScope.hiddenTile(203, 428));
        start(player(0, 130, 652, 0, 0) + "," + player(1, 205, 430, 1, 0) + "," + player(2, 220, 300, 1, 1) + ","
                        + player(3, 136, 652, 0, 0),
                npc(0, 140, 652, 0) + "," + npc(1, 203, 428, 0));
        events(READ + 640, 101, "\"projectiles\":[[\"players\",0,\"npcs\",0,2],[\"players\",3,\"npcs\",1,2],"
                + "[\"npcs\",1,\"players\",0,1],[\"players\",1,\"npcs\",0,1],[\"players\",2,\"players\",0,1]],"
                + "\"bubbles\":[[131,652,0,0,131,652],[204,429,0,0,204,429],[132,652,1,1,220,300]]");
        long at = READ + 640 + 5 * FRAME;
        List<CardRender.Mob> mobs = RealmCard3d.mobs(world, at);
        assertEquals(3, mobs.size(), "the players and the NPC outside: " + mobs);
        assertTrue(mobs.stream().allMatch(m -> m.unitZ() == centre(652)), "neither of the hidden area: " + mobs);
        assertEquals(
                List.of(new CardRender.Shot(centre(130), centre(652), centre(140), centre(652), 0, 2, 35)),
                RealmCard3d.shots(world, at),
                "only the projectile between the two outside");
        assertEquals(List.of(new CardRender.Bubble(131, 652, 0, 5)), RealmCard3d.bubbles(world, at),
                "not the bubble in the hidden area, nor the one giving away a player in the wilderness");

        CardRender.Inputs in = Objects.requireNonNull(CardRender.Inputs.of(TestInputs.dataRoot(),
                Path.of("rsccoleslaw.conf"), Path.of(System.getProperty("fastrsc.web.clientCache"))), "the inputs");
        try (CardRender r = new CardRender(in, in.defs(), 320, 320)) {
            CardCamera cam = new CardCamera(204.5, 429.5, 0, r.standAt(0, 204, 429), 6);
            CardAngle angle = CardAngle.ALL.getFirst();
            BufferedImage crowd = r.draw(cam, angle, mobs, RealmCard3d.scenery(world), RealmCard3d.shots(world, at),
                    RealmCard3d.bubbles(world, at), 46);
            BufferedImage land = r.draw(cam, angle, List.of(), List.of(), 46);
            int differ = 0;
            for (int y = 0; y < 320; y++) {
                for (int x = 0; x < 320; x++) {
                    if (crowd.getRGB(x, y) != land.getRGB(x, y)) {
                        differ++;
                    }
                }
            }
            assertEquals(0, differ, "a card of the hidden area draws none of the crowd there");
        }
    }
}
