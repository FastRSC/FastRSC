package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.model.player.Item;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** A plugin's give of a stackable to a nearly full stack, on a live Uranium world. Runs only with {@code -Dfastrsc.dataRoot}. */
class StackOverflowLiveTest {

    private static final int ADMIN = 1;
    private static final int COINS = 10;
    private static final int PICKAXE = 156;

    /**
     * An admin's {@code ::item 10 100} (Admins.java:1003) to a stack five short of the limit: the stack is filled and the
     * other 95 are a second stack in a new last slot (Inventory.java:198-226).
     */
    @Test
    void aGiveThatOverflowsAStackFillsItAndStartsASecond(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("staffer", ADMIN, 120, 648));
                ContentLiveWorld.Client client = live.logIn("staffer")) {
            live.of("staffer", p -> {
                p.inventory.clear();
                p.inventory.add(new Item(COINS, Integer.MAX_VALUE - 5, false, false));
                return true;
            });
            live.ticks(2);
            client.command("item 10 100");
            ContentLiveWorld.waitFor(() -> client.text().contains("You have spawned 100 "), "the command's answer:\n" + live.log());
            List<List<Integer>> held = live.of("staffer", p -> p.inventory.stream().map(i -> List.of(i.id, i.amount)).toList());
            assertEquals(List.of(List.of(COINS, Integer.MAX_VALUE), List.of(COINS, 95)), held);
        }
    }

    /**
     * {@code ::noteditem 156 100} (Admins.java:1005) to a stack of notes five short of the limit: upstream makes the
     * second stack without the note (Inventory.java:203); a deliberate deviation (design §2, U164) keeps it noted.
     */
    @Test
    void theRestOfAGiveOfNotesStaysNoted(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("staffer", ADMIN, 120, 648));
                ContentLiveWorld.Client client = live.logIn("staffer")) {
            live.of("staffer", p -> {
                p.inventory.clear();
                p.inventory.add(new Item(PICKAXE, Integer.MAX_VALUE - 5, true, false));
                return true;
            });
            live.ticks(2);
            client.command("noteditem 156 100");
            ContentLiveWorld.waitFor(() -> client.text().contains("You have spawned 100 "), "the command's answer:\n" + live.log());
            List<List<Object>> held = live.of("staffer", p -> p.inventory.stream().map(i -> List.<Object>of(i.id, i.amount, i.noted)).toList());
            assertEquals(List.of(List.of(PICKAXE, Integer.MAX_VALUE, true), List.of(PICKAXE, 95, true)), held);
        }
    }

    /**
     * {@code ::item 10 100} to a stack five short of the limit in a full inventory: upstream drops the other 95 and
     * leaves the stack unfilled, losing five (Inventory.java:206-215); a deliberate deviation (design §2, U164) fills
     * it. The add answers false, as upstream's (Admins.java:1023-1025).
     */
    @Test
    void aGiveThatOverflowsInAFullInventoryFillsTheStackAndDropsTheRest(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("staffer", ADMIN, 120, 648));
                ContentLiveWorld.Client client = live.logIn("staffer")) {
            live.of("staffer", p -> {
                p.inventory.clear();
                p.inventory.add(new Item(COINS, Integer.MAX_VALUE - 5, false, false));
                while (p.inventory.size() < fastrsc.server.model.player.Player.INVENTORY_SIZE) {
                    p.inventory.add(new Item(PICKAXE, 1, false, false));
                }
                return true;
            });
            live.ticks(2);
            client.command("item 10 100");
            ContentLiveWorld.waitFor(() -> client.text().contains("Something went wrong spawning 100 "), "the command's answer:\n" + live.log());
            assertEquals(Integer.MAX_VALUE, (int) live.of("staffer", p -> p.inventory.get(0).amount), "the stack is filled");
            assertEquals(fastrsc.server.model.player.Player.INVENTORY_SIZE, (int) live.of("staffer", p -> p.inventory.size()));
            List<Integer> dropped = live.call(world -> {
                List<Integer> out = new java.util.ArrayList<>();
                world.ground.forEachTile((tile, list) -> {
                    for (fastrsc.server.model.GroundItem g : list) {
                        if (g.x == 120 && g.y == 648 && g.id == COINS) {
                            out.add(g.amount);
                        }
                    }
                });
                return out;
            });
            assertEquals(List.of(95), dropped, "the rest at the player's feet");
        }
    }
}
