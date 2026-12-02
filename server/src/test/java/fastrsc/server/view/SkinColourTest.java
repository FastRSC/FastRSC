package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.NpcAppearance;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.protocol.ViewGenerator;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Files;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;

/**
 * An impersonating player's skin colour is clamped to the viewer's client's limit, a deliberate deviation (design §2, U56):
 * upstream clamps it to the described player's own client's (GameStateUpdater.java:997, :1005), so a 235 client watching
 * a custom-client player in an NPC's shape could be sent a colour past its five. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class SkinColourTest {

    /** {@code playerSkinColors}' index 35 (PlayerAppearance.java:25-46), past an authentic client's five. */
    private static final int YELLOW = 0xFFFF00;

    @Test
    void a235ViewerIsSentAColourWithinItsOwnLimit() throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        GameWorld world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(1), 0, config.game().gameTick());
        SkillTable skills = SkillTable.of(config);
        Player viewer = new Player("viewer", 1000, skills.count(), 0);
        viewer.profile = ClientProfile.of(235, ClientProfile.LoginLimits.NONE, false);
        Player shown = new Player("shown", 1001, skills.count(), 0);
        shown.index = 4;
        shown.profile = ClientProfile.of(10010, new ClientProfile.LoginLimits(1289, 793, 1188, 213, 228, 40, false), false);
        System.arraycopy(skills.minLevels(), 0, shown.maxLevel, 0, shown.maxLevel.length);
        shown.impersonation.npc = new NpcAppearance(0, 0, 0, YELLOW);

        ViewGenerator g = new fastrsc.server.protocol.ViewGenerators(world).of(viewer.profile);
        ViewGenerator.PlayerUpdates u = new ViewGenerator.PlayerUpdates();
        u.appearances.add(shown);
        Outbox o = new Outbox();
        g.playerUpdates(o, viewer, u);
        byte[] out = o.take();
        // The tail ends with the hair, top, trouser and skin colours, the combat level and the skull (GameStateUpdater.java:994-1000).
        assertEquals(shown.impersonation.npc.shownSkin(4), out[out.length - 3]);
        assertEquals(35, shown.impersonation.npc.shownSkin(40), "the custom client's own limit reaches it");
    }
}
