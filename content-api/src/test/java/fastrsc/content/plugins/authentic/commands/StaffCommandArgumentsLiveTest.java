package fastrsc.content.plugins.authentic.commands;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.ContentLiveWorld;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Staff commands given missing or wrong arguments end without throwing, a deliberate deviation (design §2, U80): in
 * upstream each throws, and the server logs the exception. {@code ::language} with one name reads {@code args[1]}
 * (RegularPlayer.java:467); {@code ::setrobes} and {@code ::becomenpc} with none read {@code args[0]} after their usage
 * line (PlayerModerator.java:840, :954); {@code ::debugregion} with one argument reads {@code args[3]}
 * (Development.java:765); {@code ::fishingrate} of an unknown spot reads no definition (:834); {@code ::npcfightevent}
 * with no such NPC near reads it (Admins.java:2612); {@code ::quickauction} on a world without the auction house reads
 * its null market (:1199, ActionSender.java:2296). On a live Uranium world, which has no auction house, with its
 * content over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class StaffCommandArgumentsLiveTest {

    /** The admin group (Player.isAdmin), which every one of these commands takes. */
    private static final int ADMIN = 1;

    @Test
    void eachEndsWithoutThrowing(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648));
                ContentLiveWorld.Client client = live.logIn("staffer")) {
            live.ticks(2);
            for (String command : List.of("language staffer", "setrobes", "becomenpc", "debugregion true", "fishingrate nowhere 50",
                    "npcfightevent 9999 11", "quickauction")) {
                client.command(command);
                live.ticks(3);
                assertNotNull(live.of("staffer", p -> p), "still in the world after ::" + command);
                assertFalse(live.log().contains("content: plugin threw"), "::" + command + " threw");
            }
        }
    }

    /**
     * The commands that parse a number from their arguments end where the parse of a name would throw, as the sites above
     * do: {@code ::unhash} with none or a name (Admins.java:251), {@code ::item}'s amount (:984), {@code ::getnpcstats},
     * {@code ::strpotnpc}, {@code ::combatstylenpc} and {@code ::setnpcstats} (:2658, :2685, :2712, :2743-2747),
     * {@code ::cycleclothing}'s delay (Development.java:624), the levels and trials of {@code ::fishingrate},
     * {@code ::protodarts} and {@code ::lograte} (:805, :875, :900), {@code ::points} (:961), and {@code ::droptest} on its
     * own thread (:998). Nothing is given: no item is spawned and no points are set.
     */
    @Test
    void eachNumberGivenANameEnds(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648));
                ContentLiveWorld.Client client = live.logIn("staffer")) {
            live.ticks(2);
            int carried = live.of("staffer", p -> p.inventory.size());
            List<String> threw = new ArrayList<>();
            for (String command : List.of("unhash", "unhash staffer", "item 10 staffer", "getnpcstats staffer", "strpotnpc staffer",
                    "combatstylenpc staffer", "setnpcstats staffer 1 1 1 1", "cycleclothing staffer", "cycleclothing",
                    "fishingrate shark staffer", "fishingrate shark 50 staffer", "protodarts staffer", "protodarts 50 staffer",
                    "lograte normal staffer bronze", "lograte normal 50 bronze staffer", "points staffer", "droptest staffer")) {
                int before = throwsIn(live.log());
                client.command(command);
                live.ticks(3);
                assertNotNull(live.of("staffer", p -> p), "still in the world after ::" + command);
                if (throwsIn(live.log()) > before) {
                    threw.add(command);
                }
            }
            assertEquals(List.of(), threw, live.log());
            int carriedAfter = live.of("staffer", p -> p.inventory.size());
            assertEquals(carried, carriedAfter, "no item spawned");
            long points = live.of("staffer", p -> p.openPkPoints);
            assertEquals(0L, points, "no points set");
        }
    }

    /** A plugin's throw, or the drop test's on its own thread. */
    private static int throwsIn(String log) {
        return log.split("content: plugin threw|NumberFormatException", -1).length - 1;
    }
}
