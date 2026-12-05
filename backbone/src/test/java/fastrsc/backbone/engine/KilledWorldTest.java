package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.nio.file.Path;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The kill harness's own waits. Needs {@code -Dfastrsc.dataRoot} and the jar of {@code :backbone:fatJar}. */
class KilledWorldTest {

    private static final int GOBLIN = 62;

    /**
     * A talk whose menu never comes, a goblin's, waits a minute on one client. The other sends nothing of its own
     * meanwhile and is kept alive past the 30 s after which a silent client is logged out (GameStateUpdater.java:116-118).
     * Both have the levels that keep Lumbridge's goblins off them.
     */
    @Test
    void a_talk_keeps_every_other_client_alive(@TempDir Path dir) throws Exception {
        try (KilledWorld w = KilledWorld.with(dir, "talker", "other")) {
            w.at("talker", 116, 632).at("other", 115, 632);
            for (String n : new String[] {"talker", "other"}) {
                for (int skill : new int[] {KilledWorld.ATTACK, KilledWorld.DEFENSE, KilledWorld.STRENGTH, KilledWorld.HITS}) {
                    w.skill(n, skill, 99, 99);
                }
            }
            w.boot();
            Client talker = w.logIn("talker");
            Client other = w.logIn("other");
            assertThrows(AssertionError.class, () -> w.talk(talker, GOBLIN, 0, -1));
            assertFalse(other.ended(), "the other client was logged out while the talk waited");
            w.logOut(other, "other");
        }
    }
}
