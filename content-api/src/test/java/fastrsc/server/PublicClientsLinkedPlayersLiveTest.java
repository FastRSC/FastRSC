package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.backbone.Database;
import java.nio.file.Path;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Under {@code public_clients_only} an address not public links no characters ({@code WorldDatabase.linkedPlayers}):
 * {@code ::banall} of a character recorded only at 0.0.0.0, an operator-local session's or one never logged in, or only
 * at a LAN address, is a webclient-only player's in upstream's words and bans none of the others recorded there, where
 * upstream's {@code LIKE '%0.0.0.0%'} (MySqlQueries.java:176-178) would take them all; a public address links the
 * characters at that address alone, not one at 15.6.7.9, which {@code %5.6.7.9%} takes. A deliberate deviation (design §2, D-public-clients).
 * Runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class PublicClientsLinkedPlayersLiveTest {

    private static final ContentLiveWorld.Character[] CHARACTERS = {
        new ContentLiveWorld.Character("smod", 2, 120, 649, "5.6.7.8"),
        new ContentLiveWorld.Character("bot1", 10, 120, 641, "0.0.0.0"),
        new ContentLiveWorld.Character("bot2", 10, 120, 642, "0.0.0.0"),
        new ContentLiveWorld.Character("fresh", 10, 120, 643, "0.0.0.0"),
        new ContentLiveWorld.Character("pub", 10, 120, 644, "5.6.7.9"),
        new ContentLiveWorld.Character("pubalt", 10, 120, 645, "5.6.7.9"),
        new ContentLiveWorld.Character("pubish", 10, 120, 646, "15.6.7.9"),
        new ContentLiveWorld.Character("lan", 10, 120, 647, "192.168.1.5"),
        new ContentLiveWorld.Character("lanalt", 10, 120, 648, "192.168.1.5"),
    };

    @Test
    void anAddressNotPublicLinksNoCharacters(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of("public_clients_only", "true",
                        "operator_local_accounts", "smod"), CHARACTERS);
                ContentLiveWorld.Client smod = live.logIn("smod");
                Database db = Database.open(live.database())) {
            live.ticks(3);
            smod.command("banall bot1 10");
            ContentLiveWorld.waitFor(() -> smod.text().contains("bot1 was a webclient-only player."),
                    "::banall of a character at 0.0.0.0 answered");
            smod.command("banall lan 10");
            ContentLiveWorld.waitFor(() -> smod.text().contains("lan was a webclient-only player."),
                    "::banall of a character at a LAN address answered");
            assertEquals(List.of(), banned(db), "no character at 0.0.0.0 or the LAN banned");
            smod.command("banall pub 10");
            ContentLiveWorld.waitFor(() -> smod.text().contains("2 account(s) related to pub have been banned for 10 minutes."),
                    "::banall of a public address answered");
            assertEquals(List.of("pub", "pubalt"), banned(db));
        }
    }

    private static List<String> banned(Database db) {
        return db.idempotent(c -> {
            List<String> out = new ArrayList<>();
            try (Statement st = c.createStatement(); ResultSet rs = st.executeQuery("SELECT a.username FROM accounts a JOIN users u"
                    + " ON u.id = a.user_id WHERE u.banned_until_ms > 0 ORDER BY a.username")) {
                while (rs.next()) {
                    out.add(rs.getString(1));
                }
            }
            return out;
        });
    }
}
