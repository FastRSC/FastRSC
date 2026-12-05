package fastrsc.content.plugins.authentic.commands;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.login.Logins;
import fastrsc.server.view.ViewUpdater;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * {@code ::set_icon} sets the icon the world sends for its user: public chat, private messages, the appearance, clan,
 * party, trade and duel lines all read {@code getIcon} or {@code getIconAuthentic} (PlayerModerator.java:803-812,
 * Player.java:3519-3587; GameStateUpdater.java:758, :788, :1021; ActionSender.java:1318; Clan.java:155; Party.java:161;
 * PlayerTradeHandler.java:178; PlayerDuelHandler.java:143). On a live Uranium world with its content over sockets; runs
 * only with {@code -Dfastrsc.dataRoot}.
 */
class SetIconLiveTest {

    private static final int ADMIN = 1;
    private static final int MOD = 3;
    private static final int PLAYER_MOD = 8;

    private static int[] icons(ContentLiveWorld live, String name) throws Exception {
        return live.call(world -> {
            fastrsc.server.model.player.Player p = world.onlinePlayer.apply(Logins.usernameToHash(name));
            return new int[] {ViewUpdater.icon(world, p), ViewUpdater.iconAuthentic(p)};
        });
    }

    @Test
    void theChosenIconIsTheOneTheWorldSends(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648), new ContentLiveWorld.Character("moddy", MOD, 121, 648),
                new ContentLiveWorld.Character("pmod", PLAYER_MOD, 122, 648));
                ContentLiveWorld.Client admin = live.logIn("staffer");
                ContentLiveWorld.Client mod = live.logIn("moddy");
                ContentLiveWorld.Client pmod = live.logIn("pmod")) {
            live.ticks(2);
            assertEquals(0x02FFFFFF, icons(live, "staffer")[0], "the admin's crown before");
            admin.command("set_icon 7");
            mod.command("set_icon 1");
            pmod.command("set_icon 2");
            live.ticks(3);
            int[] staffer = icons(live, "staffer");
            assertEquals(7, staffer[0], "an admin's chosen icon (Player.java:3520-3524)");
            assertEquals(7, staffer[1]);
            int[] moddy = icons(live, "moddy");
            assertEquals(0x03FFFFFF, moddy[0], "only an admin's chosen icon shows on a custom client");
            assertEquals(1, moddy[1], "a moderator's chosen crown (Player.java:3558-3562)");
            assertEquals(1, icons(live, "pmod")[1], "a player moderator may not choose the admin's crown (:3563-3569)");
            admin.command("set_icon none");
            live.ticks(3);
            assertEquals(0x02FFFFFF, icons(live, "staffer")[0], "no number: none chosen (PlayerModerator.java:803-812)");
        }
    }
}
