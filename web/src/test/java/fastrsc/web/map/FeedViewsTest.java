package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.Map;
import java.util.Set;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.json.JsonMapper;

/**
 * The feed's views frames as the world takes them, binary and JSON alike ({@link FeedWorld#views}): each view's scenery
 * cells and sorted keys, a player gone as none; a view kept only of a player followed.
 */
class FeedViewsTest {

    /**
     * Player 3's view, cells 2, players 1 and 7, NPC 300, no item; player 9 gone. Each list a count and the gaps between
     * its keys, each less one, from -1.
     */
    private static final byte[] BINARY = {64, 101, 2, 3, 3, 2, 1, 5, 1, (byte) 0xAC, 2, 0, 9, 0};

    @Test
    void aBinaryAndAJsonFrameSayTheSame() {
        Map<Long, FeedWorld.View> b = FeedWorld.views(BINARY, 0, BINARY.length);
        Map<Long, FeedWorld.View> j = FeedWorld.views(JsonMapper.builder()
                .build()
                .readTree("{\"tick\":101,\"players\":[{\"key\":3,\"cells\":2,\"players\":[7,1],\"npcs\":[300],"
                        + "\"ground\":[]},{\"key\":9,\"gone\":true}]}"));
        for (Map<Long, FeedWorld.View> v : java.util.List.of(b, j)) {
            assertEquals(Set.of(3L, 9L), v.keySet());
            FeedWorld.View three = v.get(3L);
            assertEquals(2, three.cells());
            assertArrayEquals(new long[] {1, 7}, three.players());
            assertArrayEquals(new long[] {300}, three.npcs());
            assertArrayEquals(new long[0], three.ground());
            assertTrue(three.holds("players", 7));
            assertNull(v.get(9L));
        }
    }

    @Test
    void aCutOrPaddedFrameIsRefused() {
        assertThrows(FeedWorld.BadFrame.class, () -> FeedWorld.views(BINARY, 0, BINARY.length - 1));
        byte[] padded = java.util.Arrays.copyOf(BINARY, BINARY.length + 1);
        assertThrows(FeedWorld.BadFrame.class, () -> FeedWorld.views(padded, 0, padded.length));
    }

    @Test
    void onlyTheViewsOfPlayersFollowedAreKept() {
        FeedWorld world = new FeedWorld(1);
        world.view(Set.of(3L));
        world.views(FeedWorld.views(BINARY, 0, BINARY.length));
        assertEquals(2, world.view(3L).cells());
        world.view(Set.of());
        assertNull(world.view(3L), "a view no longer followed goes");
    }
}
