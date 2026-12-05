package fastrsc.backbone.admin;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.persist.CharacterRow;
import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The command line on a config file as the importer's: each command's line, a refusal's exit code 1 and a usage error's
 * 2. The realms' name rules come from their worlds' confs, here a data root holding only empty confs, upstream's
 * defaults.
 */
class AccountsCliTest {

    @TempDir
    Path dir;
    private Path config;
    private String url;

    @BeforeEach
    void up() throws Exception {
        url = Pg.fresh();
        Path root = Files.createDirectories(dir.resolve("root"));
        Files.writeString(root.resolve("connections.conf"), "");
        Files.writeString(root.resolve("empty.conf"), "");
        config = dir.resolve("tools.properties");
        Files.writeString(config, String.join("\n", "database.url = " + url, "database.user = postgres", "database.pool = 2",
                "realms = radium, kimchi", "world.1.name = Authentic 1", "world.1.realm = radium", "world.1.data_root = root",
                "world.1.conf = empty.conf", "world.6.name = Cabbage 1", "world.6.realm = kimchi", "world.6.data_root = root",
                "world.6.conf = empty.conf", ""));
        Files.writeString(dir.resolve("pw"), "hunter22\n");
    }

    private record Ran(int code, String out, String err) {}

    /** The account's first login in the Radium realm, whose world's boot makes its character there. */
    private void firstLogin(String name) {
        Deployment d = Fixtures.pg(url, "accounts cli test", Endpoint.Mode.STEPPED);
        try {
            WorldNode node = d.register(1, "Authentic 1", Fixtures.RADIUM, false);
            try (PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1)) {
                CharacterRow row = store.claim(store.load(name).join().orElseThrow()).join().orElseThrow();
                store.release(row.id()).join();
            } finally {
                node.close();
            }
        } finally {
            d.close();
        }
    }

    private Ran run(String... args) throws Exception {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        ByteArrayOutputStream err = new ByteArrayOutputStream();
        String[] all = new String[args.length + 1];
        all[0] = config.toString();
        System.arraycopy(args, 0, all, 1, args.length);
        int code = AccountsCli.run(all, new PrintStream(out, true, StandardCharsets.UTF_8), new PrintStream(err, true, StandardCharsets.UTF_8));
        return new Ran(code, out.toString(StandardCharsets.UTF_8), err.toString(StandardCharsets.UTF_8));
    }

    @Test
    void each_command_says_what_it_did() throws Exception {
        String pw = dir.resolve("pw").toString();
        Ran made = run("create", "Bob", "--password-file", pw, "--ip", "10.0.0.1");
        assertEquals(0, made.code(), made.err());
        assertTrue(made.out().startsWith("made Bob (identity 1, user #1)"), made.out());
        assertEquals("Bob cannot be taken: Bob is taken\n", run("name", "Bob").out());
        assertEquals(1, run("name", "Bob").code());
        assertEquals("Fresh is free\n", run("name", "Fresh").out());

        Ran reserved = run("create", "Mod Bob", "--password-file", pw);
        assertEquals(1, reserved.code());
        assertEquals("refused: Mod Bob is not allowed\n", reserved.err());

        assertEquals("set Bob to group 3 (Moderator) from 10\n", run("group", "Bob", "moderator").out());
        assertEquals(2, run("group", "Bob", "radium", "3").code(), "a group names no realm");
        firstLogin("Bob");
        assertTrue(run("group", "Bob", "owner").err().startsWith("refused: no one is made an Owner without --owner"));
        assertEquals("set Bob to group 0 (Owner) from 3\n", run("group", "Bob", "0", "--owner").out());

        assertEquals("banned Bob in every realm for good\n", run("ban", "Bob", "-1").out());
        assertTrue(run("ban", "Bob", "30").out().startsWith("banned Bob in every realm until "));
        assertEquals(2, run("ban", "Bob", "30", "--realm", "kimchi").code(), "a ban names no realm");
        assertEquals(2, run("unban", "Bob", "--realm", "kimchi").code());
        assertEquals("lifted 1 ban of Bob\n", run("unban", "Bob").out());
        assertEquals("lifted 0 bans of Bob\n", run("unban", "Bob").out());
        assertEquals("muted Bob's global chat in every realm for good\n", run("mute", "Bob", "-1", "--global-chat").out());
        assertEquals("lifted the mute of Bob in every realm\n", run("mute", "Bob", "0").out());
        assertEquals(2, run("mute", "Bob", "5", "--realm", "radium").code(), "a mute names no realm");
        Files.writeString(dir.resolve("pw2"), "newpass1\n");
        assertEquals("set the game password of Bob's user, which every account of theirs logs in with\n",
                run("password", "Bob", "--password-file", dir.resolve("pw2").toString()).out());
        assertEquals("renamed Bob to Robert (change type 0, former name \"Bob\")\n", run("rename", "Bob", "Robert", "--reason", "asked").out());

        Ran look = run("lookup", "robert");
        assertEquals(0, look.code(), look.err());
        List<String> lines = look.out().lines().toList();
        assertEquals("Robert (identity 1, user #1), formerly Bob", lines.get(0));
        assertTrue(lines.get(1).endsWith(" from 10.0.0.1"), lines.get(1));
        assertEquals("  offline", lines.get(2));
        assertEquals("  group 0 (Owner)", lines.get(3));
        assertTrue(lines.get(4).startsWith("  radium: character 1, last login "), lines.get(4));
        assertTrue(look.out().contains("  was Bob until "), look.out());
        assertTrue(look.out().contains("(change type 0, by operator: asked)"), look.out());

        assertEquals(1, run("lookup", "Nobody").code());
        assertEquals(2, run("explode", "Bob").code());
        assertEquals(2, run("ban", "Bob").code());
        assertEquals(2, run("ban", "Bob", "soon").code());
        assertEquals(2, run("ban", "Bob", "5", "--color", "red").code());
    }

    /**
     * A name only an Admin gives is made or given by a rename only with --admin-only.
     * A deliberate deviation (design §2, D-admin-only-names).
     */
    @Test
    void tokens_are_minted_into_a_file_only_its_owner_reads() throws Exception {
        String pw = dir.resolve("pw").toString();
        assertEquals(0, run("create", "Bot One", "--password-file", pw).code());
        assertEquals(0, run("create", "Bot Two", "--password-file", pw).code());
        Path names = dir.resolve("names");
        Files.writeString(names, "Bot One\n# a comment\n\nbot two\n");
        Path out = dir.resolve("tokens.tsv");
        Ran minted = run("tokens", names.toString(), "--out", out.toString(), "--days", "7");
        assertEquals("minted 2 login tokens valid 7 days into " + out + "\n", minted.out());
        assertEquals("rw-------", java.nio.file.attribute.PosixFilePermissions.toString(Files.getPosixFilePermissions(out)));
        List<String> lines = Files.readAllLines(out);
        assertEquals(2, lines.size());
        assertTrue(lines.get(0).startsWith("Bot One\t") && lines.get(1).startsWith("bot two\t"), lines.toString());
        for (String line : lines) {
            assertTrue(fastrsc.server.login.SessionTokens.shaped(line.split("\t")[1]), "a login token's shape");
            assertTrue(!minted.out().contains(line.split("\t")[1]), "never printed");
        }
        assertEquals(2, Pg.one(url, "SELECT count(*) FROM session_tokens WHERE realm IS NULL AND website_session IS NULL"
                + " AND expires_ms - created_ms = 7 * 86400000"));
        Files.writeString(dir.resolve("nobody"), "Nobody\n");
        assertEquals(1, run("tokens", dir.resolve("nobody").toString(), "--out", out.toString()).code(), "no account Nobody: refused");
        assertEquals(2, Pg.one(url, "SELECT count(*) FROM session_tokens"), "and nothing minted");
        assertEquals(2, run("tokens", names.toString()).code(), "--out is needed");
    }

    /**
     * {@code UsersCli session}: an ordinary website session of the user, its cookie's value the one line on standard output
     * and nowhere else, an hour unless asked for longer, at most a day, shown as the operator's, its mint a staff row, and
     * ended when its time is up however it is used.
     */
    @Test
    void the_operator_mints_a_website_session_whose_cookie_is_printed_once() throws Exception {
        assertEquals(0, run("create", "Bob", "--password-file", dir.resolve("pw").toString()).code());
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        ByteArrayOutputStream err = new ByteArrayOutputStream();
        int code = UsersCli.run(new String[] {config.toString(), "session", "account:Bob"}, new PrintStream(out, true, StandardCharsets.UTF_8),
                new PrintStream(err, true, StandardCharsets.UTF_8));
        assertEquals(0, code, err.toString(StandardCharsets.UTF_8));
        List<String> lines = out.toString(StandardCharsets.UTF_8).lines().toList();
        assertEquals(1, lines.size(), "the cookie's value alone on standard output");
        String token = lines.getFirst();
        assertTrue(!err.toString(StandardCharsets.UTF_8).contains(token), "and never on standard error");
        try (Operator op = Operator.open(config, dir)) {
            Accounts.MapSession s = op.accounts().mapResolve(token, Accounts.MapPolicy.of(true));
            assertEquals("operator", s.via(), "the operator's on the Sessions card");
            assertEquals(List.of("Bob"), s.characters());
            long user = s.userId();
            assertEquals("operator", op.accounts().sessionsOf(user, Accounts.MapPolicy.of(true)).getFirst().via());
            long left = Pg.one(url, "SELECT operator_until_ms - created_ms FROM website_sessions");
            assertEquals(3_600_000L, left, "an hour unless asked for longer");
            assertEquals(1L, Pg.one(url, "SELECT count(*) FROM staff_actions WHERE action = 'operator_session' AND issuer = 'operator'"
                    + " AND user_id = " + user + " AND detail::text NOT LIKE '%" + token + "%'"), "the mint's staff row, without the token");
            Pg.exec(url, "UPDATE website_sessions SET operator_until_ms = created_ms + 1, expires_ms = " + Long.MAX_VALUE / 2);
            assertEquals(null, op.accounts().mapResolve(token, Accounts.MapPolicy.of(true)), "its time up, it ends however it is used");
        }
        ByteArrayOutputStream none = new ByteArrayOutputStream();
        assertEquals(1, UsersCli.run(new String[] {config.toString(), "session", "account:Bob", "--hours", "25"},
                new PrintStream(none, true, StandardCharsets.UTF_8), new PrintStream(err, true, StandardCharsets.UTF_8)), "a day at most");
        assertEquals("", none.toString(StandardCharsets.UTF_8));
        assertEquals(0, UsersCli.run(new String[] {config.toString(), "session", "account:Bob", "--hours", "24"},
                new PrintStream(none, true, StandardCharsets.UTF_8), new PrintStream(err, true, StandardCharsets.UTF_8)));
        assertEquals(86_400_000L, Pg.one(url, "SELECT max(operator_until_ms - created_ms) FROM website_sessions"));
    }

    /**
     * {@code UsersCli give --last} and {@code delete-user}: an account moved from a signed-in user to another, the user it
     * left deleted, each user named by handle, account or id.
     */
    @Test
    void the_operator_moves_a_last_account_and_deletes_the_user_it_left() throws Exception {
        String pw = dir.resolve("pw").toString();
        assertEquals(0, run("create", "Beep", "--password-file", pw).code());
        assertEquals(0, run("create", "Mine", "--password-file", pw).code());
        long old = Pg.one(url, "SELECT user_id FROM accounts WHERE username = 'Beep'");
        assertEquals(0, users("link", "account:Beep", "discord", "1001").code());
        String mine = "handle:" + Pg.text(url, "SELECT u.handle FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.username = 'Mine'");
        assertEquals(1, users("give", "Beep", mine).code(), "a signed-in user keeps their last account");
        assertEquals(1, users("delete-user", "#" + old).code(), "a user owning an account is refused");
        Ran gave = users("give", "Beep", mine, "--last");
        assertEquals(0, gave.code(), gave.err());
        Ran deleted = users("delete-user", "#" + old);
        assertEquals(0, deleted.code(), deleted.err());
        assertEquals(0L, Pg.one(url, "SELECT count(*) FROM users WHERE id = " + old));
        assertEquals(0L, Pg.one(url, "SELECT count(*) FROM user_logins WHERE user_id = " + old));
        assertEquals(1L, Pg.one(url, "SELECT count(*) FROM staff_actions WHERE action = 'user_deleted' AND issuer = 'operator' AND user_id = " + old));
        assertEquals(1, users("delete-user", "#" + old).code(), "no such user");
    }

    private Ran users(String... args) throws Exception {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        ByteArrayOutputStream err = new ByteArrayOutputStream();
        String[] all = new String[args.length + 1];
        all[0] = config.toString();
        System.arraycopy(args, 0, all, 1, args.length);
        int code = UsersCli.run(all, new PrintStream(out, true, StandardCharsets.UTF_8), new PrintStream(err, true, StandardCharsets.UTF_8));
        return new Ran(code, out.toString(StandardCharsets.UTF_8), err.toString(StandardCharsets.UTF_8));
    }

    @Test
    void a_name_only_an_admin_gives_takes_admin_only() throws Exception {
        String pw = dir.resolve("pw").toString();
        String why = " is given only by an Admin or the operator: --admin-only (adminOnly in the admin API)\n";
        Ran refused = run("create", "SHAR", "--password-file", pw);
        assertEquals(1, refused.code());
        assertEquals("refused: SHAR" + why, refused.err());
        assertEquals("Shar cannot be taken: Shar" + why, run("name", "Shar").out());
        Ran made = run("create", "Shar", "--password-file", pw, "--admin-only");
        assertEquals(0, made.code(), made.err());
        assertTrue(made.out().startsWith("made Shar (identity 1, user #1)"), made.out());

        assertEquals(0, run("create", "Bob", "--password-file", pw).code());
        assertEquals(0, run("rename", "Shar", "Old Shar").code());
        Ran rename = run("rename", "Bob", "shar");
        assertEquals(1, rename.code());
        assertEquals("refused: shar" + why, rename.err());
    }
}
