package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.player.Item;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Telekinetic Grab on Death's pumpkin on a live Uranium world with {@code mice_to_meet_you} on, over a socket: the two
 * lines, and neither a grab nor a rune spent (SpellHandler.java:1273-1278). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class DeathsPumpkinLiveTest {

    private static final int USER = 10;
    private static final int PUMPKIN = 422;
    private static final int AIR_RUNE = 33;
    private static final int LAW_RUNE = 42;
    private static final int TELEKINETIC_GRAB = 16;
    private static final int CAST_ON_GROUND_ITEM = 249;
    private static final String REFUSAL = "A strange power prevents you from telegrabbing the pumpkin.";
    private static final String DEATH = "@yel@Death: Do NOT cast magic on my belongings!!";

    @Test
    void thePumpkinResistsTheGrab(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of("mice_to_meet_you", "true"),
                        new ContentLiveWorld.Character("mage", USER, 120, 648));
                ContentLiveWorld.Client client = live.logIn("mage")) {
            live.ticks(2);
            assertNotNull(live.besideTile("mage", 114, 533), "a tile by the pumpkin");
            GroundItem pumpkin = live.call(world -> world.dropItem(PUMPKIN, 1, false, null, 114, 532, false, 2000));
            int magic = live.call(world -> world.skills.index("Magic"));
            live.of("mage", p -> {
                p.level[magic] = 40;
                p.maxLevel[magic] = 40;
                p.xp[magic] = SkillTable.experienceForLevel(40);
                p.inventory.add(new Item(AIR_RUNE, 5, false, false));
                p.inventory.add(new Item(LAW_RUNE, 5, false, false));
                return true;
            });
            live.ticks(3);
            client.send(CAST_ON_GROUND_ITEM, ByteBuffer.allocate(8).putShort((short) TELEKINETIC_GRAB).putShort((short) 114)
                    .putShort((short) 532).putShort((short) PUMPKIN).array());
            ContentLiveWorld.waitFor(() -> client.text().contains(REFUSAL), "the refusal:\n" + live.log());
            ContentLiveWorld.waitFor(() -> client.text().contains(DEATH), "Death's line");
            live.ticks(2);
            assertFalse(live.<Boolean>call(world -> pumpkin.removed), "the pumpkin lies where it was");
            assertEquals(5, (int) live.<Integer>of("mage", p -> p.inventory.stream().filter(i -> i.id == LAW_RUNE).mapToInt(i -> i.amount).sum()),
                    "no rune spent");
            assertFalse(live.<Boolean>of("mage", p -> p.inventory.stream().anyMatch(i -> i.id == PUMPKIN)), "nothing grabbed");
            assertFalse(live.log().contains("NOT BUILT"), live.log());
        }
    }
}
