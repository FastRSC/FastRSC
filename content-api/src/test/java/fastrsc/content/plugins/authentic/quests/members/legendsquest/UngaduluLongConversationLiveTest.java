package fastrsc.content.plugins.authentic.quests.members.legendsquest;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.login.Logins;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.MenuHandler;
import fastrsc.server.model.player.Player;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * One conversation with Ungadulu answered 10,000 times goes on, a deliberate deviation (design §2, U42): upstream's
 * dialogue calls itself on every answer (LegendsQuestUngadulu.java:504, :551, :606), so its plugin thread overflows its
 * stack after about 4,000 answers and the conversation ends. On a live Uranium world with its content, the conversation
 * opened and closed over a socket. The 10,000 answers are given on the game thread, as the reply's handler records one
 * (MenuReplyHandler.java:11-30), and the dialogue's waits are run out by the player's event pass alone, since a tick
 * each would take the world some 170,000 ticks. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class UngaduluLongConversationLiveTest {

    private static final int ANSWERS = 10_000;
    /** Answers between two of the world's ticks, which send the player what the dialogue queued. */
    private static final int BATCH = 250;
    /** {@code NpcId.UNGADULU}. */
    private static final int UNGADULU = 766;
    /** {@code Quests.LEGENDS_QUEST}. */
    private static final int LEGENDS_QUEST = 49;
    /** {@code ItemId.YOMMI_TREE_SEED} and {@code ItemId.MAGICAL_FIRE_PASS}, which the first round hands over. */
    private static final int YOMMI_TREE_SEED = 1182;
    private static final int MAGICAL_FIRE_PASS = 1250;

    private static final String SEEDS = "I need to collect some Yommi tree seeds for Gujuo.";
    private static final String WATER = "What do you know about the pure water.";
    private static final String WAY_OUT = "How do I get out of here?";
    private static final String THANKS = "Ok, thanks...";
    private static final String PARTING = "My sincerest pleasure Bwana...";
    private static final String GREETING = "Greetings bwana...many thanks for defeating the demon...";

    @Test
    void aConversationOfTenThousandAnswersGoesOn(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("legend", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("legend")) {
            // Stage 4, the demon defeated, opens the menu whose answers call the dialogue
            // (LegendsQuestUngadulu.java:34-48).
            live.call(world -> {
                world.onlinePlayer.apply(Logins.usernameToHash("legend")).setQuestStage(LEGENDS_QUEST, 4);
                return null;
            });
            int[] npc = live.besideNpc("legend", UNGADULU);
            assertNotNull(npc, "Ungadulu with a free tile beside him");
            live.ticks(3);
            byte[] talk = ByteBuffer.allocate(2).putShort((short) npc[0]).array();
            client.send(153, talk);
            ContentLiveWorld.waitFor(() -> live.of("legend", p -> p.menuHandler != null), "Ungadulu's first menu");
            assertArrayEquals(new String[] {SEEDS, WAY_OUT, THANKS}, options(live));

            // Round and round: the seeds (:504), the water (:551 with the seeds handed over, :564 with them held), the
            // way out (:606), each a call of the dialogue from inside itself.
            for (int answered = 0; answered < ANSWERS; answered += BATCH) {
                int from = answered;
                String failure = live.call(world -> answer(world, from, BATCH));
                assertNull(failure, failure);
                // The client's heartbeat, which leaves the menu open: 30 s with no packet logs the player out.
                client.send(67);
                live.ticks(1);
            }

            // 10,000 answers in, the next menu is open: the seeds' own, whose answers are the tree and the water.
            assertArrayEquals(new String[] {"How do I grow the Yommi tree.", WATER}, options(live));
            boolean inConversation = live.of("legend", p -> p.loggedIn && p.menuHandler != null && !p.removed);
            assertTrue(inConversation, "still in the conversation");
            int seeds = live.of("legend", p -> held(p, YOMMI_TREE_SEED));
            int passes = live.of("legend", p -> held(p, MAGICAL_FIRE_PASS));
            assertEquals(3, seeds, "the seeds, handed over once");
            assertEquals(1, passes, "the fire pass, handed over once");
            assertFalse(live.log().contains("content: plugin threw"), "no plugin threw");
            assertFalse(live.log().contains("StackOverflowError"), "no stack overflowed");

            // The conversation ends as any does, over the socket: the water, then the thanks, and every call returns.
            Object seedsMenu = live.of("legend", p -> p.menuHandler);
            client.send(116, (byte) 1);
            ContentLiveWorld.waitFor(() -> {
                Object menu = live.of("legend", p -> p.menuHandler);
                return menu != null && menu != seedsMenu;
            }, "the water's menu");
            assertArrayEquals(new String[] {"What will you do now?", WAY_OUT, THANKS}, options(live));
            client.send(116, (byte) 2);
            ContentLiveWorld.waitFor(() -> client.text().contains(PARTING), "the parting line");
            live.ticks(6);
            boolean over = live.of("legend", p -> p.loggedIn && p.menuHandler == null);
            assertTrue(over, "the conversation over");

            // And he talks again.
            int greeted = count(client.text(), GREETING);
            client.send(153, talk);
            ContentLiveWorld.waitFor(() -> count(client.text(), GREETING) == greeted + 1, "Ungadulu's greeting again");
            ContentLiveWorld.waitFor(() -> live.of("legend", p -> p.menuHandler != null), "his first menu again");
            assertArrayEquals(new String[] {SEEDS, WAY_OUT, THANKS}, options(live));
            assertFalse(live.log().contains("content: plugin threw"), "no plugin threw");
            assertFalse(live.log().contains("StackOverflowError"), "no stack overflowed");
        }
    }

    /**
     * {@code count} answers on the game thread, each as the reply's handler records it (MenuReplyHandler.java:11-30),
     * then the player's event pass until the dialogue has said its lines and opened its next menu. What went wrong, or
     * null.
     */
    private static String answer(GameWorld world, int answered, int count) {
        Player p = world.onlinePlayer.apply(Logins.usernameToHash("legend"));
        for (int i = 0; i < count; i++) {
            MenuHandler menu = p.menuHandler;
            if (menu == null || !p.loggedIn) {
                return "no menu after " + (answered + i) + " answers; logged in: " + p.loggedIn;
            }
            String[] options = menu.getOptions();
            int option = options[0].equals(SEEDS) ? 0 : 1;
            if (option == 1 && !options[1].equals(WATER) && !options[1].equals(WAY_OUT)) {
                return "an unexpected menu after " + (answered + i) + " answers: " + String.join(" | ", options);
            }
            p.option = -1;
            p.menuHandler = null;
            menu.handleReply(option, options[option]);
            for (int pass = 0; p.menuHandler == null; pass++) {
                if (pass == 500) {
                    return "no menu 500 event passes after answer " + (answered + i + 1);
                }
                world.events.runPlayer(p);
            }
        }
        return null;
    }

    private static String[] options(ContentLiveWorld live) throws Exception {
        return live.of("legend", p -> p.menuHandler.getOptions());
    }

    private static int held(Player p, int id) {
        return p.inventory.stream().filter(i -> i.id == id).mapToInt(i -> i.amount).sum();
    }

    private static int count(String text, String line) {
        int n = 0;
        for (int at = text.indexOf(line); at >= 0; at = text.indexOf(line, at + 1)) {
            n++;
        }
        return n;
    }
}
