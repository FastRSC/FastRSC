package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertFalse;

import fastrsc.server.login.Logins;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A client of 204 or below whose private message is refused for privacy, or goes to an account offline, is told "@cya@
 * <name> is offline or has privacy mode enabled" (GameStateUpdater.java:1345-1346, :1359-1363); a custom client is
 * told nothing of a refusal and "player unavailable" of an account offline. The sender logs in as the custom client and
 * is then given 203's profile on the game thread, its messages queued there as the packet handler queues them. On a
 * live world over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class LegacyPrivateMessageLiveTest {

    @Test
    void aRefusedOrUndeliveredMessageIsAnswered(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("sender", 10, 120, 648),
                new LiveWorld.Character("friend", 10, 121, 648), new LiveWorld.Character("absent", 10, 122, 648));
                LiveWorld.Client sender = live.logIn("sender");
                LiveWorld.Client friend = live.logIn("friend")) {
            live.ticks(2);
            // The friend blocks every private message: chat, private, trade, duel.
            friend.send(64, (byte) 0, (byte) 2, (byte) 0, (byte) 0);
            live.ticks(3);
            live.call(() -> {
                Player p = live.server.world().onlinePlayer.apply(Logins.usernameToHash("sender"));
                p.profile = ClientProfile.of(203, ClientProfile.LoginLimits.NONE, false);
                p.friends.put(Logins.usernameToHash("friend"), "friend");
                p.privateMessages.add(new Player.PrivateMessage("hello", Logins.usernameToHash("friend")));
                return null;
            });
            String refused = "@cya@" + Logins.hashToUsername(Logins.usernameToHash("friend")) + " is offline or has privacy mode enabled";
            LiveWorld.waitFor(() -> sender.text().contains(refused), "the refusal answered");
            live.call(() -> live.server.world().onlinePlayer.apply(Logins.usernameToHash("sender")).privateMessages
                    .add(new Player.PrivateMessage("hello", Logins.usernameToHash("absent"))));
            String offline = "@cya@" + Logins.hashToUsername(Logins.usernameToHash("absent")) + " is offline or has privacy mode enabled";
            LiveWorld.waitFor(() -> sender.text().contains(offline), "the account offline answered");
            assertFalse(sender.text().contains("player unavailable"), "not the custom client's line");
        }
    }
}
