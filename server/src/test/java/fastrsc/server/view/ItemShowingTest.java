package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.player.Player;
import fastrsc.world.defs.ItemDef;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * When another's drop shows to a player, for every item id, on a members' world and a free one: as its definition's
 * members-only and untradable flags give it (GroundItem.java:147-166), and an id with no definition failing as it does.
 */
class ItemShowingTest {

    @Test
    void every_items_showing_is_its_definitions() throws Exception {
        for (String member : List.of("true", "false")) {
            GameWorld world = TestWorld.of("uranium.conf", Map.of("member_world", member));
            Player viewer = TestWorld.player(world, "viewer", 0, 130, 650);
            viewer.profile = fastrsc.server.protocol.ClientProfile.of(10010,
                    new fastrsc.server.protocol.ClientProfile.LoginLimits(Integer.MAX_VALUE, 793, 1188, 213, 228, 40, false),
                    false);
            List<ItemDef> defs = world.image.definitions().items();
            long shows = world.scaledGameMs(64000) + 1;
            int ownerOnly = 0;
            for (int id = 0; id < defs.size(); id++) {
                ItemDef def = defs.get(id);
                boolean hidden = def.isMembersOnly() && !world.config.game().memberWorld() || def.isUntradable();
                ownerOnly += hidden ? 1 : 0;
                GroundItem g = new GroundItem(id, 1, false, 12345L, 0, 131, 651, null);
                assertEquals(hidden ? Long.MAX_VALUE : shows, ViewUpdater.itemVisibleFrom(world, g, viewer),
                        "item " + id + " on member_world=" + member);
            }
            assertTrue(member.equals("true") || ownerOnly > 0, "a free world hides members' items");
            GroundItem undefined = new GroundItem(defs.size(), 1, false, 12345L, 0, 131, 651, null);
            assertThrows(NullPointerException.class, () -> ViewUpdater.itemVisibleFrom(world, undefined, viewer));
        }
    }
}
