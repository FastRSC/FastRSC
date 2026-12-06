package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Pg;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.admin.AccountsCli;
import fastrsc.server.login.RsaKeys;
import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.Statement;
import java.time.Duration;
import java.util.Properties;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.function.BooleanSupplier;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The account tools while a world of the deployment runs, over real sockets: an account the command line makes logs in
 * with its password and is known to the running world at once (a friend request for it is taken); a password change of
 * a player online is made, a rename of one waits for its logout on the world holding it, and the group and a mute are
 * made; a ban of a player online logs it out, as {@code ::ban} does (GameDatabase.java:467-469), and its next login is
 * answered 11; once the player has logged out, its new name is what its next login is called by, its old name gone from
 * the running world's account index, and its new password, a group and a ban are what its next login meets (the
 * answer's group code, LoginResponse.java:53; a ban's 12). Needs {@code -Dfastrsc.dataRoot}.
 */
class AccountsOnRunningWorldsTest {

    private static final String NEW = "Newcomer";

    private record Ran(int code, String out, String err) {}

    private static Ran cli(Path config, String... args) throws Exception {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        ByteArrayOutputStream err = new ByteArrayOutputStream();
        String[] all = new String[args.length + 1];
        all[0] = config.toString();
        System.arraycopy(args, 0, all, 1, args.length);
        int code = AccountsCli.run(all, new PrintStream(out, true, StandardCharsets.UTF_8), new PrintStream(err, true, StandardCharsets.UTF_8));
        return new Ran(code, out.toString(StandardCharsets.UTF_8), err.toString(StandardCharsets.UTF_8));
    }

    /** A change made once the logout's final save has released the session, as an operator tries again after it. */
    private static int once(Path config, String... args) throws Exception {
        long deadline = System.nanoTime() + Duration.ofSeconds(15).toNanos();
        while (true) {
            Ran r = cli(config, args);
            if (r.code() != 1 || !r.err().contains("is online on world") || System.nanoTime() > deadline) {
                return r.code();
            }
            Thread.sleep(200);
        }
    }

