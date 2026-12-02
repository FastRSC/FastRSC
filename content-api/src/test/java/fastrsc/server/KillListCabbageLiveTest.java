package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** {@code ::kills} on a live Cabbage world, over a socket. Runs only with {@code -Dfastrsc.dataRoot}. */
@Tag("cabbage")
class KillListCabbageLiveTest {

    private static final int USER = 10;
    /** A rat's and a chicken's ids, which share a bucket of sixteen. */
    private static final int RAT = 19;
    private static final int CHICKEN = 3;
    /** The custom client's logout request. */
    private static final int LOGOUT = 102;

    /**
     * The kill list's box (RegularPlayer.java:1148-1160) names the NPCs in the order of the player's {@code HashMap}
     * (Player.java:111): of two ids in one bucket, the one killed first comes first, whichever is the lower.
     */
    @Test
    void theKillListOfTwoIdsInOneBucketNamesTheFirstKilledFirst(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "rsccabbage.conf", Map.of(), new ContentLiveWorld.Character("slayer", USER, 120, 648),
                        new ContentLiveWorld.Character("hunter", USER, 121, 648));
                ContentLiveWorld.Client slayer = live.logIn("slayer");
                ContentLiveWorld.Client hunter = live.logIn("hunter")) {
            live.of("slayer", p -> {
                p.putKills(RAT, 2);
                p.putKills(CHICKEN, 1);
                return true;
            });
            live.of("hunter", p -> {
                p.putKills(CHICKEN, 1);
                p.putKills(RAT, 2);
                return true;
            });
            live.ticks(2);
            slayer.command("kills");
            hunter.command("kills");
            for (int i = 0; i < 10 && !(slayer.text().contains("Total Kills:") && hunter.text().contains("Total Kills:")); i++) {
                live.ticks(2);
            }
            assertTrue(slayer.text().contains("NPC Kill List for slayer % %Rat (level 8): 2, Chicken (level 3): 1%Total Kills:"), "the rat first:\n" + slayer.text() + live.log());
            assertTrue(hunter.text().contains("NPC Kill List for hunter % %Chicken (level 3): 1, Rat (level 8): 2%Total Kills:"), "the chicken first:\n" + hunter.text() + live.log());
        }
    }

    /**
     * After a relog the list is in the same order: the store keeps the kill counts in the order they were first put, and
     * the login puts them back in it (PlayerService.java:363-369), as upstream's rows come back in their insertion order.
     */
    @Test
    void theKillListKeepsItsOrderAcrossARelog(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "rsccabbage.conf", Map.of(), new ContentLiveWorld.Character("slayer", USER, 120, 648),
                        new ContentLiveWorld.Character("hunter", USER, 121, 648))) {
            try (ContentLiveWorld.Client slayer = live.logIn("slayer"); ContentLiveWorld.Client hunter = live.logIn("hunter")) {
                live.of("slayer", p -> {
                    p.putKills(RAT, 2);
                    p.putKills(CHICKEN, 1);
                    return true;
                });
                live.of("hunter", p -> {
                    p.putKills(CHICKEN, 1);
                    p.putKills(RAT, 2);
                    return true;
                });
                live.ticks(2);
                // A logout the world refuses (Player.java:818-829) is asked again until it is taken.
                for (int i = 0; i < 40 && (live.of("slayer", p -> p) != null || live.of("hunter", p -> p) != null); i++) {
                    if (live.of("slayer", p -> p) != null) {
                        slayer.send(LOGOUT);
                    }
                    if (live.of("hunter", p -> p) != null) {
                        hunter.send(LOGOUT);
                    }
                    live.ticks(2);
                }
                assertTrue(live.of("slayer", p -> p) == null && live.of("hunter", p -> p) == null, "both logged out");
            }
            try (ContentLiveWorld.Client slayer = live.logIn("slayer"); ContentLiveWorld.Client hunter = live.logIn("hunter")) {
                live.ticks(2);
                slayer.command("kills");
                hunter.command("kills");
                for (int i = 0; i < 10 && !(slayer.text().contains("Total Kills:") && hunter.text().contains("Total Kills:")); i++) {
                    live.ticks(2);
                }
                assertTrue(slayer.text().contains("NPC Kill List for slayer % %Rat (level 8): 2, Chicken (level 3): 1%Total Kills:"),
                        "the rat first after the relog:\n" + slayer.text() + live.log());
                assertTrue(hunter.text().contains("NPC Kill List for hunter % %Chicken (level 3): 1, Rat (level 8): 2%Total Kills:"),
                        "the chicken first after the relog:\n" + hunter.text() + live.log());
            }
        }
    }
}
