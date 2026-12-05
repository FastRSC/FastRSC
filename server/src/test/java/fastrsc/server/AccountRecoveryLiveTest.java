package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.BCrypt;
import fastrsc.server.login.Logins;
import fastrsc.server.login.Passwords;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.persist.CharacterStore;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.math.BigInteger;
import java.net.InetAddress;
import java.net.Socket;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Random;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Account recovery with {@code account_recovery} on, its default, on a live world over sockets: upstream's recovery
 * questions, contact details, security change rows and password recovery, the custom client's and an authentic one's
 * (SecuritySettingsHandler.java:26-174, RecoveryChangeRequest.java:69-158, PasswordChangeRequest.java:69-113,
 * LoginPacketHandler.java:746-966, RecoveryAttemptRequest.java:90-174), and the fixes to upstream's recovery path.
 * {@link SecurityLaneTest} has it off. Needs {@code -Dfastrsc.dataRoot}.
 */
class AccountRecoveryLiveTest {

    private static final String NAME = "keeper";
    private static final String OLD = "oldpass1";
    private static final List<String> QUESTIONS = List.of("Pet", "Town", "Colour", "Food", "Team");
    private static final List<String> ANSWERS = List.of("rex", "leeds", "blue", "pie", "reds");
    /** Upstream's recovery needs any four right of the old password and the five answers. */
    private static final List<String> THREE_RIGHT = List.of("rex", "leeds", "blue", "x", "y");

    /** No interval between the security changes asked (D-change-password-rate) or the screens (D-security-screen-rate). */
    private static final Map<String, String> NO_INTERVAL = Map.of("security_change_interval_seconds", "0");

