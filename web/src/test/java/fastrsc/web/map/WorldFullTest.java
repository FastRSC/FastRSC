package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.map.FeedWorld;
import fastrsc.map.ViewScope;
import java.util.Map;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * A world is full ({@link WorldsEndpoint#full}) at its realm's capacity ({@link WorldCapacity}), counting every player the
 * feed sends, hidden staff too, as the login's {@code max_players} test counts the world list.
 */
class WorldFullTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    @Test
    void aWorldIsFullAtItsCapacityCountingHiddenStaff() {
        FeedWorld w = new FeedWorld(1);
        w.apply(MAPPER.readTree("{\"e\":\"hello\",\"d\":{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,"
                + "\"columns\":" + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}"), 0);
        w.apply(MAPPER.readTree("{\"e\":\"tick\",\"d\":{\"tick\":1,\"full\":true,\"players\":{\"u\":["
                + "[1,0,200,650,\"A\",2,null,10,10,3,\"l\",null,null,null,null,null,null,null,null,10],"
                + "[2,0,201,650,\"B\",2,null,10,10,3,\"l\",null,null,null,null,null,null,null,4,1]]}}}"), 640);
        assertEquals(1, ((Number) ViewScope.PUBLIC.listing(w).get("players")).intValue(), "the public's count");
        assertTrue(WorldsEndpoint.full(w, 2), "the hidden staff member fills the second place");
        assertFalse(WorldsEndpoint.full(w, 3));
    }

    @Test
    void theCapacityIsTheConfsMaxPlayersAtMostTheWorldListsSlots() {
        WorldCapacity c = new WorldCapacity(Map.of("small", 50, "big", 5000));
        assertEquals(50, c.fullAt("small"));
        assertEquals(2000, c.fullAt("big"), "the world list's slots");
        assertEquals(2000, c.fullAt("unnamed"));
        assertEquals(2000, WorldCapacity.SLOTS_ONLY.fullAt("small"), "the map without the website");
    }
}
