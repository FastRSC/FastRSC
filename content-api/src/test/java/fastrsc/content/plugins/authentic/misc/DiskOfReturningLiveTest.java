package fastrsc.content.plugins.authentic.misc;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.ContentLiveWorld;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The disk of returning, spun in Thordur's black hole, takes the player out and is used up (DiskOfReturning.java:17-21).
 * The inventory option is not refused on a noted disk (ItemActionHandler.java:61), whose removal of an un-noted one then
 * takes nothing, and upstream teleports anyway: a free escape, as often as asked. Here the option on a note is refused
 * at the packet (D-noted-inventory-option), and behind it the plugin teleports only with a disk to take,
 * a deliberate deviation (design §2, U182).
 * On a live Uranium world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class DiskOfReturningLiveTest {

    private static final int DISK_OF_RETURNING = 387;
    /** The black hole (Point.java's {@code onBlackHole}) and the disk's way out (DiskOfReturning.java:19). */
    private static final int HOLE_X = 305;
    private static final int HOLE_Y = 3300;
    private static final int[] OUT = {311, 3348};

    private static Map<String, Integer> held(ContentLiveWorld live) throws Exception {
        return live.of("spinner", p -> {
            Map<String, Integer> out = new TreeMap<>();
            for (fastrsc.server.model.player.Item i : p.inventory) {
                out.merge(i.id + (i.noted ? " noted" : ""), i.amount, Integer::sum);
            }
            return out;
        });
    }

    private static int[] spin(ContentLiveWorld live, ContentLiveWorld.Client client, boolean noted, String answer) throws Exception {
        live.of("spinner", p -> {
            p.inventory.clear();
            p.inventory.add(new fastrsc.server.model.player.Item(DISK_OF_RETURNING, 1, noted, false));
            return null;
        });
        live.ticks(3);
        // The disk's option (slot 0, amount 1, its first command).
        client.send(90, ByteBuffer.allocate(7).putShort((short) 0).putInt(1).put((byte) 0).array());
        ContentLiveWorld.waitFor(() -> client.text().contains(answer), answer);
        live.ticks(3);
        return live.of("spinner", p -> new int[] {p.x, p.y});
    }

    @Test
    void aNotedDiskTakesNoOneOut(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("spinner", 10, HOLE_X, HOLE_Y));
                ContentLiveWorld.Client client = live.logIn("spinner")) {
            assertArrayEquals(new int[] {HOLE_X, HOLE_Y}, spin(live, client, true, "Nothing interesting happens"), "still in the black hole");
            assertEquals(Map.of(DISK_OF_RETURNING + " noted", 1), held(live), "the noted disk kept");
        }
    }

    @Test
    void aDiskTakesThePlayerOutAndIsUsedUp(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("spinner", 10, HOLE_X, HOLE_Y));
                ContentLiveWorld.Client client = live.logIn("spinner")) {
            assertArrayEquals(OUT, spin(live, client, false, "You spin your disk of returning"), "out of the black hole");
            assertEquals(Map.of(), held(live), "the disk used up");
        }
    }
}
