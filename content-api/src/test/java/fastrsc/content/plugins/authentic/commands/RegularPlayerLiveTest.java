package fastrsc.content.plugins.authentic.commands;

import static org.junit.jupiter.api.Assertions.assertFalse;

import fastrsc.server.ContentLiveWorld;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * {@code RegularPlayer}'s party and clan commands, deliberate deviations (design §2, U16, U17): each returns where upstream throws
 * on no party or clan or no argument (RegularPlayer.java:83, :537, :669, :768, :779, :796), and {@code ::clankick} tests
 * the clan's kick setting where upstream reads index 3 of its three (:565, Clan.java:18). On a live Uranium world with
 * clans, its content and the test capability over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class RegularPlayerLiveTest {

    @Test
    void commandsWithNoPartyClanOrArgumentEndQuietly(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of("want_clans", "true"),
                new ContentLiveWorld.Character("loner", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("loner")) {
            live.ticks(2);
            for (String command : new String[] {"leaveparty", "shareloot", "shareexp", "joinclan", "g", "claninvite someone"}) {
                client.command(command);
                live.ticks(2);
            }
            live.ticks(2);
            assertFalse(live.log().contains("content: plugin threw"), live.log());
        }
    }

    @Test
    void aClanLeadersKickIsTested(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of("want_clans", "true"),
                new ContentLiveWorld.Character("leader", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("leader")) {
            live.ticks(2);
            // The clan interface's create (InterfaceOptionHandler.java:356-385): its name and tag.
            ByteArrayOutputStream create = new ByteArrayOutputStream();
            create.write(11);
            create.write(0);
            create.writeBytes("Greens\nGRN\n".getBytes(StandardCharsets.ISO_8859_1));
            client.send(199, create.toByteArray());
            ContentLiveWorld.waitFor(() -> client.text().contains("You have created clan"), "the clan made");
            client.command("clankick nobody");
            ContentLiveWorld.waitFor(() -> client.text().contains("nobody has been kicked from clan Greens"), "the kick");
            assertFalse(live.log().contains("content: plugin threw"), live.log());
        }
    }
}
