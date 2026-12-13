package fastrsc.content.plugins.authentic.quests.members.shilovillage;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.ContentLiveWorld;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Zadimus's corpse buried in the sacred place gives the bone shard, the quest's path: the burial is two plugins, Bones'
 * taking the option "Bury" and removing the corpse (Bones.java:22, :55), and Shilo Village's, whose own removal then
 * finds none and gives the shard anyway (ShiloVillageUtils.java:119-121). On a live Uranium world over sockets; runs
 * only with {@code -Dfastrsc.dataRoot}.
 */
class ZadimusBurialLiveTest {

    private static final int ZADIMUS_CORPSE = 962;
    private static final int BONE_SHARD = 974;
    /** {@code Quests.SHILO_VILLAGE}. */
    private static final int SHILO_VILLAGE = 40;

    private static Map<Integer, Integer> held(ContentLiveWorld live) throws Exception {
        return live.of("burier", p -> {
            Map<Integer, Integer> out = new TreeMap<>();
            for (fastrsc.server.model.player.Item i : p.inventory) {
                out.merge(i.id, i.amount, Integer::sum);
            }
            return out;
        });
    }

    @Test
    void theCorpseBuriedInTheSacredPlaceGivesTheBoneShard(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", ContentLiveWorld.QUICK, new ContentLiveWorld.Character("burier", 10, 447, 751));
                ContentLiveWorld.Client client = live.logIn("burier")) {
            live.call(world -> {
                var p = world.onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash("burier"));
                p.setQuestStage(SHILO_VILLAGE, 3);
                p.inventory.clear();
                p.inventory.add(new fastrsc.server.model.player.Item(ZADIMUS_CORPSE, 1, false, false));
                return null;
            });
            live.ticks(3);
            // The corpse's option, "Bury" (slot 0, amount 1, its first command).
            client.send(90, ByteBuffer.allocate(7).putShort((short) 0).putInt(1).put((byte) 0).array());
            ContentLiveWorld.waitFor(() -> client.text().contains("You take the bone shard"), "the burial's end");
            live.ticks(2);
            assertEquals(Map.of(BONE_SHARD, 1), held(live), "the shard, the corpse buried");
        }
    }
}
