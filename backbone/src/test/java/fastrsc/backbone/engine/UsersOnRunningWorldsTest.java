package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Pg;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.Operator;
import fastrsc.backbone.admin.Users;
import fastrsc.server.login.RsaKeys;
import java.io.Writer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A user's accounts on a running world, over real sockets (docs/2026-11-27-users-and-accounts.md): two accounts a
 * user made on the website log in by their own names with the user's one game password; a new game password is what the
 * next login meets, the old one refused although the world's login cache held its match; a ban of one account logs the
 * user's other account out where it plays and refuses both, while the user still signs in to the website. Runs only
 * with {@code -Dfastrsc.dataRoot}. A user's state is every account of theirs,
 * a deliberate deviation (design §2, D-user-state).
 */
class UsersOnRunningWorldsTest {

    private static int login(int port, String name, String password, RsaKeys keys) throws Exception {
        try (Client c = Client.connect(port, name)) {
            c.sendLogin(password, keys);
            int answer = c.answer();
            if ((answer & 0x40) != 0) {
                assertTrue(c.logOut(Duration.ofSeconds(20)), name + " logged out");
            }
            return answer;
        }
    }

    /** {@link #login}, tried again while the last session's release is still on its way. */
    private static int loginOnce(int port, String name, String password, RsaKeys keys) throws Exception {
        int answer = Client.ACCOUNT_LOGGEDIN;
        for (int tries = 0; tries < 50 && answer == Client.ACCOUNT_LOGGEDIN; tries++) {
            answer = login(port, name, password, keys);
            if (answer == Client.ACCOUNT_LOGGEDIN) {
                Thread.sleep(200);
            }
        }
        return answer;
    }

    @Test
    void a_users_accounts_share_its_game_password_and_its_ban(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        RsaKeys keys = RsaKeys.load(root);
        Path config = dir.resolve("tools.properties");
        try (Writer w = Files.newBufferedWriter(config)) {
            Deployed.properties(url, root, dir, 1).store(w, "the deployment");
        }
        try (Worlds worlds = Worlds.boot(Deployed.config(url, root, dir, 1));
                Operator op = Operator.open(config, dir)) {
            int port = worlds.worlds().getFirst().server().port();
            Users users = op.accounts().users();
            Users.SignedIn in = users.signIn(new Users.Proved("discord", "123456789", "tester", "Tester", ""));
            users.createAccount(in.user(), "Arya", "10.0.0.1");
            users.createAccount(in.user(), "Brienne", "10.0.0.1");
            assertEquals(3, loginOnce(port, "Arya", "firstpass", keys), "no game password set yet: no login matches");
            users.setGamePassword(in.user(), "firstpass", null);

            assertEquals(64, loginOnce(port, "Arya", "firstpass", keys) & 0x7f, "the user's password logs in its account");
            assertEquals(64, loginOnce(port, "Brienne", "firstpass", keys) & 0x7f, "and every other account of theirs");
            assertEquals(64, loginOnce(port, "Arya", "firstpass", keys) & 0x7f, "again, from the login cache");

            users.setGamePassword(in.user(), "secondpass", null);
            assertEquals(3, loginOnce(port, "Arya", "firstpass", keys), "the old password refused at the next login, cache or not");
            assertEquals(3, loginOnce(port, "Brienne", "firstpass", keys));
            assertEquals(64, loginOnce(port, "Brienne", "secondpass", keys) & 0x7f, "the new one taken");

            try (Client brienne = Client.connect(port, "Brienne")) {
                brienne.sendLogin("secondpass", keys);
                assertEquals(0x40, brienne.answer() & 0x40);
                op.accounts().ban("Arya", 60, "operator");
                long deadline = System.nanoTime() + Duration.ofSeconds(15).toNanos();
                while (!brienne.ended() && System.nanoTime() < deadline) {
                    brienne.await(f -> false, Duration.ofMillis(300));
                }
                assertTrue(brienne.ended(), "a ban of one account is the user's: its other account is logged out where it plays");
            }
            assertEquals(11, loginOnce(port, "Brienne", "secondpass", keys), "banned for a while");
            assertEquals(11, loginOnce(port, "Arya", "secondpass", keys));

            Users.SignedIn again = users.signIn(new Users.Proved("discord", "123456789", "tester", "Tester", ""));
            Accounts.MapSession site = op.accounts().userLogin(again.user(), again.login(), "10.0.0.1", "", Accounts.MapPolicy.of(true));
            assertEquals(in.user(), site.userId(), "the banned user still signs in to the website");
            assertFalse(site.staff());
        }
    }
}
