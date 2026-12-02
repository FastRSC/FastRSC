package fastrsc.content.plugins.authentic.misc;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A Monk of Zamorak attacked curses the player at Jagex's pacing and by Jagex's amounts,
 * a deliberate deviation (design §2, U220): "You feel slightly weakened" 3 ticks after "A curse be upon you" (72 of 75 curses in 13 recordings,
 * R-399467a0, R-2115afc0), attack, strength and defence each lowered by 1 + 6% of the current level (225 of 225) and Hits
 * damaged by 1 + 6% of the current Hits (75 of 75), where upstream waits 4 ticks and takes (the maximum + 20) × 5%,
 * rounded up, of each (Zamorak.java:73-93). On a live Uranium world over sockets; runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class ZamorakCurseLiveTest {

    /** {@code NpcId.MONK_OF_ZAMORAK}. */
    private static final int MONK = 139;
    private static final int ATTACK = 0;
    private static final int DEFENSE = 1;
    private static final int STRENGTH = 2;
    private static final int HITS = 3;

    /** The tick in which {@code text} first reaches the client, polled between ticks. */
    private static long tickOf(ContentLiveWorld live, ContentLiveWorld.Client client, String text) throws Exception {
        long deadline = System.nanoTime() + 30_000_000_000L;
        while (!client.text().contains(text)) {
            if (System.nanoTime() > deadline) {
                throw new AssertionError("timed out waiting: " + text);
            }
            Thread.sleep(5);
        }
        return live.call(GameWorld::tick);
    }

    @Test
    void theCurseComesThreeTicksAfterTheLineAndTakesOnePlusSixPercentOfEachLevel(@TempDir Path dir) throws Exception {
        String name = "cursed";
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character(name, 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn(name)) {
            int[] at = live.besideNpc(name, MONK);
            assertNotNull(at, "a Monk of Zamorak with a free tile beside him");
            live.of(name, p -> {
                // Each at its maximum, so none restores before the curse, at levels where the two rules differ:
                // upstream would take 3, 6, 2 and 3.
                int[][] levels = {{ATTACK, 33}, {STRENGTH, 81}, {DEFENSE, 10}, {HITS, 30}};
                for (int[] l : levels) {
                    p.maxLevel[l[0]] = l[1];
                    p.level[l[0]] = l[1];
                }
                return null;
            });
            live.call(world -> {
                for (Npc n : world.npcs) {
                    if (n != null && n.index == at[0]) {
                        n.resetPath();
                        n.lastMovement = world.gameTime();
                    }
                }
                return null;
            });
            live.ticks(2);
            client.send(190, ByteBuffer.allocate(2).putShort((short) at[0]).array());
            long line = tickOf(live, client, "A curse be upon you");
            long message = tickOf(live, client, "You feel slightly weakened");
            int[] after = live.of(name, p -> new int[] {p.level[ATTACK], p.level[STRENGTH], p.level[DEFENSE], p.level[HITS]});
            assertEquals(3, message - line, "the message after the line");
            assertArrayEquals(new int[] {33 - 2, 81 - 5, 10 - 1, 30 - 2}, after, "attack, strength, defence and Hits");
        }
    }
}
