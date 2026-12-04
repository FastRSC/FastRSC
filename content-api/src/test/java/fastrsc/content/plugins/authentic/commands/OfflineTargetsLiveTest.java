package fastrsc.content.plugins.authentic.commands;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.server.ContentLiveWorld;
import java.nio.file.Path;
import java.sql.ResultSet;
import java.sql.Statement;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Staff commands on a player no world holds, on a live Uranium world, whose store answers on its lanes while the tick
 * goes on ({@link ContentLiveWorld#LIVE}). Upstream runs each statement on the plugin thread before its next line
 * (MySqlGameDatabase.java:2064-2074, :2117-2129, :2184-2213, :179-221, :2836-2852), so a command's check reads the rows
 * its removals left (Admins.java:1161-1186, :1598-1606, :1754-1773, :1852-1883), and a rename's line comes before the
 * command's own (UsernameChange.java:76-81, Moderator.java:479-480, :648-650). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class OfflineTargetsLiveTest {

    private static final int ADMIN = 1;
    private static final int USER = 10;
    private static final int LOGOUT = 102;
    /** Six plain items, none stackable (ItemDefs.json: the iron mace to the medium iron helmet). */
    private static final int ITEMS = 6;

    /** Logs {@code name} in, gives its pack and bank {@link #ITEMS} items each, and logs it out with its final save made. */
    private static void stocked(ContentLiveWorld live, String name) throws Exception {
        try (ContentLiveWorld.Client client = live.logIn(name)) {
            live.of(name, p -> {
                for (int id = 0; id < ITEMS; id++) {
                    p.inventory.add(new fastrsc.server.model.player.Item(id, 1, false, false));
                    p.bank.add(new fastrsc.server.model.player.Item(id, 1, false, false));
                }
                return null;
            });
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

    /** Sends {@code command} and waits until the staff member has been told one of {@code ends}. */
    private static String issued(ContentLiveWorld.Client staff, String command, String... ends) throws Exception {
        int from = staff.text().length();
        staff.command(command);
        ContentLiveWorld.waitFor(() -> {
            String told = staff.text().substring(from);
            for (String end : ends) {
                if (told.contains(end)) {
                    return true;
                }
            }
            return false;
        }, "the end of ::" + command);
        return staff.text().substring(from);
    }

    @Test
    void aWipesCheckReadsTheRowsItsRemovalsLeft(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", ContentLiveWorld.LIVE,
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648), new ContentLiveWorld.Character("bob", USER, 121, 648))) {
            stocked(live, "bob");
            try (ContentLiveWorld.Client staff = live.logIn("staffer")) {
                live.ticks(2);
                String bank = issued(staff, "wipebank bob", "Wiped bank of bob", "item slots still used.");
                assertTrue(bank.contains("Wiped bank of bob"), bank);
                String pack = issued(staff, "wipeinventory bob", "Wiped inventory of bob", "Fail.");
                assertTrue(pack.contains("Wiped inventory of bob"), pack);
            }
        }
    }

    @Test
    void aRemovalsCheckReadsTheRowsItsRemovalsLeft(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", ContentLiveWorld.LIVE,
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648), new ContentLiveWorld.Character("bob", USER, 121, 648))) {
            stocked(live, "bob");
            try (ContentLiveWorld.Client staff = live.logIn("staffer")) {
                live.ticks(2);
                String bank = issued(staff, "rbitem 0 1 bob", "from the bank of bob");
                assertTrue(bank.contains("Bank size changed from " + ITEMS + " unique items to " + (ITEMS - 1) + " item slots still used."), bank);
                String pack = issued(staff, "ritem 0 1 bob", "from the inventory of bob");
                assertTrue(pack.contains("Player still has " + (ITEMS - 1) + " items in their inventory."), pack);
            }
        }
    }

    @Test
    void aRenamesLineComesBeforeTheCommandsOwn(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", ContentLiveWorld.LIVE,
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648), new ContentLiveWorld.Character("bob", USER, 121, 648))) {
            stocked(live, "bob");
            try (ContentLiveWorld.Client staff = live.logIn("staffer")) {
                live.ticks(2);
                String renamed = "@red@bob@whi@ was successfully renamed to @cya@robert";
                String own = "bob has been renamed to robert.";
                int from = staff.text().length();
                staff.command("rename bob robert no testing");
                ContentLiveWorld.waitFor(() -> staff.text().substring(from).contains(renamed) && staff.text().substring(from).contains(own),
                        "both lines of the rename");
                String rename = staff.text().substring(from);
                assertTrue(rename.indexOf(renamed) < rename.indexOf(own), "the rename's line first: " + rename);

                String removed = "@red@robert@whi@ was successfully renamed to @cya@robert";
                String trailing = "... And they had their former name removed!";
                int next = staff.text().length();
                staff.command("removeformername robert");
                ContentLiveWorld.waitFor(() -> staff.text().substring(next).contains(removed) && staff.text().substring(next).contains(trailing),
                        "both lines of the removal");
                String remove = staff.text().substring(next);
                assertTrue(remove.indexOf(removed) < remove.indexOf(trailing), "the rename's line first: " + remove);
                assertFalse(live.log().contains("could not rename"), live.log());
            }
        }
    }
}
