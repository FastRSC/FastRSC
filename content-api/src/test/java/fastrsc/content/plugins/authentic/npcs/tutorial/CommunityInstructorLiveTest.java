package fastrsc.content.plugins.authentic.npcs.tutorial;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The Community Instructor's second menu left unanswered ends the dialogue, a deliberate deviation (design §2, U12): upstream
 * looks the answer -1 up in its options and throws (CommunityInstructor.java:55, :79, :132). On a live Uranium world with
 * its content and the test capability over sockets, the throw logged; runs only with {@code -Dfastrsc.dataRoot}.
 */
class CommunityInstructorLiveTest {

    /** {@code NpcId.COMMUNITY_INSTRUCTOR}. */
    private static final int COMMUNITY_INSTRUCTOR = 496;
    private static final String GREETING = "You're almost ready to go out into the main game area";

    @Test
    void walkingAwayFromTheSecondMenuEndsTheDialogue(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("newcomer", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("newcomer")) {
            int[] npc = live.besideNpc("newcomer", COMMUNITY_INSTRUCTOR);
            assertNotNull(npc, "the instructor with a free tile beside it");
            live.ticks(3);
            client.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("Are there rules on ingame behaviour?"), "the first menu");
            client.send(116, (byte) 0);
            ContentLiveWorld.waitFor(() -> client.text().contains("clicking on their name will allow you to send a message"),
                    "the way to communicate told");
            live.ticks(3);
            // A walk away cancels the open menu, which answers -1.
            client.send(187, ByteBuffer.allocate(4).putShort((short) (npc[1] + 1)).putShort((short) npc[2]).array());
            live.ticks(6);
            assertFalse(live.log().contains("content: plugin threw"), live.log());
        }
    }

    /**
     * The menu after the rules of conduct left unanswered ends the dialogue, and the instructor talks again,
     * a deliberate deviation (design §2, U12): upstream looks the answer -1 up in its options and throws
     * (CommunityInstructor.java:79).
     */
    @Test
    void walkingAwayFromTheRulesMenuEndsTheDialogue(@TempDir Path dir) throws Exception {
        walksAwayFromTheMenuAfter(dir, Map.of(), 1, "your character could quickly be the one in trouble");
    }

    /**
     * Answers the instructor's opening menu with {@code answer}, waits for the menu that follows {@code lastLine},
     * walks away from it, and talks to the instructor again.
     */
    private static void walksAwayFromTheMenuAfter(Path dir, Map<String, String> overrides, int answer, String lastLine)
            throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", overrides,
                new ContentLiveWorld.Character("newcomer", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("newcomer")) {
            int[] npc = live.besideNpc("newcomer", COMMUNITY_INSTRUCTOR);
            assertNotNull(npc, "the instructor with a free tile beside it");
            live.ticks(3);
            byte[] talk = ByteBuffer.allocate(2).putShort((short) npc[0]).array();
            client.send(153, talk);
            ContentLiveWorld.waitFor(() -> live.of("newcomer", p -> p.menuHandler != null), "the opening menu");
            Object opening = live.of("newcomer", p -> p.menuHandler);
            client.send(116, (byte) answer);
            ContentLiveWorld.waitFor(() -> client.text().contains(lastLine), "the instructor's last line");
            ContentLiveWorld.waitFor(() -> {
                Object menu = live.of("newcomer", p -> p.menuHandler);
                return menu != null && menu != opening;
            }, "the menu after it");
            // A walk away cancels the open menu, which answers -1.
            client.send(187, ByteBuffer.allocate(4).putShort((short) (npc[1] + 1)).putShort((short) npc[2]).array());
            live.ticks(6);
            assertFalse(live.log().contains("content: plugin threw"), live.log());
            assertEquals(Boolean.TRUE, live.of("newcomer", p -> p.menuHandler == null), "logged in, no menu open");
            assertEquals(1, count(client.text(), GREETING), "greeted once so far");
            client.send(153, talk);
            ContentLiveWorld.waitFor(() -> count(client.text(), GREETING) == 2, "the instructor's greeting again");
            ContentLiveWorld.waitFor(() -> live.of("newcomer", p -> p.menuHandler != null), "the opening menu again");
            boolean loggedIn = live.of("newcomer", p -> p.loggedIn);
            assertTrue(loggedIn, "still logged in");
            assertFalse(live.log().contains("content: plugin threw"), live.log());
        }
    }

    private static int count(String text, String line) {
        int n = 0;
        for (int at = text.indexOf(line); at >= 0; at = text.indexOf(line, at + 1)) {
            n++;
        }
        return n;
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class GlobalChat {
        /**
         * The menu after the global chat's rules left unanswered ends the dialogue, and the instructor talks again,
         * a deliberate deviation (design §2, U12): upstream looks the answer -1 up in its options and throws
         * (CommunityInstructor.java:132). Uranium has no global chat, so the world is booted with it.
         */
        @Test
        void walkingAwayFromTheGlobalChatMenuEndsTheDialogue(@TempDir Path dir) throws Exception {
            walksAwayFromTheMenuAfter(dir, Map.of("want_global_chat", "true"), 2,
                    "Nobody wants to see spam in global chat either, I'm sure you'll agree");
        }
    }
}
