package openrsc.mapbake;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import openrsc.gamedata.ServerData;
import openrsc.nav.RealDefs;
import org.junit.jupiter.api.Test;

class ItemViewsTest {

    @Test
    void aWornItemBlocksTheSlotsWhoseEveryItemWouldTakeItOff() {
        for (ServerData data : List.of(RealDefs.serverData(), RealDefs.serverData(RealDefs.COLESLAW))) {
            Map<Integer, Map<String, Object>> full = ItemViews.full(data.itemDefs(), data::affectedTypes);
            Map<String, Object> twoHander = byName(full, "Iron 2-handed Sword");
            assertEquals("weapon", twoHander.get("slot"));
            assertEquals(List.of("shield"), twoHander.get("blocks"), "a 2-hander leaves no hand for a shield");
            assertEquals(List.of("gloves"), byName(full, "Iron Plate Mail Body").get("blocks"));
            assertEquals(List.of("boots"), byName(full, "Iron Plate Mail Legs").get("blocks"));
            assertNull(byName(full, "Iron Short Sword").get("blocks"), "a sword and a shield go together");
            assertNull(byName(full, "Amulet of accuracy").get("blocks"));
        }
    }

    @Test
    void everyBlockingItemListed() {
        // Each kind of item that blocks a slot, by the slots it blocks: printed for the reviewer's eye.
        Map<String, Integer> kinds = new TreeMap<>();
        ServerData data = RealDefs.serverData();
        ItemViews.full(data.itemDefs(), data::affectedTypes).forEach((id, row) -> {
            if (row.containsKey("blocks")) {
                kinds.merge(row.get("slot") + " -> " + row.get("blocks"), 1, Integer::sum);
            }
        });
        System.out.println("blocking items: " + kinds);
        assertEquals(true, kinds.size() >= 3, kinds.toString());
    }

    private static Map<String, Object> byName(Map<Integer, Map<String, Object>> full, String name) {
        return full.values().stream()
                .filter(r -> name.equalsIgnoreCase((String) r.get("name")))
                .findFirst()
                .orElseThrow(() -> new AssertionError("no " + name));
    }
}
