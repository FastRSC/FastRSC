package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.world.spawn.NpcLoc;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The curses of the Monk of Zamorak, the Skeleton Mage and Salarin to a client without single stat updates, a 69 one:
 * each stat set with no packet, then every stat sent once after the loop (MonkZamorak.java:24-35, SkeletonMage.java:24-35,
 * SalarinTheTwistedDrain.java:36-47; Skills.java:106-113). The player logs in as the custom client and is given 69's
 * profile and frames on the game thread for the one curse, whose frames are read off its outbox there. On a live Uranium
 * world; runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class CurseStatsLiveTest {

    private static final int MONK_OF_ZAMORAK_AGGRESSIVE = 293;
    private static final int SKELETON_MAGE = 498;
    private static final int SALARIN_THE_TWISTED = 567;
    /** 69's SEND_STATS and SEND_SERVER_MESSAGE on the wire (rev69 Revision.Out). */
    private static final int SEND_STATS = 243;
    private static final int SEND_SERVER_MESSAGE = fastrsc.server.protocol.rev69.Revision.wireOf(131);

    @Test
    void eachCurseSendsA69ClientOneStatsPacketAfterItsLine(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("cursed", 10, 120, 648));
                LiveWorld.Client client = live.logIn("cursed")) {
            live.ticks(2);
            for (int id : new int[] {MONK_OF_ZAMORAK_AGGRESSIVE, SKELETON_MAGE, SALARIN_THE_TWISTED}) {
                List<Integer> frames = live.call(() -> curse69(live, id));
                assertEquals(List.of(SEND_SERVER_MESSAGE, SEND_STATS), frames, "NPC " + id + "'s curse");
            }
        }
    }

    /** The frames a 69 client is sent for the curse of an NPC of that id, the player its victim. */
    private static List<Integer> curse69(LiveWorld live, int id) {
        GameWorld world = live.server.world();
        Player p = live.server.online("cursed");
        for (int s = 0; s < 3; s++) {
            p.level[s] = 40;
            p.maxLevel[s] = 40;
        }
        Npc n = new Npc(0, new NpcLoc(id, p.x, p.y, p.x, p.x, p.y, p.y), world.image.definitions().npc(id), new int[world.skills.count()]);
        p.out.take();
        ClientProfile was = p.profile;
        p.profile = ClientProfile.of(69, ClientProfile.LoginLimits.NONE, false);
        p.out.plain(Codecs.framing(ClientProfile.Family.R69), Codecs.generator(ClientProfile.Family.R69, world));
        try {
            live.server.combatForTest().aggroScripts(n, p);
            return opcodes(p.out.take());
        } finally {
            p.profile = was;
            p.out.plain(Codecs.framing(ClientProfile.Family.CUSTOM), Codecs.generator(ClientProfile.Family.CUSTOM, world));
        }
    }

    /** The opcodes of 38 and 69's frames: a u16 length of the opcode and the payload, then the opcode. */
    static List<Integer> opcodes(byte[] b) {
        List<Integer> out = new ArrayList<>();
        for (int i = 0; i + 2 < b.length; ) {
            int length = (b[i] & 0xFF) << 8 | b[i + 1] & 0xFF;
            out.add(b[i + 2] & 0xFF);
            i += 2 + length;
        }
        return out;
    }
}
