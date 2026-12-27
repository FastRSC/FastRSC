package fastrsc.content.plugins.authentic.quests.free;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.SentTicks;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Morgan's "Our little village has been dreadfully ravaged by an evil vampire", 65 characters enciphered in 38 bytes,
 * waits 3 ticks before his next line, as Jagex's did in 9 of 9 recorded (R-399ce04f, R-6fd06357),
 * a deliberate deviation (design §2, U215).
 * On a live Uranium world over sockets; needs {@code -Dfastrsc.dataRoot}.
 */
class LineWaitLiveTest {

    /** {@code NpcId.MORGAN}. */
    private static final int MORGAN = 97;
    /** {@code Quests.VAMPIRE_SLAYER}. */
    private static final int VAMPIRE_SLAYER = 14;

    @Test
    void aLongLineOfFewBytesWaitsThree(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("hunter", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("hunter")) {
            SentTicks sent = SentTicks.of(live, "hunter");
            live.of("hunter", p -> {
                p.setQuestStage(VAMPIRE_SLAYER, 0);
                return null;
            });
            int[] npc = live.besideNpc("hunter", MORGAN);
            assertNotNull(npc, "Morgan with a free tile beside him");
            live.ticks(3);
            client.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
            long problem = sent.tickOf("What's the problem?");
            long village = sent.tickOf("Our little village has been dreadfully ravaged by an evil vampire");
            long left = sent.tickOf("There's hardly any of us left");
            long need = sent.tickOf("We need someone to get rid of him once and for good");
            assertEquals(3, village - problem, "after the player's short line");
            assertEquals(3, left - village, "after the 65-character line of 297 bits");
            assertEquals(3, need - left, "after a short line");
        }
    }
}
