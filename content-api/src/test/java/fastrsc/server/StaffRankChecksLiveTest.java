package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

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
 * A staff command refuses a target of the issuer's rank or above where upstream has no such test, or one for a higher
 * rank alone, a deliberate deviation (design §2, D-staff-rank-checks): {@code ::teleport} of an offline account
 * (Event.java:436-450), {@code ::banall} and {@code ::muteall}'s linked accounts (SuperModerator.java:396,
 * PlayerModerator.java:560), {@code ::copypassword}'s target (Admins.java:3473-3521). Each is tested with a target of
 * a higher rank, of the issuer's and of a lower, the linked ones and the teleport's with a player too. Runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class StaffRankChecksLiveTest {

    private static final String LINKED = "10.9.8.7";

    /** An owner, two administrators, two super moderators, a moderator and a player, the last four of one address. */
    private static final ContentLiveWorld.Character[] STAFF = {
        new ContentLiveWorld.Character("owner", 0, 120, 640), new ContentLiveWorld.Character("boss", 1, 120, 648),
        new ContentLiveWorld.Character("peer", 1, 120, 641, LINKED), new ContentLiveWorld.Character("smod", 2, 120, 649),
        new ContentLiveWorld.Character("smod2", 2, 120, 642, LINKED), new ContentLiveWorld.Character("mod", 3, 120, 643, LINKED),
        new ContentLiveWorld.Character("pleb", 10, 120, 644, LINKED),
    };

    @Test
    void anOfflineTeleportRefusesTheIssuersRankAndAbove(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), STAFF);
                ContentLiveWorld.Client smod = live.logIn("smod");
                Database db = Database.open(live.database())) {
            live.ticks(3);
            String refused = "You can not teleport a staff member of equal or greater rank.";
            smod.command("teleport peer 125 650");
            ContentLiveWorld.waitFor(() -> count(smod.text(), refused) == 1, "an administrator refused");
            smod.command("teleport smod2 125 650");
            ContentLiveWorld.waitFor(() -> count(smod.text(), refused) == 2, "a super moderator refused");
            smod.command("teleport mod 125 650");
            ContentLiveWorld.waitFor(() -> smod.text().contains("You have teleported mod to"), "a moderator moved");
            smod.command("teleport pleb 125 650");
            ContentLiveWorld.waitFor(() -> smod.text().contains("You have teleported pleb to"), "a player moved");
            assertFalse(smod.text().contains("You have teleported peer to") || smod.text().contains("You have teleported smod2 to"));
            assertEquals(List.of("mod 125", "peer 120", "pleb 125", "smod2 120"), query(db,
                    "SELECT a.username || ' ' || c.x FROM characters c JOIN accounts a ON a.id = c.account_id"
                            + " WHERE a.username IN ('peer', 'smod2', 'mod', 'pleb') ORDER BY a.username"));
        }
    }

    @Test
    void banallSkipsTheIssuersRankAndAbove(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), STAFF);
                ContentLiveWorld.Client smod = live.logIn("smod");
                Database db = Database.open(live.database())) {
            live.ticks(3);
            smod.command("banall pleb 10");
            ContentLiveWorld.waitFor(() -> smod.text().contains(
                    "2 account(s) related to pleb have been banned for 10 minutes. (2 staff skipped)"), "::banall answered");
            assertEquals(List.of("mod", "pleb"), query(db, "SELECT a.username FROM accounts a JOIN users u ON u.id = a.user_id"
                    + " WHERE u.banned_until_ms > 0 ORDER BY a.username"),
                    "the moderator and the player banned, the administrator and the other super moderator not");
        }
    }

    @Test
    void muteallSkipsTheIssuersRankAndAbove(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), STAFF);
                ContentLiveWorld.Client smod = live.logIn("smod")) {
            live.ticks(3);
            smod.command("muteall pleb 5");
            ContentLiveWorld.waitFor(() -> smod.text().contains("2 account(s) related to pleb have been muted. (2 staff skipped)"),
                    "::muteall answered: the moderator and the player muted, the administrator and the other super moderator not");
        }
    }

    @Test
    void copypasswordRefusesATargetOfTheIssuersRankAndAbove(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), STAFF);
                ContentLiveWorld.Client boss = live.logIn("boss");
                Database db = Database.open(live.database())) {
            live.ticks(3);
            db.tx(c -> {
                try (Statement st = c.createStatement()) {
                    st.executeUpdate("UPDATE users SET password = 'kept' WHERE id IN (SELECT user_id FROM accounts"
                            + " WHERE username IN ('owner', 'peer', 'smod2'))");
                }
                return null;
            });
            String refused = "You can not modify the password of a staff member of equal or greater rank.";
            boss.command("copypassword pleb owner");
            ContentLiveWorld.waitFor(() -> count(boss.text(), refused) == 1, "the owner refused");
            boss.command("copypassword pleb peer");
            ContentLiveWorld.waitFor(() -> count(boss.text(), refused) == 2, "the other administrator refused");
            boss.command("copypassword pleb smod2");
            ContentLiveWorld.waitFor(() -> boss.text().contains("The password for smod2 has been updated to the password from pleb"),
                    "a super moderator's password copied");
            assertEquals(List.of("owner kept", "peer kept", "smod2 pleb's"), query(db,
                    "SELECT a.username || ' ' || CASE WHEN au.password = pu.password THEN 'pleb''s' ELSE au.password END"
                            + " FROM accounts a JOIN users au ON au.id = a.user_id, accounts p JOIN users pu ON pu.id = p.user_id"
                            + " WHERE p.username = 'pleb' AND a.username IN ('owner', 'peer', 'smod2') ORDER BY a.username"));
        }
    }

    private static int count(String text, String line) {
        int n = 0;
        for (int i = text.indexOf(line); i >= 0; i = text.indexOf(line, i + 1)) {
            n++;
        }
        return n;
    }

    private static List<String> query(Database db, String sql) {
        return db.idempotent(c -> {
            List<String> out = new ArrayList<>();
            try (Statement st = c.createStatement(); ResultSet rs = st.executeQuery(sql)) {
                while (rs.next()) {
                    out.add(rs.getString(1));
                }
            }
            return out;
        });
    }
}
