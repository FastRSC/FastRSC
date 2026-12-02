package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.Settings;
import fastrsc.server.TestWorld;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.config.ConfSettings;
import org.junit.jupiter.api.Test;

/**
 * An authentic client's game setting 3 stores the sound setting as the parser's {@code soundDisabled} field
 * (GameSettingHandler.java:113-114). The 115, 69 and 38 parsers never set that field for index 3
 * (Payload115Parser.java:512-522, Payload69Parser.java:469-481, Payload38Parser.java:469-481), so from those clients it
 * is stored off whatever the packet says; the later parsers copy the value. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class AuthenticSoundSettingTest {

    private static final int GAME_SETTINGS_CHANGED = 213;

    private static PlayerTick tick(GameWorld world) {
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        return new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {});
    }

    /** The sound setting after a client of {@code version}, the setting on before, sends {@code setting} as parsed. */
    private static boolean soundAfter(int version, Inbound setting) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        PlayerTick tick = tick(world);
        Player p = TestWorld.player(world, "listener", 1, 120, 648);
        p.profile = ClientProfile.of(version, ClientProfile.LoginLimits.NONE, false);
        assertTrue(p.profile.authenticGameSettings());
        p.gameSettings[2] = true;
        tick.packets().handle(p, setting);
        return p.gameSettings[2];
    }

    @Test
    void a69ClientsSettingThreeStoresTheSoundOff() throws Exception {
        assertFalse(soundAfter(69, fastrsc.server.protocol.rev69.Parser.parse(GAME_SETTINGS_CHANGED, new byte[] {3, 1})));
    }

    @Test
    void a115ClientsSettingThreeStoresTheSoundOff() throws Exception {
        assertFalse(soundAfter(115, fastrsc.server.protocol.rev177.Parser.parse(fastrsc.server.protocol.rev177.Revision.R115,
                GAME_SETTINGS_CHANGED, new byte[] {3, 1}, null)));
    }

    @Test
    void a177ClientsSettingThreeStoresItsValue() throws Exception {
        assertTrue(soundAfter(177, fastrsc.server.protocol.rev177.Parser.parse(fastrsc.server.protocol.rev177.Revision.R177,
                GAME_SETTINGS_CHANGED, new byte[] {3, 1}, null)));
    }
}