    /**
     * In game: questions set, a second set submitted as a pending change, a third refused while it is pending, the change
     * cancelled and the screen open again; contact details set, refused within 24 hours, and a day on updated with the
     * fields left short taken from the row; a password change keeping the password before with the questions; and a
     * security change row for each, with no hash or answer in any, where upstream's password change row holds both hashes
     * (PasswordChangeRequest.java:105-106): a deliberate deviation (design §2, U113).
     */
    @Test
    void questions_a_pending_change_its_cancel_contact_details_and_a_password_change(@TempDir Path dir) throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", NO_INTERVAL, new LiveWorld.Character(NAME, 10, 120, 648));
                LiveWorld.Client c = live.logIn(NAME)) {
            LiveWorld.waitFor(() -> live.call(() -> live.server.world().gameTime()) - live.of(NAME, p -> p.currentLogin) > 2000,
                    "two seconds of the session");
            recoveryScreen(live, c);
            c.send(208, answers("first").getBytes(StandardCharsets.ISO_8859_1));
            await(c, "Recovery questions set successfully!", 1);
            recoveryScreen(live, c);
            c.send(208, answers("second").getBytes(StandardCharsets.ISO_8859_1));
            await(c, "Your request to change recovery has been submitted", 1);
            assertTrue(live.one("SELECT count(*) FROM account_recovery WHERE pending") == 1);
            c.send(197);
            await(c, "You have pending recovery questions to get applied", 1);
            assertEquals(Boolean.FALSE, live.of(NAME, p -> p.changingRecovery));
            c.send(196);
            await(c, "You no longer have pending recovery question changes.", 1);
            assertEquals(0, live.one("SELECT count(*) FROM account_recovery WHERE pending"));
            recoveryScreen(live, c);

            c.send(247);
            LiveWorld.waitFor(() -> live.of(NAME, p -> p.changingDetails), "the details screen");
            c.send(253, "  Full Name  \nAB1 2CD 3EF 4GH\nCountry\n me@example.com \n".getBytes(StandardCharsets.ISO_8859_1));
            await(c, "Your contact details were successfully set!", 1);
            c.send(247);
            await(c, "You have modified your details within 24 hours", 1);
            live.exec("UPDATE account_contact_details SET modified_ws = modified_ws - 2 * 86400");
            c.send(247);
            LiveWorld.waitFor(() -> live.of(NAME, p -> p.changingDetails), "the details screen a day on");
            c.send(253, "x\n\nNew Land\nyou@example.org\n".getBytes(StandardCharsets.ISO_8859_1));
            await(c, "Your contact details were successfully updated!", 1);
            assertEquals("Full Name|AB1 2CD 3E|New Land|you@example.org", text(live, "SELECT full_name || '|' || zip_code || '|'"
                    + " || country || '|' || email FROM account_contact_details"));

            String before = live.server.storeForTest().loginData(NAME).join().orElseThrow().password();
            c.send(25, (LiveLoadTest.PASSWORD + "\nnewpass1\n").getBytes(StandardCharsets.ISO_8859_1));
            await(c, "Your password was successfully changed!", 1);
            assertEquals(before, text(live, "SELECT previous_pass FROM account_recovery WHERE NOT pending"));
            assertEquals("", text(live, "SELECT earlier_pass FROM account_recovery WHERE NOT pending"));

            LiveWorld.waitFor(() -> live.one("SELECT count(*) FROM account_security_changes") == 6, "six security change rows");
            assertEquals("recovery_change:Added questions/answers {keeper}|recovery_change:Added questions/answers {keeper}"
                    + "|recovery_change:Player canceled pending request|contact_change:|contact_change:|pass_change:Password changed",
                    text(live, "SELECT string_agg(event || ':' || message, '|' ORDER BY id) FROM account_security_changes"));
            for (String secret : List.of("first answer", "second answer", "newpass1", LiveLoadTest.PASSWORD, "$2")) {
                assertEquals(0, live.one("SELECT count(*) FROM account_security_changes WHERE strpos(message, '" + secret + "') > 0"),
                        secret);
            }
            String hashed = text(live, "SELECT answers[1] FROM account_recovery WHERE NOT pending");
            assertTrue(BCrypt.checkpw("first_answer_1", hashed), "the answers kept hashed, as the custom client's parse leaves them");
        }
    }

    /**
     * The custom client: its forgotten password answered with the questions; a recovery attempt with three right answered
     * 0; one with four right and a new password too short answered 0; one with the old password and three right answered
     * 1, the password set, the attempts and a row kept, and the new password logging in. The forgotten password's name is
     * under eight characters, a frame the pre-login gate lets through only for a custom client (RSCConnectionHandler.java:105):
     * a deliberate deviation (design §2, U64).
     */
    @Test
    void a_custom_client_recovers_a_password(@TempDir Path dir) throws Exception {
        try (LiveWorld live = withQuestions(dir)) {
            try (Socket s = live.connect()) {
                s.getOutputStream().write(LoginLimitsTest.frame(4, (NAME + "\n").getBytes(StandardCharsets.ISO_8859_1)));
                ByteArrayOutputStream expected = new ByteArrayOutputStream();
                expected.write(1);
                for (String q : QUESTIONS) {
                    expected.write(q.length() + 1);
                    expected.writeBytes(q.getBytes(StandardCharsets.ISO_8859_1));
                    expected.write(10);
                }
                assertArrayEquals(expected.toByteArray(), s.getInputStream().readAllBytes());
            }
            try (Socket s = live.connect()) {
                s.getOutputStream().write(LoginLimitsTest.frame(4, "nobody\n".getBytes(StandardCharsets.ISO_8859_1)));
                assertArrayEquals(new byte[] {0}, s.getInputStream().readAllBytes(), "no account");
            }
            assertEquals(0, customAttempt(live, "127.0.0.1", "wrongold", "recovered1", THREE_RIGHT));
            assertEquals(0, customAttempt(live, "127.0.0.1", OLD, "abc", ANSWERS), "a new password under four characters");
            assertEquals(1, customAttempt(live, "127.0.0.1", OLD, "recovered1", THREE_RIGHT));
            assertTrue(Passwords.check("recovered1", "", live.server.storeForTest().loginData(NAME).join().orElseThrow().password()));
            assertEquals(3, live.one("SELECT count(*) FROM account_recovery_attempts"));
            LiveWorld.waitFor(() -> live.one("SELECT count(*) FROM account_security_changes") == 1, "the recovery's row");
            assertEquals("pass_change:(@Recovery) Password changed", text(live, "SELECT event || ':' || message FROM account_security_changes"));
            assertEquals(0x40, login(live, "127.0.0.1", "recovered1") & 0x40);
        }
    }

    /**
     * An authentic client (the branch every connection not marked custom takes, LoginPacketHandler.java:746-951): its
     * forgotten password answered with the short 0, the 1 and the questions; a recovery attempt of RSA blocks with three
     * right answered 0 then 0, one with four right 0 then 1. One with an answer longer than a client sends is closed
     * unanswered, where upstream decrypts its every block: a deliberate deviation (design §2, D-login-read-rate).
     */
    @Test
    void an_authentic_client_recovers_a_password(@TempDir Path dir) throws Exception {
        RsaKeys keys = RsaKeys.load(TestWorld.dataRoot());
        try (LiveWorld live = withQuestions(dir)) {
            try (Socket s = live.connect()) {
                s.getOutputStream().write(authentic(4, ByteBuffer.allocate(8).putLong(Logins.usernameToHash(NAME)).array()));
                ByteArrayOutputStream expected = new ByteArrayOutputStream();
                expected.writeBytes(new byte[] {0, 0, 1});
                for (String q : QUESTIONS) {
                    expected.write(q.length());
                    expected.writeBytes(q.getBytes(StandardCharsets.ISO_8859_1));
                }
                assertArrayEquals(expected.toByteArray(), s.getInputStream().readAllBytes());
            }
            assertArrayEquals(new byte[] {0, 0}, authenticAttempt(live, keys, "wrongold", "recovered2", THREE_RIGHT, 0));
            assertTrue(Passwords.check(LiveLoadTest.PASSWORD, "", live.server.storeForTest().loginData(NAME).join().orElseThrow().password()));
            assertArrayEquals(new byte[0], authenticAttempt(live, keys, OLD, "recovered2", THREE_RIGHT, 51), "an answer of 51");
            assertArrayEquals(new byte[] {0, 1}, authenticAttempt(live, keys, OLD, "recovered2", THREE_RIGHT, 0));
            assertTrue(Passwords.check("recovered2", "", live.server.storeForTest().loginData(NAME).join().orElseThrow().password()));
            assertEquals(2, live.one("SELECT count(*) FROM account_recovery_attempts"));
        }
    }

    /**
     * An online account's password is not recovered, the right answers and old password answered 0, where upstream asks
     * the world list for the slot numbered as the account's id and recovers it under the player: a
     * deliberate deviation (design §2, U153).
     */
    @Test
    void an_online_accounts_password_is_not_recovered(@TempDir Path dir) throws Exception {
        try (LiveWorld live = withQuestions(dir); LiveWorld.Client c = live.logIn(NAME)) {
            assertFalse(c.closed());
            assertEquals(0, customAttempt(live, "127.0.0.1", OLD, "recovered3", ANSWERS));
            assertTrue(Passwords.check(LiveLoadTest.PASSWORD, "", live.server.storeForTest().loginData(NAME).join().orElseThrow().password()));
            assertEquals(0, live.one("SELECT count(*) FROM account_recovery_attempts"));
            LiveWorld.waitFor(() -> live.log().contains("Recovery attempt for keeper aborted due to player logged in."), "the log line");
        }
    }

    /**
     * A recovery attempt for a name no account has is answered as one without questions and the world goes on, where
     * upstream's read of its login data throws (RecoveryAttemptRequest.java:102-103): a
     * deliberate deviation (design §2, U151). And a host's attempts count as its password guesses: past
     * {@code max_password_guesses_per_five_minutes} the right answers are refused, and so are its logins, where upstream
     * counts each under the connection's "/host:port" and never holds an attempt to them: a
     * deliberate deviation (design §2, U252).
     */
    @Test
    void an_unknown_name_is_answered_and_a_hosts_guesses_hold_its_attempts(@TempDir Path dir) throws Exception {
        try (LiveWorld live = withQuestions(dir)) {
            assertEquals(0, customAttempt(live, "127.0.0.1", OLD, "recovered4", ANSWERS, "nobody"));
            LiveWorld.waitFor(() -> live.log().contains("Recovery attempt for nobody aborted due to not having recovery."), "the log line");
            assertEquals(0, live.exitStatus);
            for (int i = 0; i < 10; i++) {
                assertEquals(0, customAttempt(live, "127.0.0.4", "wrong" + i, "recovered4", THREE_RIGHT), "guess " + i);
            }
            assertEquals(0, customAttempt(live, "127.0.0.4", OLD, "recovered4", ANSWERS), "the eleventh of the five minutes");
            LiveWorld.waitFor(() -> live.log().contains("Recovery attempt for keeper refused: 127.0.0.4 is past its password guesses"),
                    "the log line");
            assertEquals(7, login(live, "127.0.0.4", LiveLoadTest.PASSWORD), "its logins as well");
            assertTrue(Passwords.check(LiveLoadTest.PASSWORD, "", live.server.storeForTest().loginData(NAME).join().orElseThrow().password()));
            assertEquals(1, customAttempt(live, "127.0.0.5", OLD, "recovered4", ANSWERS), "another host's");
            assertEquals(0, live.exitStatus);
        }
    }

    /** A world whose account has recovery questions, the two passwords before the current one {@link #OLD} and another. */
    private static LiveWorld withQuestions(Path dir) throws IOException {
        return LiveWorld.boot(dir, "uranium.conf", NO_INTERVAL, store -> {
            List<String> hashed = ANSWERS.stream().map(a -> Passwords.hash(NAME, a, "")).toList();
            store.addRecovery(NAME, new CharacterStore.Recovery(QUESTIONS, hashed, 1_000_000, "127.0.0.1", null, null), false).join();
            store.changePassword(NAME, Passwords.hash(NAME, LiveLoadTest.PASSWORD, ""), Passwords.hash(NAME, OLD, "")).join();
        }, new LiveWorld.Character(NAME, 10, 120, 648));
    }

    private static void recoveryScreen(LiveWorld live, LiveWorld.Client c) throws Exception {
        c.send(197);
        LiveWorld.waitFor(() -> live.of(NAME, p -> p.changingRecovery), "the recovery screen");
    }

    /** SET_RECOVERY's payload: five questions, each with its answer, as lines. */
    private static String answers(String prefix) {
        StringBuilder b = new StringBuilder();
        for (int i = 1; i <= 5; i++) {
            b.append("Question ").append(i).append('\n').append(prefix).append(" answer ").append(i).append('\n');
        }
        return b.toString();
    }

    private static void await(LiveWorld.Client c, String text, int times) throws Exception {
        LiveWorld.waitFor(() -> count(c.text(), text) >= times, text);
    }

    private static int count(String all, String text) {
        int n = 0;
        for (int at = all.indexOf(text); at >= 0; at = all.indexOf(text, at + 1)) {
            n++;
        }
        return n;
    }

    private static String text(LiveWorld live, String sql) throws Exception {
        try (var c = live.sql(); var st = c.createStatement(); var rs = st.executeQuery(sql)) {
            rs.next();
            return rs.getString(1);
        }
    }

    private static Socket connect(LiveWorld live, String from) throws IOException {
        Socket s = new Socket(InetAddress.getByName("127.0.0.1"), live.server.port(), InetAddress.getByName(from), 0);
        s.setSoTimeout(15_000);
        return s;
    }

    /** A login of {@link #NAME} with {@code password} from {@code from}: the answer. */
    private static int login(LiveWorld live, String from, String password) throws IOException {
        try (Socket s = connect(live, from)) {
            new DataInputStream(s.getInputStream()).readFully(new byte[4]);
            s.getOutputStream().write(LoginLimitsTest.loginFrame(NAME, password, RsaKeys.load(TestWorld.dataRoot())));
            return s.getInputStream().read();
        }
    }

    private static int customAttempt(LiveWorld live, String from, String old, String next, List<String> answers) throws IOException {
        return customAttempt(live, from, old, next, answers, NAME);
    }

    /** The custom client's RECOVERY_ATTEMPT (LoginPacketHandler.java:953-966): its one byte of answer. */
    private static int customAttempt(LiveWorld live, String from, String old, String next, List<String> answers, String name)
            throws IOException {
        try (Socket s = connect(live, from)) {
            new DataInputStream(s.getInputStream()).readFully(new byte[4]);
            ByteArrayOutputStream payload = new ByteArrayOutputStream();
            payload.writeBytes((name + "\n" + old + "\n" + next + "\n").getBytes(StandardCharsets.ISO_8859_1));
            payload.writeBytes(new byte[8]);
            for (String a : answers) {
                payload.writeBytes((a + "\n").getBytes(StandardCharsets.ISO_8859_1));
            }
            s.getOutputStream().write(LoginLimitsTest.frame(8, payload.toByteArray()));
            byte[] answer = s.getInputStream().readAllBytes();
            assertEquals(1, answer.length);
            return answer[0];
        }
    }

    /**
     * A 177 client's RECOVERY_ATTEMPT (mudclient177-deob mudclient.java:2594-2616): the name's hash, the random.dat int,
     * both passwords padded to 20 in six RSA blocks, then five answers, each its length and its blocks; each block fifteen
     * bytes, four random, the session id and seven characters, encrypted under the world's key. {@code pad}, past 0, makes
     * the last answer that long. What the world sends back until it closes.
     */
    private static byte[] authenticAttempt(LiveWorld live, RsaKeys keys, String old, String next, List<String> answers, int pad)
            throws IOException {
        try (Socket s = connect(live, "127.0.0.1")) {
            int session = new DataInputStream(s.getInputStream()).readInt();
            Random random = new Random(7);
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            out.writeBytes(ByteBuffer.allocate(12).putLong(Logins.usernameToHash(NAME)).putInt(7).array());
            blocks(out, String.format("%-20s%-20s", old, next), session, keys, random);
            for (int i = 0; i < 5; i++) {
                String a = i == 4 && pad > 0 ? "y".repeat(pad) : answers.get(i);
                out.write(a.length());
                blocks(out, a, session, keys, random);
            }
            s.getOutputStream().write(authentic(8, out.toByteArray()));
            return s.getInputStream().readAllBytes();
        }
    }

    /** {@code Packet.putPassword} (mudclient177-deob Packet.java:238-280): seven characters a block, spaces after. */
    private static void blocks(ByteArrayOutputStream out, String text, int session, RsaKeys keys, Random random) {
        byte[] chars = text.getBytes(StandardCharsets.ISO_8859_1);
        for (int at = 0; at < chars.length; at += 7) {
            byte[] plain = new byte[15];
            plain[0] = (byte) (1 + random.nextInt(127));
            plain[1] = (byte) random.nextInt(256);
            plain[2] = (byte) random.nextInt(256);
            plain[3] = (byte) random.nextInt(256);
            ByteBuffer.wrap(plain, 4, 4).putInt(session);
            for (int j = 0; j < 7; j++) {
                plain[8 + j] = at + j < chars.length ? chars[at + j] : 32;
            }
            byte[] block = new BigInteger(plain).modPow(keys.exponent(), keys.modulus()).toByteArray();
            out.write(block.length);
            out.writeBytes(block);
        }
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
}
