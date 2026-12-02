package fastrsc.content.plugins.authentic.skills;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.login.Logins;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A swing at Family Crest's gold rock (315) by the quest's stage, as the recordings show,
 * a deliberate deviation (design §2, U238): before Boot has told of the gold (stage 6) "There is currently no ore
 * available in this rock" after the swing, and from stage 6 on, and once the quest is done, the rock is mined, where
 * upstream's test compares the rock's ore with its id, never holds, and mines it at any stage (Mining.java:193). On a
 * live Uranium world over sockets, its tick at 40 ms; runs only with {@code -Dfastrsc.dataRoot}.
 */
class FamilyCrestGoldRockLiveTest {

    private static final int RUNE_PICKAXE = 1262;
    private static final int FAMILY_CREST = 23;
    private static final int[] ROCK = {504, 3424};
    private static final String SWING = "You swing your pick at the rock...";
    private static final String NO_ORE = "There is currently no ore available in this rock";
    private static final String ORE = "You manage to obtain some";
    private static final String SCRATCH = "You only succeed in scratching the rock";
    private static final Map<String, String> FAST = Map.of("game_tick", "40", "duration_tick", "640");

    private static int count(String text, String what) {
        int n = 0;
        for (int i = text.indexOf(what); i >= 0; i = text.indexOf(what, i + what.length())) {
            n++;
        }
        return n;
    }

    /** One click on the rock by a miner at level 99 with the rune pickaxe at that stage: what the world sent until its first outcome. */
    private static String swing(Path dir, String name, int stage) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", FAST, new ContentLiveWorld.Character(name, 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn(name)) {
            live.call(world -> {
                Player p = world.onlinePlayer.apply(Logins.usernameToHash(name));
                int mining = world.skills.index("Mining");
                p.level[mining] = 99;
                p.maxLevel[mining] = 99;
                p.fatigue = 0;
                p.inventory.clear();
                p.inventory.add(new Item(RUNE_PICKAXE, 1, false, false));
                p.setQuestStage(FAMILY_CREST, stage);
                return null;
            });
            assertNotNull(live.besideTile(name, ROCK[0], ROCK[1]), "a tile beside the rock");
            live.ticks(1);
            String before = client.text();
            client.send(136, ByteBuffer.allocate(4).putShort((short) ROCK[0]).putShort((short) ROCK[1]).array());
            ContentLiveWorld.waitFor(() -> {
                String t = client.text().substring(before.length());
                return t.contains(NO_ORE) || t.contains(ORE) || t.contains(SCRATCH);
            }, "the swing's outcome at stage " + stage);
            assertFalse(live.log().contains("plugin threw"), live.log());
            return client.text().substring(before.length());
        }
    }

    /** Before Boot, stage 5 as Jagex's (R-3e6784a4) and 1 (R-6b0026e4): no ore, upstream's line, after the swing. */
    @Test
    void beforeBootHasToldOfItTheRockGivesNoOre(@TempDir Path dir) throws Exception {
        for (int stage : new int[] {1, 5}) {
            String since = swing(dir.resolve("s" + stage), "crestminer" + stage, stage);
            assertEquals(1, count(since, SWING), since);
            assertTrue(since.contains(NO_ORE), "no ore at stage " + stage);
            assertFalse(since.contains(ORE), "no perfect gold at stage " + stage);
        }
    }

    /** From stage 6, as Jagex's five players after Boot, and once the quest is done (-1), as Jagex's: the rock is mined. */
    @Test
    void fromBootOnAndOnceTheQuestIsDoneTheRockIsMined(@TempDir Path dir) throws Exception {
        for (int stage : new int[] {6, 7, -1}) {
            String since = swing(dir.resolve("s" + (stage + 1)), "crestminer" + (stage + 1), stage);
            assertFalse(since.contains(NO_ORE), "mined at stage " + stage + ": " + since);
            assertTrue(since.contains(ORE) || since.contains(SCRATCH), "a swing's outcome at stage " + stage);
        }
    }
}
