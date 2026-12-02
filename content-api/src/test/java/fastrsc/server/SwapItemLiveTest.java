package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Item;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** An admin's {@code ::swapitem} on a live Uranium world. Runs only with {@code -Dfastrsc.dataRoot}. */
class SwapItemLiveTest {

    private static final int ADMIN = 1;
    private static final int USER = 10;
    private static final int BRONZE_PICKAXE = 156;
    private static final int IRON_AXE = 12;

    /**
     * {@code ::swapitem 1 12 holder} (Admins.java:1887-1987): the item in the holder's second slot becomes an iron axe
     * where it lies ({@code Item.setCatalogId}, Item.java:93-95), and both are told.
     */
    @Test
    void swapItemChangesTheSlotsItemInPlace(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("staffer", ADMIN, 120, 648),
                        new ContentLiveWorld.Character("holder", USER, 121, 648));
                ContentLiveWorld.Client staff = live.logIn("staffer");
                ContentLiveWorld.Client holder = live.logIn("holder")) {
            Item second = new Item(BRONZE_PICKAXE, 1, false, false);
            live.of("holder", p -> {
                p.inventory.clear();
                p.inventory.add(new Item(BRONZE_PICKAXE, 1, false, false));
                p.inventory.add(second);
                return true;
            });
            live.ticks(2);
            staff.command("swapitem 1 12 holder");
            ContentLiveWorld.waitFor(() -> staff.text().contains("was replaced by Item ID @mag@12@whi@"), "the admin told:\n" + live.log());
            assertEquals(List.of(BRONZE_PICKAXE, IRON_AXE), live.of("holder", p -> p.inventory.stream().map(i -> i.id).toList()));
            assertSame(second, live.of("holder", p -> p.inventory.get(1)), "the same item, changed where it lies");
            ContentLiveWorld.waitFor(() -> holder.text().contains("Your items have been modified by an admin"), "the holder told");
            assertTrue(staff.text().contains("Item ID @cya@156@whi@"), staff.text());
        }
    }
}
