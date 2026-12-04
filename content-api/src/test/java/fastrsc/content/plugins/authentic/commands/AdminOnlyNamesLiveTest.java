package fastrsc.content.plugins.authentic.commands;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import fastrsc.backbone.Database;
import fastrsc.server.ContentLiveWorld;
import java.nio.file.Path;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A name only an Admin gives ({@code AdminOnlyNames}, "shar") on a live Uranium world: {@code ::rename} to it by a
 * Moderator is refused in any case and under any alias, a player's own {@code ::rename} renames no one as upstream's
 * (RegularPlayer.java:181-182, :237-242), and an Admin's {@code ::rename} gives it, the account then logging in by it.
 * A deliberate deviation (design §2, D-admin-only-names).
 * Runs only with {@code -Dfastrsc.dataRoot}.
 */
class AdminOnlyNamesLiveTest {

    private static final int ADMIN = 1;
    private static final int MOD = 3;
    private static final int USER = 10;
    private static final int LOGOUT = 102;

    /** Logs {@code name} in and out, its final save made: an offline {@code ::rename} needs a login in the last two weeks. */
    private static void loggedOut(ContentLiveWorld live, String name) throws Exception {
        try (ContentLiveWorld.Client client = live.logIn(name)) {
            ContentLiveWorld.waitFor(() -> {
                if (live.of(name, p -> p) == null) {
                    return true;
                }
                client.send(LOGOUT);
                Thread.sleep(500);
                return false;
            }, name + " logged out");
        }
        try (Database db = Database.open(live.database())) {
            ContentLiveWorld.waitFor(() -> db.idempotent(c -> {
                try (Statement st = c.createStatement(); ResultSet rs = st.executeQuery("SELECT 1 FROM game_sessions s JOIN accounts a"
                        + " ON a.id = s.account_id WHERE lower(a.username) = lower('" + name + "') AND s.world IS NULL")) {
                    return rs.next();
                }
            }), name + "'s final save");
        }
    }

    private static List<String> usernames(ContentLiveWorld live) throws Exception {
        try (Database db = Database.open(live.database())) {
            return db.idempotent(c -> {
                List<String> out = new ArrayList<>();
                try (Statement st = c.createStatement(); ResultSet rs = st.executeQuery("SELECT username FROM accounts ORDER BY lower(username)")) {
                    while (rs.next()) {
                        out.add(rs.getString(1));
                    }
                }
                return out;
            });
        }
    }

    /** Sends {@code command} and waits until {@code client} has been told {@code end}. */
    private static String told(ContentLiveWorld.Client client, String command, String end) throws Exception {
        int from = client.text().length();
        client.command(command);
        ContentLiveWorld.waitFor(() -> client.text().substring(from).contains(end), "\"" + end + "\" after ::" + command);
        return client.text().substring(from);
    }

    @Test
    void onlyAnAdminRenamesToIt(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", ContentLiveWorld.LIVE,
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648), new ContentLiveWorld.Character("jane", MOD, 121, 648),
                new ContentLiveWorld.Character("carl", USER, 122, 648), new ContentLiveWorld.Character("bob", USER, 123, 648))) {
            loggedOut(live, "bob");
            try (ContentLiveWorld.Client mod = live.logIn("jane")) {
                live.ticks(2);
                for (String name : List.of("shar", "Shar", "SHAR", "sHaR")) {
                    told(mod, "rename bob " + name + " no testing", "The name \"" + name + "\" can only be given by an admin.");
                }
                told(mod, "renameplayer bob shar no testing", "The name \"shar\" can only be given by an admin.");
                String dotted = told(mod, "rn bob .shar no testing", "The name \" shar\" can only be given by an admin.");
                assertFalse(dotted.contains("renamed"), dotted);
            }
            try (ContentLiveWorld.Client player = live.logIn("carl")) {
                live.ticks(2);
                told(player, "rename shar", "Message a moderator in game, on Discord, or through the forums, to request a name change.");
            }
            assertEquals(List.of("bob", "carl", "jane", "staffer"), usernames(live));
            try (ContentLiveWorld.Client admin = live.logIn("staffer")) {
                live.ticks(2);
                told(admin, "rename bob Shar no testing", "bob has been renamed to Shar.");
            }
            assertEquals(List.of("carl", "jane", "Shar", "staffer"), usernames(live));
            try (ContentLiveWorld.Client _ = live.logIn("shar")) {
                assertEquals("Shar", live.of("shar", p -> p.username), "logged in by the name");
            }
        }
    }
}
