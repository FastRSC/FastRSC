package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import fastrsc.server.model.player.Item;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * An item's option sent for a note's slot is refused with "Nothing interesting happens", as a use of a note is
 * (ItemUseOnItem.java:42-45), and reaches no plugin: a deliberate deviation (design §2, D-noted-inventory-option).
 * Upstream hands it to the plugins (ItemActionHandler.java:93), which run the item's option on the note. No stock
 * client offers a note's options, so the packets here are crafted. On a live Cabbage world (bank notes on) over
 * sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
@Tag("cabbage")
class NotedItemOptionLiveTest {

    private static final int DISK_OF_RETURNING = 387;
    private static final int CASKET = 549;
    private static final String REFUSAL = "Nothing interesting happens";

    /** The custom client's ITEM_COMMAND (90): the slot, the amount, the command's index. */
    private static void option(ContentLiveWorld.Client client, int slot) throws Exception {
        client.send(90, ByteBuffer.allocate(7).putShort((short) slot).putInt(1).put((byte) 0).array());
    }

    private static List<String> held(ContentLiveWorld live, String name) throws Exception {
        return live.of(name, p -> {
            List<String> out = new ArrayList<>();
            for (Item i : p.inventory) {
                out.add(i.id + (i.noted ? " noted x" : " x") + i.amount);
            }
            return out;
        });
    }

    @Test
    void aNotedDiskOfReturningInTheBlackHoleIsRefusedAndKept(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "rsccabbage.conf", Map.of(), new ContentLiveWorld.Character("spinner", 10, 305, 3300));
                ContentLiveWorld.Client client = live.logIn("spinner")) {
            live.of("spinner", p -> {
                p.inventory.clear();
                p.inventory.add(new Item(DISK_OF_RETURNING, 1, true, false));
                p.inventory.add(new Item(DISK_OF_RETURNING, 1, false, false));
                return null;
            });
            live.ticks(3);
            assertFalse(client.text().contains(REFUSAL), "nothing refused yet");
            option(client, 0);
            ContentLiveWorld.waitFor(() -> client.text().contains(REFUSAL), "the refusal");
            live.ticks(3);
            assertFalse(client.text().contains("You spin your disk"), "the noted disk is not spun");
            assertEquals(List.of(305, 3300), live.of("spinner", p -> List.of(p.x, p.y)), "still in the black hole");
            assertEquals(List.of(DISK_OF_RETURNING + " noted x1", DISK_OF_RETURNING + " x1"), held(live, "spinner"));
            // The disk itself spins from the same packet.
            option(client, 1);
            ContentLiveWorld.waitFor(() -> List.of(311, 3348).equals(live.of("spinner", p -> List.of(p.x, p.y))), "out of the black hole");
            assertEquals(List.of(DISK_OF_RETURNING + " noted x1"), held(live, "spinner"));
        }
    }

    @Test
    void aNotedCasketIsRefusedAndStaysNoted(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "rsccabbage.conf", Map.of(), new ContentLiveWorld.Character("opener", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("opener")) {
            live.of("opener", p -> {
                p.inventory.clear();
                p.inventory.add(new Item(CASKET, 2, true, false));
                return null;
            });
            live.ticks(3);
            assertFalse(client.text().contains(REFUSAL), "nothing refused yet");
            option(client, 0);
            ContentLiveWorld.waitFor(() -> client.text().contains(REFUSAL), "the refusal");
            live.ticks(4);
            assertFalse(client.text().contains("you open the casket"), "the noted casket is not opened");
            assertEquals(List.of(CASKET + " noted x2"), held(live, "opener"));
        }
    }
}
