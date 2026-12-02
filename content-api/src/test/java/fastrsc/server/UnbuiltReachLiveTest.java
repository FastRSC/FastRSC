package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Rows B6 and B1 of {@code docs/unbuilt.md} on a live Uranium world, over a socket, as the player each row names: a
 * tutorial skip's global chat notice, and any player's certificate opt-out. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class UnbuiltReachLiveTest {

    private static final int USER = 10;

    /**
     * A player who skips the tutorial (the custom client's packet 84, Player.java:4105-4139) and stays on is told about
     * global chat fifteen seconds on: the block setting cleared, the green lines and the {@code Global$} friend update
     * (Social.java:141-157, :206-227).
     */
    @Test
    void aTutorialSkipIsToldAboutGlobalChat(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("skipper", USER, 216, 744));
                ContentLiveWorld.Client client = live.logIn("skipper")) {
            live.ticks(2);
            client.send(84);
            ContentLiveWorld.waitFor(() -> client.text().contains("Skipped tutorial, welcome to Lumbridge"), "the skip");
            int friendUpdates = count(client.text(), "Global$");
            String last = "@whi@Type @gre@::globalchat@whi@ or @gre@::gc@whi@ for more information.";
            for (int i = 0; i < 4 && !client.text().contains(last); i++) {
                live.ticks(10);
            }
            ContentLiveWorld.waitFor(() -> client.text().contains(last), "the notice's last line");
            ContentLiveWorld.waitFor(() -> count(client.text(), "Global$") > friendUpdates, "the global friend's update");
            String text = client.text();
            // The reading and the speaking requirement are the same on the live confs, so the one line (Social.java:144-145).
            assertTrue(text.contains("@gre@You are now able to see & participate in Global chat features!"), text);
            assertEquals(Boolean.FALSE, live.of("skipper", p -> p.cache.get("setting_block_global_friend")));
            assertFalse(live.log().contains("NOT BUILT"), live.log());
        }
    }

    private static int count(String text, String what) {
        int n = 0;
        for (int at = text.indexOf(what); at >= 0; at = text.indexOf(what, at + 1)) {
            n++;
        }
        return n;
    }

    /**
     * Row B1's key: any player's {@code ::certoptout} and {@code ::certoptoutconfirm} (RegularPlayer.java:954-962) store
     * {@code cert_optout}, the key whose holder's trades, stakes, takes and grabs are refused.
     */
    @Test
    void anyPlayerCanOptOutOfCertificates(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("opter", USER, 120, 648));
                ContentLiveWorld.Client client = live.logIn("opter")) {
            live.ticks(2);
            client.command("certoptout");
            live.ticks(3);
            client.command("certoptoutconfirm");
            ContentLiveWorld.waitFor(() -> live.of("opter", p -> p.cache.containsKey("cert_optout")), "the key stored");
        }
    }
}
