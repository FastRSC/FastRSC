package fastrsc.content.plugins.authentic.quests.members.legendsquest;

import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.login.Logins;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Legend's Quest's reward is not cut short by a second script's cancelled menu:
 * a deliberate deviation (design §2, D-menu-cancel-keeps-busy). A charged dragonstone amulet rubbed in the tick Sir Radimus Erkle is talked to starts both
 * scripts; upstream's cancel of the amulet's menu by any other packet frees the player though Radimus's script runs on
 * (Player.java:2671-2677), so a talk during his closing lines interrupts it after the last training's experience and
 * before the quest completes (LegendsQuestSirRadimusErkle.java:217-234), and the trainings never run out. Here the player
 * stays busy, the talk is refused and the quest completes. On a live Uranium world with its content, over a socket as the
 * custom client. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class LegendsRewardMenuCancelLiveTest {

    /** {@code Quests.LEGENDS_QUEST}. */
    private static final int LEGENDS_QUEST = 49;
    /** {@code NpcId.SIR_RADIMUS_ERKLE_GUILD}. */
    private static final int RADIMUS = 785;
    /** {@code ItemId.CHARGED_DRAGONSTONE_AMULET}. */
    private static final int AMULET = 597;

    @Test
    void aCancelledMenuOfASecondScriptLeavesTheRewardToComplete(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("legend", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("legend")) {
            live.call(world -> {
                Player p = world.onlinePlayer.apply(Logins.usernameToHash("legend"));
                p.setQuestStage(LEGENDS_QUEST, 11);
                p.cache.put("legends_choose_reward", true);
                p.cache.put("legends_reward_claimed", 1);
                p.inventory.add(new Item(AMULET, 1, false, false));
                return null;
            });
            int[] npc = live.besideNpc("legend", RADIMUS);
            assertNotNull(npc, "Sir Radimus Erkle with a free tile beside him");
            live.ticks(3);
            byte[] talk = ByteBuffer.allocate(2).putShort((short) npc[0]).array();
            byte[] rub = ByteBuffer.allocate(7).putShort((short) 0).putInt(1).put((byte) 0).array();
            client.sendTogether(ContentLiveWorld.frame(90, rub), ContentLiveWorld.frame(153, talk));
            ContentLiveWorld.waitFor(() -> client.text().contains("Where would you like to teleport to?")
                    && live.of("legend", p -> p.menuHandler != null), "the amulet's menu");

            // Any packet but a reply cancels the menu: an ignore of nobody.
            client.send(132, "nobody\n".getBytes(StandardCharsets.ISO_8859_1));
            live.ticks(2);
            boolean busy = live.of("legend", p -> p.busy);
            assertTrue(busy, "still busy: Radimus's script runs on");

            ContentLiveWorld.waitFor(() -> firstOption(live).equals("Yes, I'll train now."), "Radimus's offer");
            client.send(116, (byte) 0);
            ContentLiveWorld.waitFor(() -> firstOption(live).equals("* Attack *"), "the skills");
            client.send(116, (byte) 0);
            ContentLiveWorld.waitFor(() -> client.text().contains("You receive some training"), "the training");
            // During his closing lines: a talk, which upstream takes, interrupting him.
            client.send(153, talk);
            // The quest's completion clears its keys (LegendsQuestSirRadimusErkle.java:51-56): no training to claim again.
            ContentLiveWorld.waitFor(() -> live.of("legend", p -> p.quests.getOrDefault(LEGENDS_QUEST, 0) == -1
                    && !p.cache.containsKey("legends_reward_claimed")), "the quest complete");
        }
    }

    private static String firstOption(ContentLiveWorld live) throws Exception {
        return live.of("legend", p -> p.menuHandler == null ? "" : p.menuHandler.getOptions()[0]);
    }
}