    @Test
    void the_tools_change_accounts_beside_a_running_world(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        RsaKeys keys = RsaKeys.load(root);
        Deployed.accounts(url, root, "alice", "dave");
        Properties props = Deployed.properties(url, root, dir, 1);
        Path config = dir.resolve("tools.properties");
        try (Writer w = Files.newBufferedWriter(config)) {
            props.store(w, "the deployment the tools change");
        }
        Path password = dir.resolve("password");
        Files.writeString(password, "firstpass\n");
        Path second = dir.resolve("second");
        Files.writeString(second, "secondpass\n");

        try (Worlds worlds = Worlds.boot(Deployed.config(url, root, dir, 1))) {
            int port = worlds.worlds().getFirst().server().port();
            try (Client alice = Client.connect(port, "alice")) {
                alice.sendLogin(Deployed.PASSWORD, keys);
                assertEquals(0x40, alice.answer() & 0x40);

                Ran made = cli(config, "create", NEW, "--password-file", password.toString());
                assertEquals(0, made.code(), made.err());
                // The running world's account index has it from the bus: the friend request is taken, not "unknown player".
                Client.Frame added = null;
                for (int tries = 0; tries < 20 && added == null; tries++) {
                    alice.addFriend(NEW);
                    added = alice.await(f -> f.opcode() == Client.FRIEND_UPDATE && Client.FriendUpdate.of(f).name().equals(NEW),
                            Duration.ofMillis(500));
                }
                assertNotNull(added, "the running world knows the account the tools made");

                // A password and a rename of a player online are made: the password at once, the rename by the world
                // holding it after its logout, which tells it so (docs/account-changes.md §4.8).
                Ran pw = cli(config, "password", "alice", "--password-file", second.toString());
                assertEquals(0, pw.code(), pw.err());
                Ran renamed = cli(config, "rename", "alice", "Alicia");
                assertEquals(0, renamed.code(), renamed.err());
                assertTrue(renamed.out().startsWith("alice is online: renamed to Alicia at their logout"), renamed.out());
                assertEquals(1L, Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'alice'"), "not before the logout");
                for (String[] change : new String[][] {{"group", "alice", "8"}, {"mute", "alice", "5"}}) {
                    Ran r = cli(config, change);
                    assertEquals(0, r.code(), change[0] + ": " + r.err());
                }
                Ran seen = cli(config, "lookup", "alice");
                assertTrue(seen.out().contains("  online on world 1 (One)\n  group 8 (Player Moderator), muted until "), seen.out());
                try (Client dave = Client.connect(port, "dave")) {
                    dave.sendLogin(Deployed.PASSWORD, keys);
                    assertEquals(0x40, dave.answer() & 0x40);
                    assertNotNull(dave.await(f -> true, Duration.ofSeconds(10)), "dave entered");
                    Ran banned = cli(config, "ban", "dave", "60");
                    assertEquals(0, banned.code(), banned.err());
                    // The client never asks to log out: the world ends the session.
                    long deadline = System.nanoTime() + Duration.ofSeconds(15).toNanos();
                    while (!dave.ended() && System.nanoTime() < deadline) {
                        dave.await(f -> false, Duration.ofMillis(300));
                    }
                    assertTrue(dave.ended(), "the world logs the banned player out");
                }
                int answer = Client.ACCOUNT_LOGGEDIN;
                for (int tries = 0; tries < 50 && answer == Client.ACCOUNT_LOGGEDIN; tries++) {
                    try (Client c = Client.connect(port, "dave")) {
                        c.sendLogin(Deployed.PASSWORD, keys);
                        answer = c.answer();
                    }
                    Thread.sleep(200);
                }
                assertEquals(11, answer, "banned for a while");
                assertTrue(alice.logOut(Duration.ofSeconds(20)), "alice logged out");
            }
            long renamedBy = System.nanoTime() + Duration.ofSeconds(15).toNanos();
            while (Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Alicia'") == 0) {
                assertTrue(System.nanoTime() < renamedBy, "renamed after alice's final save");
                Thread.sleep(100);
            }

            try (Client c = Client.connect(port, NEW)) {
                c.sendLogin("firstpass", keys);
                int answer = c.answer();
                assertEquals(64, answer, "the made account logs in as a player: " + answer);
                assertTrue(c.logOut(Duration.ofSeconds(20)));
            }

            assertEquals(0, once(config, "group", "Alicia", "moderator"));
            try (Client c = Client.connect(port, "Alicia")) {
                c.sendLogin(Deployed.PASSWORD, keys);
                assertEquals(3, c.answer(), "the old password is refused");
            }
            try (Client c = Client.connect(port, "Alicia")) {
                c.sendLogin("secondpass", keys);
                assertEquals(82, c.answer(), "a moderator's login answer (LoginResponse.java:53)");
                assertTrue(c.logOut(Duration.ofSeconds(20)));
            }

            Worlds.World world = worlds.worlds().getFirst();
            fastrsc.server.social.Backbone index = world.host().backbone();
            for (int tries = 0; tries < 100 && world.server().call(() -> index.account("Alicia"), 5_000) == null; tries++) {
                Thread.sleep(100);
            }
            assertNotNull(world.server().call(() -> index.account("Alicia"), 5_000), "the running world has the new name");
            assertEquals(null, world.server().call(() -> index.account("alice"), 5_000), "and no longer the old one");
            try (Client c = Client.connect(port, "Alicia")) {
                c.sendLogin("secondpass", keys);
                assertEquals(82, c.answer(), "the renamed account logs in by its new name");
                assertTrue(c.logOut(Duration.ofSeconds(20)));
            }
            assertEquals(0, once(config, "ban", "Alicia", "-1"));
            try (Client c = Client.connect(port, "Alicia")) {
                c.sendLogin("secondpass", keys);
                assertEquals(12, c.answer(), "banned for good");
            }
        }
    }

    private static void until(BooleanSupplier holds, String what) throws InterruptedException {
        long deadline = System.nanoTime() + Duration.ofSeconds(15).toNanos();
        while (!holds.getAsBoolean()) {
            assertTrue(System.nanoTime() < deadline, "timed out waiting: " + what);
            Thread.sleep(20);
        }
    }

    /**
     * A ban whose kick reaches the world after its claim of the session took hold and before the player joined: the
     * join meets the kick and logs the player out, as it does a player online (GameDatabase.java:467-469). The claim
     * waits on the session's row lock until the game thread is held; the kick is then read off the bus before the next
     * tick boundary, which applies what arrived before it takes the joins.
     */
    @Test
    void a_kick_between_the_claim_and_the_join_is_met_at_the_join(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        RsaKeys keys = RsaKeys.load(root);
        Deployed.accounts(url, root, "dave");
        Path config = dir.resolve("tools.properties");
        try (Writer w = Files.newBufferedWriter(config)) {
            Deployed.properties(url, root, dir, 1).store(w, "the deployment the tools change");
        }
        String session = "FROM game_sessions WHERE account_id = (SELECT id FROM accounts WHERE lower(username) = 'dave')";
        Properties user = new Properties();
        user.setProperty("user", "postgres");
        try (Worlds worlds = Worlds.boot(Deployed.config(url, root, dir, 1))) {
            Worlds.World world = worlds.worlds().getFirst();
            CountDownLatch held = new CountDownLatch(1);
            CountDownLatch letGo = new CountDownLatch(1);
            try (Connection lock = new org.postgresql.Driver().connect(url, user);
                    Client dave = Client.connect(world.server().port(), "dave")) {
                lock.setAutoCommit(false);
                try (Statement s = lock.createStatement()) {
                    s.execute("INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters WHERE account_id ="
                            + " (SELECT id FROM accounts WHERE lower(username) = 'dave') ON CONFLICT DO NOTHING");
                    s.execute("SELECT 1 " + session + " FOR UPDATE");
                }
                dave.sendLogin(Deployed.PASSWORD, keys);
                until(() -> Pg.one(url, "SELECT count(*) FROM pg_locks WHERE NOT granted") > 0, "the claim waits on the session");
                Thread game = Thread.ofPlatform().name("holds the game thread").start(() -> {
                    try {
                        world.server().call(() -> {
                            held.countDown();
                            letGo.await();
                            return null;
                        }, 60_000);
                    } catch (java.util.concurrent.TimeoutException e) {
                        throw new IllegalStateException(e);
                    }
                });
                assertTrue(held.await(15, TimeUnit.SECONDS), "the game thread held");
                lock.commit();
                until(() -> Pg.one(url, "SELECT count(*) " + session + " AND world = 1") == 1, "the claim took hold");
                Ran banned = cli(config, "ban", "dave", "60");
                assertEquals(0, banned.code(), banned.err());
                long kick = Pg.one(url, "SELECT max(id) FROM bus_messages");
                until(() -> world.node().endpoint().readThrough() >= kick, "the kick read off the bus");
                letGo.countDown();
                game.join();

                assertEquals(0x40, dave.answer() & 0x40, "the claim read the account before the ban: the login goes on");
                long deadline = System.nanoTime() + Duration.ofSeconds(15).toNanos();
                while (!dave.ended() && System.nanoTime() < deadline) {
                    dave.await(f -> false, Duration.ofMillis(300));
                }
                assertTrue(dave.ended(), "the join met the kick and logged the player out");
            }
            int answer = Client.ACCOUNT_LOGGEDIN;
            for (int tries = 0; tries < 50 && answer == Client.ACCOUNT_LOGGEDIN; tries++) {
                try (Client c = Client.connect(world.server().port(), "dave")) {
                    c.sendLogin(Deployed.PASSWORD, keys);
                    answer = c.answer();
                }
                Thread.sleep(200);
            }
            assertEquals(11, answer, "banned for a while");
        }
    }

    /** Lets {@code n} of the world's tick boundaries pass, each taking what the bus brought by then. */
    private static void boundaries(Worlds.World world, int n) throws Exception {
        for (int i = 0; i < n; i++) {
            world.server().call(() -> null, 10_000);
        }
    }

    /**
     * A rename the tools park with the world whose claim of the session took hold and whose player has not joined yet:
     * the world keeps it until the join, the account keeping its name while the player plays under it, and makes it after
     * the player's final save; it is never made under the player joining (docs/account-changes.md §4.9).
     */
    @Test
    void a_rename_reaching_a_claim_not_yet_joined_waits_for_the_logout(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        RsaKeys keys = RsaKeys.load(root);
        Deployed.accounts(url, root, "dave");
        Path config = dir.resolve("tools.properties");
        try (Writer w = Files.newBufferedWriter(config)) {
            Deployed.properties(url, root, dir, 1).store(w, "the deployment the tools change");
        }
        String session = "FROM game_sessions WHERE account_id = (SELECT id FROM accounts WHERE lower(username) = 'dave')";
        Properties user = new Properties();
        user.setProperty("user", "postgres");
        try (Worlds worlds = Worlds.boot(Deployed.config(url, root, dir, 1))) {
            Worlds.World world = worlds.worlds().getFirst();
            CountDownLatch held = new CountDownLatch(1);
            CountDownLatch letGo = new CountDownLatch(1);
            try (Connection lock = new org.postgresql.Driver().connect(url, user);
                    Client dave = Client.connect(world.server().port(), "dave")) {
                lock.setAutoCommit(false);
                try (Statement s = lock.createStatement()) {
                    s.execute("INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters WHERE account_id ="
                            + " (SELECT id FROM accounts WHERE lower(username) = 'dave') ON CONFLICT DO NOTHING");
                    s.execute("SELECT 1 " + session + " FOR UPDATE");
                }
                dave.sendLogin(Deployed.PASSWORD, keys);
                until(() -> Pg.one(url, "SELECT count(*) FROM pg_locks WHERE NOT granted") > 0, "the claim waits on the session");
                Thread game = Thread.ofPlatform().name("holds the game thread").start(() -> {
                    try {
                        world.server().call(() -> {
                            held.countDown();
                            letGo.await();
                            return null;
                        }, 60_000);
                    } catch (java.util.concurrent.TimeoutException e) {
                        throw new IllegalStateException(e);
                    }
                });
                assertTrue(held.await(15, TimeUnit.SECONDS), "the game thread held");
                lock.commit();
                until(() -> Pg.one(url, "SELECT count(*) " + session + " AND world = 1") == 1, "the claim took hold");
                Ran renamed = cli(config, "rename", "dave", "Davey");
                assertEquals(0, renamed.code(), renamed.err());
                assertTrue(renamed.out().startsWith("dave is online: renamed to Davey at their logout"), renamed.out());
                long parked = Pg.one(url, "SELECT max(id) FROM bus_messages");
                until(() -> world.node().endpoint().readThrough() >= parked, "the parked rename read off the bus");
                letGo.countDown();
                game.join();

                assertEquals(0x40, dave.answer() & 0x40, "the login goes on");
                assertNotNull(dave.await(f -> true, Duration.ofSeconds(10)), "dave entered");
                boundaries(world, 5);
                assertEquals(1L, Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'dave'"), "not renamed under dave in play");
                assertTrue(dave.logOut(Duration.ofSeconds(20)), "dave logged out");
            }
            until(() -> Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Davey'") == 1, "renamed after dave's final save");
        }
    }

    /**
     * A rename parked with a world whose player has gone by the time it arrives is made by that world, and that world's
     * players listing the account follow it in memory, as the issuer's world's do for a rename it makes
     * (UsernameChange.java:46-73).
     */
    @Test
    void a_rename_the_holder_makes_itself_moves_its_own_listers(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        RsaKeys keys = RsaKeys.load(root);
        Deployed.accounts(url, root, "erin", "lena");
        long erin = fastrsc.server.login.Logins.usernameToHash("erin");
        Pg.exec(url, "INSERT INTO account_friends (account_id, hash, ord, name, former_name) SELECT id, " + erin + ", 0, 'erin', ''"
                + " FROM accounts WHERE username = 'lena'");
        long character = Pg.one(url, "SELECT c.id FROM characters c JOIN accounts a ON a.id = c.account_id WHERE a.username = 'erin'");
        try (Worlds worlds = Worlds.boot(Deployed.config(url, root, dir, 1))) {
            Worlds.World world = worlds.worlds().getFirst();
            try (Client lena = Client.connect(world.server().port(), "lena")) {
                lena.sendLogin(Deployed.PASSWORD, keys);
                assertEquals(0x40, lena.answer() & 0x40);
                assertNotNull(lena.await(f -> f.opcode() == Client.FRIEND_UPDATE && Client.FriendUpdate.of(f).name().equals("erin"),
                        Duration.ofSeconds(10)), "lena lists erin");
                // Parked with this world at an epoch erin no longer holds here: her session ended before it arrived.
                world.node().endpoint().post(fastrsc.backbone.store.AccountRows.parked(new fastrsc.server.social.StaffOrder.RenameParked(
                        new fastrsc.server.persist.CharacterStore.Rename(character, "erin", "Erina", "erin", erin, 0, 0, "staff", ""), 1, 999,
                        java.util.List.of(), "")));
                until(() -> Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'Erina'") == 1, "made by the world it was parked with");
                Client.Frame moved = lena.await(f -> f.opcode() == Client.FRIEND_UPDATE && Client.FriendUpdate.of(f).name().equals("Erina"),
                        Duration.ofSeconds(15));
                assertNotNull(moved, "lena's list in memory follows, as UsernameChange.java:61 tells her");
                assertEquals("erin", Client.FriendUpdate.of(moved).formerName());
                assertTrue(lena.logOut(Duration.ofSeconds(20)));
            }
        }
    }

    /**
     * A parked rename whose new name another account took meanwhile is not made at the player's logout, and the logout
     * goes on: the session freed, the player let go, its next login taken.
     */
    @Test
    void a_rename_whose_name_was_taken_meanwhile_lets_the_player_log_out(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        RsaKeys keys = RsaKeys.load(root);
        Deployed.accounts(url, root, "dave");
        Path config = dir.resolve("tools.properties");
        try (Writer w = Files.newBufferedWriter(config)) {
            Deployed.properties(url, root, dir, 1).store(w, "the deployment the tools change");
        }
        Path password = dir.resolve("password");
        Files.writeString(password, "firstpass\n");
        try (Worlds worlds = Worlds.boot(Deployed.config(url, root, dir, 1))) {
            Worlds.World world = worlds.worlds().getFirst();
            try (Client dave = Client.connect(world.server().port(), "dave")) {
                dave.sendLogin(Deployed.PASSWORD, keys);
                assertEquals(0x40, dave.answer() & 0x40);
                assertNotNull(dave.await(f -> true, Duration.ofSeconds(10)), "dave entered");
                Ran renamed = cli(config, "rename", "dave", "Davey");
                assertEquals(0, renamed.code(), renamed.err());
                assertTrue(renamed.out().startsWith("dave is online"), renamed.out());
                long parked = Pg.one(url, "SELECT max(id) FROM bus_messages");
                until(() -> world.node().endpoint().readThrough() >= parked, "the parked rename read off the bus");
                // Taken by the world at a boundary, before dave's logout, which makes it.
                boundaries(world, 2);
                Ran made = cli(config, "create", "Davey", "--password-file", password.toString());
                assertEquals(0, made.code(), made.err());
                assertTrue(dave.logOut(Duration.ofSeconds(20)), "dave logged out");
            }
            until(() -> Pg.one(url, "SELECT count(*) FROM game_sessions s JOIN accounts a ON a.id = s.account_id WHERE a.username = 'dave'"
                    + " AND s.world IS NULL") == 1, "dave's session freed");
            int answer = Client.ACCOUNT_LOGGEDIN;
            for (int tries = 0; tries < 50 && answer == Client.ACCOUNT_LOGGEDIN; tries++) {
                try (Client c = Client.connect(world.server().port(), "dave")) {
                    c.sendLogin(Deployed.PASSWORD, keys);
                    answer = c.answer();
                    if ((answer & 0x40) != 0) {
                        assertTrue(c.logOut(Duration.ofSeconds(20)));
                    }
                }
                Thread.sleep(200);
            }
            assertEquals(0x40, answer & 0x40, "dave let go and in again under the old name: " + answer);
            assertEquals(1L, Pg.one(url, "SELECT count(*) FROM accounts WHERE username = 'dave'"), "not renamed onto the taken name");
        }
    }
}
