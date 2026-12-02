package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.Optional;
import java.util.TreeMap;
import java.util.concurrent.Callable;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The security settings on a live world, through its packets: a password change (refused for a wrong current password
 * and a short new one, then made), recovery questions set and stored, a change of them submitted, refused while
 * pending, cancelled (PasswordChangeRequest.java:69-113, RecoveryChangeRequest.java:69-158,
 * SecuritySettingsHandler.java:43-104), each change made leaving its security change row and each one refused none, a
 * password change's row without the hashes upstream's holds (PasswordChangeRequest.java:105-106), a
 * deliberate deviation (design §2, U113); then, logged out, no password recovered, a
 * deliberate deviation (design §2, D-no-recovery): the
 * custom client's questions asked for (4) answered as for an account without them, a short name's too, and its recovery
 * attempt (8) with the right answers answered as a failed one, the password unchanged; an authentic client's (the branch
 * every connection not marked custom takes, LoginPacketHandler.java:746-951) the same, with the bytes its branch writes
 * before; and the
 * contact details, the account bans, the legacy salt and an IP mute at a login (SecuritySettingsHandler.java:75-84,
 * :105-172; LoginRequest.java:150-156, :254-268). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class SecurityLaneTest {

    private static final String NAME = "securetest";
    private static final String PASSWORD = "password1";

    @Test
    void a_password_changes_recovery_is_set_and_recovers_nothing(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("security");
        String hash = BCrypt.hashpw(PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            var store = offline.store();
            store.create(new NewCharacter(NAME, hash, "127.0.0.1", "127.0.0.1", 10, 120, 648, 0, 1, skills.minLevels().clone(),
                    skills.newXp())).join();
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database), "server_port", "0",
                "server_name", "security", "session_id_sender_timer", "0"));
        // The lane's answers in turn, each change asked as the last is answered: no interval between them (D-change-password-rate).
        overrides.put("security_change_interval_seconds", "0");
        RsaKeys keys = RsaKeys.load(dataRoot);
        GameServer server = GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, overrides, dir.resolve("logs"));
        try {
            server.startLiveTicks();
            Received in;
            try (Socket s = new Socket("127.0.0.1", server.port())) {
                s.setSoTimeout(15_000);
                new DataInputStream(s.getInputStream()).readFully(new byte[4]);
                s.getOutputStream().write(LoginLimitsTest.loginFrame(NAME, PASSWORD, keys));
                assertEquals(0x40, s.getInputStream().read() & 0x40);
                in = new Received(s.getInputStream());
                Player p = until(server, () -> server.online(NAME));

                send(s, 25, "wrong\nnewpass1\n");
                in.await("No changes made, your current password did not match");
                send(s, 25, PASSWORD + "\nabc\n");
                in.await("No changes made, your new password must be 4-20 characters.");
                send(s, 25, PASSWORD + "\nnewpass1\n");
                in.await("Your password was successfully changed!");
                assertTrue(BCrypt.checkpw("newpass1", server.storeForTest().loginData(NAME).join().orElseThrow().password()));
                // The two refused changes left no row; the one made left its own.
                assertEquals(java.util.List.of("pass_change|127.0.0.1|Password changed"), changes(server));

                send(s, 208, answers("x"));
                assertFalse(on(server, () -> p.changingRecovery), "SET_RECOVERY without the screen is refused");
                until(server, () -> server.world().gameTime() - p.currentLogin > 2000 ? Boolean.TRUE : null);
                send(s, 197, "");
                until(server, () -> p.changingRecovery ? Boolean.TRUE : null);
                send(s, 208, answers("first"));
                in.await("Recovery questions set successfully!");
                CharacterStore.Recovery set = server.storeForTest().recovery(NAME, false).join().orElseThrow();
                assertEquals("Question 1", set.questions().getFirst());
                assertTrue(BCrypt.checkpw("first_answer_1", set.answers().getFirst()), set.answers().getFirst());
                String added = "recovery_change|127.0.0.1|Added questions/answers {" + NAME + "}";
                assertEquals(java.util.List.of("pass_change|127.0.0.1|Password changed", added), changes(server));

                send(s, 197, "");
                until(server, () -> p.changingRecovery ? Boolean.TRUE : null);
                send(s, 208, answers("second"));
                in.await("Your request to change recovery has been submitted");
                send(s, 197, "");
                in.await("You have pending recovery questions to get applied");
                send(s, 196, "");
                in.await("You no longer have pending recovery question changes.");
                assertEquals(Optional.empty(), server.storeForTest().recovery(NAME, true).join());
                // A second password change keeps the first new one as the previous.
                send(s, 25, "newpass1\nnewpass2\n");
                in.await("Your password was successfully changed!", 2);
                assertTrue(BCrypt.checkpw("newpass1", server.storeForTest().recovery(NAME, false).join().orElseThrow().previous()));
                // The change submitted, its cancel and the second password change; the refused pending screen none.
                assertEquals(java.util.List.of("pass_change|127.0.0.1|Password changed", added, added,
                        "recovery_change|127.0.0.1|Player canceled pending request", "pass_change|127.0.0.1|Password changed"),
                        changes(server));
                noSecretIn(database, PASSWORD, "newpass1", "newpass2", "first answer", "first_answer", "second answer",
                        "second_answer", "$2");

                send(s, 102, "");
                until(server, () -> server.online(NAME) == null ? Boolean.TRUE : null);
            }

            // The custom client: the questions asked for, answered as for an account with none (LoginPacketHandler.java:836-838).
            try (Socket s = new Socket("127.0.0.1", server.port())) {
                s.setSoTimeout(15_000);
                new DataInputStream(s.getInputStream()).readFully(new byte[4]);
                send(s, 4, NAME + "\n");
                assertArrayEquals(new byte[] {0}, s.getInputStream().readAllBytes(), "no questions are sent");
            }
            // A name under 8 characters, which upstream's pre-login gate never lets through (RSCConnectionHandler.java:105),
            // is answered as well: a deliberate deviation (design §2, U64).
            try (Socket s = new Socket("127.0.0.1", server.port())) {
                s.setSoTimeout(15_000);
                new DataInputStream(s.getInputStream()).readFully(new byte[4]);
                send(s, 4, "short\n");
                assertArrayEquals(new byte[] {0}, s.getInputStream().readAllBytes(), "a short name is answered");
            }
            // Its recovery attempt with the questions' answers and a previous password, answered 0 (RecoveryAttemptRequest.java:122-131).
            try (Socket s = new Socket("127.0.0.1", server.port())) {
                s.setSoTimeout(15_000);
                new DataInputStream(s.getInputStream()).readFully(new byte[4]);
                StringBuilder b = new StringBuilder(NAME + "\nnewpass1\nrecovered1\n");
                ByteArrayOutputStream payload = new ByteArrayOutputStream();
                payload.writeBytes(b.toString().getBytes(StandardCharsets.ISO_8859_1));
                payload.writeBytes(new byte[8]);
                for (int i = 1; i <= 5; i++) {
                    payload.writeBytes(("first answer " + i + "\n").getBytes(StandardCharsets.ISO_8859_1));
                }
                s.getOutputStream().write(LoginLimitsTest.frame(8, payload.toByteArray()));
                assertArrayEquals(new byte[] {0}, s.getInputStream().readAllBytes(), "five answers and the previous password: not recovered");
            }
            // An authentic client's questions asked for: the name's hash, a short 0, then the unsuccessful 0 (:776, :797-799).
            try (Socket s = new Socket("127.0.0.1", server.port())) {
                s.setSoTimeout(15_000);
                new DataInputStream(s.getInputStream()).readFully(new byte[4]);
                s.getOutputStream().write(authentic(4, java.nio.ByteBuffer.allocate(8).putLong(fastrsc.server.login.Logins.usernameToHash(NAME))
                        .array()));
                assertArrayEquals(new byte[] {0, 0, 0}, s.getInputStream().readAllBytes());
            }
            // Its recovery attempt, six password blocks and five answers of RSA blocks: a 0, then the unsuccessful 0 (:941, :946).
            try (Socket s = new Socket("127.0.0.1", server.port())) {
                s.setSoTimeout(15_000);
                new DataInputStream(s.getInputStream()).readFully(new byte[4]);
                s.getOutputStream().write(authentic(8, authenticRecovery(5)));
                assertArrayEquals(new byte[] {0, 0}, s.getInputStream().readAllBytes());
            }
            // One whose blocks run past the packet: upstream's read throws, and the connection closes unanswered.
            try (Socket s = new Socket("127.0.0.1", server.port())) {
                s.setSoTimeout(15_000);
                new DataInputStream(s.getInputStream()).readFully(new byte[4]);
                byte[] whole = authenticRecovery(5);
                s.getOutputStream().write(authentic(8, java.util.Arrays.copyOf(whole, whole.length - 3)));
                assertArrayEquals(new byte[0], s.getInputStream().readAllBytes());
            }
            for (String[] attempt : new String[][] {{"recovered1", "not recovered"}, {"newpass2", "the password as it was"}}) {
                try (Socket s = new Socket("127.0.0.1", server.port())) {
                    s.setSoTimeout(15_000);
                    new DataInputStream(s.getInputStream()).readFully(new byte[4]);
                    s.getOutputStream().write(LoginLimitsTest.loginFrame(NAME, attempt[0], keys));
                    int answer = s.getInputStream().read();
                    if (attempt[0].equals("recovered1")) {
                        assertEquals(3, answer, attempt[1]);
                    } else {
                        assertEquals(0x40, answer & 0x40, attempt[1]);
                    }
                }
            }
            assertTrue(BCrypt.checkpw("newpass2", server.storeForTest().loginData(NAME).join().orElseThrow().password()));
            // The recovery attempts, which change nothing, left no row (RecoveryAttemptRequest.java:150-152 writes one
            // for a password it sets).
            assertEquals(5, changes(server).size());
        } finally {
            server.close();
        }
    }

    @Test
    void contact_details_bans_a_legacy_salt_and_an_ip_mute(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        // The data root's files, linked into one of the test's own, so its ipmutes.txt is the test's.
        Path dataRoot = dir.resolve("root");
        Files.createDirectories(dataRoot);
        try (var entries = Files.list(Path.of(root))) {
            for (Path e : entries.toList()) {
                String name = e.getFileName().toString();
                if (!name.equals("ipbans.txt") && !name.equals("ipmutes.txt")) {
                    Files.createSymbolicLink(dataRoot.resolve(name), e.toAbsolutePath());
                }
            }
        }
        Files.writeString(dataRoot.resolve("ipmutes.txt"), "10.9.8.7\n");
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("security");
        String hash = BCrypt.hashpw(PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            var store = offline.store();
            for (String name : new String[] {NAME, "banned1", "banned2", "salted1", "salted2"}) {
                store.create(new NewCharacter(name, hash, "127.0.0.1", "10.9.8.7", 10, 120, 648, 0, 1, skills.minLevels().clone(),
                        skills.newXp())).join();
            }
            store.ban("banned1", -1).join();
            store.ban("banned2", System.currentTimeMillis() + 86_400_000L).join();
        }
        String compat = LEGACY_COMPAT;
        try (var c = java.sql.DriverManager.getConnection(database.url(), database.user(), "");
                var p = c.prepareStatement("UPDATE users SET password_salt = 'pepper', password = ?"
                        + " WHERE id = (SELECT user_id FROM accounts WHERE username = ?)")) {
            // One account stored as the salted text itself (from before bcrypt), one as bcrypt over it.
            p.setString(1, compat);
            p.setString(2, "salted1");
            p.executeUpdate();
            p.setString(1, BCrypt.hashpw(compat, BCrypt.gensalt(10, Streams.seeded(2).stream("bcrypt-salt", 0))));
            p.setString(2, "salted2");
            p.executeUpdate();
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database), "server_port", "0",
                "server_name", "security", "session_id_sender_timer", "0"));
        RsaKeys keys = RsaKeys.load(dataRoot);
        GameServer server = GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, overrides, dir.resolve("logs"));
        try {
            server.startLiveTicks();
            assertEquals(12, login(server, keys, "banned1", PASSWORD), "banned for good");
            assertEquals(11, login(server, keys, "banned2", PASSWORD), "banned for a day");
            assertEquals(3, login(server, keys, "salted1", "wrongpass"));
            for (String salted : new String[] {"salted1", "salted2"}) {
                try (Socket s = new Socket("127.0.0.1", server.port())) {
                    s.setSoTimeout(15_000);
                    new DataInputStream(s.getInputStream()).readFully(new byte[4]);
                    s.getOutputStream().write(LoginLimitsTest.loginFrame(salted, PASSWORD, keys));
                    assertEquals(0x40, s.getInputStream().read() & 0x40, salted + " logs in under its salt");
                    until(server, () -> server.online(salted));
                    // A logout within three seconds of the login is refused (Player.java:831-834): asked again each second.
                    long deadline = System.nanoTime() + 15_000_000_000L;
                    while (on(server, () -> server.online(salted)) != null && System.nanoTime() < deadline) {
                        send(s, 102, "");
                        Thread.sleep(1000);
                    }
                    assertEquals(null, on(server, () -> server.online(salted)));
                }
            }
            try (Socket s = new Socket("127.0.0.1", server.port())) {
                s.setSoTimeout(15_000);
                new DataInputStream(s.getInputStream()).readFully(new byte[4]);
                s.getOutputStream().write(LoginLimitsTest.loginFrame(NAME, PASSWORD, keys));
                assertEquals(0x40, s.getInputStream().read() & 0x40);
                Received in = new Received(s.getInputStream());
                Player p = until(server, () -> server.online(NAME));
                // The last IP is muted for good: the login takes that mute.
                assertEquals(-1L, until(server, () -> p.cache.get("mute_expires")));
                assertEquals(-1L, on(server, () -> p.cache.get("global_mute")));

                send(s, 253, "Full Name\nAB1\nCountry\nme@example.com\n");
                assertFalse(on(server, () -> p.changingDetails), "SET_DETAILS without the screen is refused");
                send(s, 247, "");
                until(server, () -> p.changingDetails ? Boolean.TRUE : null);
                send(s, 253, "Full Name\nAB1\nCountry\nnot an email\n");
                in.await("Could not set details, invalid email!");
                send(s, 247, "");
                until(server, () -> p.changingDetails ? Boolean.TRUE : null);
                send(s, 253, "  Full Name  \nAB1 2CD 3EF 4GH\nCountry\n me@example.com \n");
                in.await("Your contact details were successfully set!");
                CharacterStore.ContactDetails set = server.storeForTest().contactDetails(NAME).join().orElseThrow();
                assertEquals(java.util.List.of("Full Name", "AB1 2CD 3E", "Country", "me@example.com", "127.0.0.1"),
                        java.util.List.of(set.fullName(), set.zipCode(), set.country(), set.email(), set.ip()));
                send(s, 247, "");
                in.await("You have modified your details within 24 hours");

                server.storeForTest().putContactDetails(NAME, new CharacterStore.ContactDetails(set.fullName(), set.zipCode(),
                        set.country(), set.email(), set.dateModified() - 86_400, set.ip()), false).join();
                send(s, 247, "");
                until(server, () -> p.changingDetails ? Boolean.TRUE : null);
                send(s, 253, "x\n\nNew Land\nyou@example.org\n");
                in.await("Your contact details were successfully updated!");
                CharacterStore.ContactDetails updated = server.storeForTest().contactDetails(NAME).join().orElseThrow();
                assertEquals(java.util.List.of("Full Name", "AB1 2CD 3E", "New Land", "you@example.org"),
                        java.util.List.of(updated.fullName(), updated.zipCode(), updated.country(), updated.email()));
                // The details set and updated, a row each with upstream's empty message (SecuritySettingsHandler.java:169);
                // the invalid email none.
                assertEquals(java.util.List.of("contact_change|127.0.0.1|", "contact_change|127.0.0.1|"), changes(server));
                send(s, 102, "");
                until(server, () -> server.online(NAME) == null ? Boolean.TRUE : null);
            }
        } finally {
            server.close();
        }
    }

    /** The account's security change rows, oldest first: each one's event, IP and message, its time a game second. */
    private static java.util.List<String> changes(GameServer server) {
        java.util.List<String> out = new java.util.ArrayList<>();
        for (CharacterStore.SecurityChange c : server.storeForTest().securityChanges(NAME).join()) {
            assertTrue(c.timeSec() > 0, "a time: " + c);
            out.add(c.event() + "|" + c.ip() + "|" + c.message());
        }
        return out;
    }

    /** No column of any security change row holds one of {@code secrets}: a password, an answer, a bcrypt hash's head. */
    private static void noSecretIn(Database.Config database, String... secrets) throws Exception {
        try (var c = java.sql.DriverManager.getConnection(database.url(), database.user(), "");
                var rs = c.createStatement().executeQuery("SELECT * FROM security_events")) {
            int rows = 0;
            while (rs.next()) {
                rows++;
                for (int k = 1; k <= rs.getMetaData().getColumnCount(); k++) {
                    String value = String.valueOf(rs.getString(k));
                    for (String secret : secrets) {
                        assertFalse(value.contains(secret), rs.getMetaData().getColumnName(k) + ": " + value);
                    }
                }
            }
            assertEquals(5, rows);
        }
    }

    /** sha512("pepper" + md5("password1")), lower-case hex, as Python's hashlib makes it. */
    static final String LEGACY_COMPAT = "793dcf7b062cca88d9c4c9faacb72343d6204eb1bb7a326001b7c62ee56df07bb213aa954e3ab16f7b5199ce580b08656d6436b13bc5acd58d630c7d90d817df";

    /** A login's answer. */
    private static int login(GameServer server, RsaKeys keys, String name, String password) throws IOException {
        try (Socket s = new Socket("127.0.0.1", server.port())) {
            s.setSoTimeout(15_000);
            new DataInputStream(s.getInputStream()).readFully(new byte[4]);
            s.getOutputStream().write(LoginLimitsTest.loginFrame(name, password, keys));
            return s.getInputStream().read();
        }
    }

    /** SET_RECOVERY's payload: five questions, each with its answer, as lines. */
    private static String answers(String prefix) {
        StringBuilder b = new StringBuilder();
        for (int i = 1; i <= 5; i++) {
            b.append("Question ").append(i).append('\n').append(prefix).append(" answer ").append(i).append('\n');
        }
        return b.toString();
    }

    /**
     * An authentic client's frame before its login (RSCProtocolDecoder.java:38-146): a length below 160 in one byte, the
     * payload's last byte before the opcode; past it two bytes, the payload after the opcode.
     */
    private static byte[] authentic(int opcode, byte[] payload) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        int length = payload.length + 1;
        if (length >= 160) {
            out.write(length / 256 + 160);
            out.write(length & 0xFF);
            out.write(opcode);
            out.writeBytes(payload);
        } else {
            out.write(length);
            out.write(payload[payload.length - 1]);
            out.write(opcode);
            out.write(payload, 0, payload.length - 1);
        }
        return out.toByteArray();
    }

    /**
     * A 177 client's RECOVERY_ATTEMPT (mudclient177-deob mudclient.java:2594-2616): the name's hash, the random.dat int,
     * the two passwords in six blocks, then five answers of {@code answer} characters, each a length and its blocks; every
     * block a length byte and fifteen bytes, which no key here decrypts.
     */
    private static byte[] authenticRecovery(int answer) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.writeBytes(java.nio.ByteBuffer.allocate(12).putLong(fastrsc.server.login.Logins.usernameToHash(NAME)).putInt(7).array());
        for (int i = 0; i < 6; i++) {
            out.write(15);
            out.writeBytes(new byte[15]);
        }
        for (int i = 0; i < 5; i++) {
            out.write(answer);
            for (int j = 0; j < (answer + 6) / 7; j++) {
                out.write(15);
                out.writeBytes(new byte[15]);
            }
        }
        return out.toByteArray();
    }

    private static void send(Socket s, int opcode, String payload) throws IOException {
        s.getOutputStream().write(LoginLimitsTest.frame(opcode, payload.getBytes(StandardCharsets.ISO_8859_1)));
        s.getOutputStream().flush();
    }

    private static <T> T on(GameServer server, Callable<T> work) throws Exception {
        return server.call(work, 10_000);
    }

    private static <T> T until(GameServer server, Callable<T> probe) throws Exception {
        long deadline = System.nanoTime() + 15_000_000_000L;
        while (System.nanoTime() < deadline) {
            T t = on(server, probe);
            if (t != null) {
                return t;
            }
            Thread.sleep(20);
        }
        throw new AssertionError("never happened");
    }

    /** What the server sent the player, read in the background, searched for a line's text. */
    private static final class Received {
        private final ByteArrayOutputStream bytes = new ByteArrayOutputStream();

        Received(InputStream in) {
            Thread.ofVirtual().start(() -> {
                byte[] buf = new byte[4096];
                try {
                    for (int n; (n = in.read(buf)) >= 0; ) {
                        synchronized (bytes) {
                            bytes.write(buf, 0, n);
                        }
                    }
                } catch (IOException e) {
                    // closed
                }
            });
        }

        void await(String text) throws InterruptedException {
            await(text, 1);
        }

        void await(String text, int times) throws InterruptedException {
            long deadline = System.nanoTime() + 15_000_000_000L;
            while (System.nanoTime() < deadline) {
                String all;
                synchronized (bytes) {
                    all = bytes.toString(StandardCharsets.ISO_8859_1);
                }
                int count = 0;
                for (int at = all.indexOf(text); at >= 0; at = all.indexOf(text, at + 1)) {
                    count++;
                }
                if (count >= times) {
                    return;
                }
                Thread.sleep(20);
            }
            throw new AssertionError("never sent: " + text);
        }
    }
}
