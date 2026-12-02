package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.function.Predicate;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Clans within one world, upstream's own scope, on a live world with clans over sockets (InterfaceOptionHandler.java:356-504,
 * Clan.java, ClanInvite.java): the create's refusals, a create, an invitation blocked by default and by the setting, then
 * sent and accepted, a rank, the settings, the clan list, a kick of the leader by another case of its name, and the
 * last member's leave. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class ClansTest {

    private static final int BOX = 89;
    private static final int BIG_BOX = 222;
    private static final int MESSAGE = 131;
    private static final int CLAN = 112;

    /** A logged-in custom client: what it sends, and every frame the server sent it, as lines. */
    private static final class Client implements AutoCloseable {
        final String name;
        final Socket socket;
        final OutputStream out;
        final List<String> lines = new ArrayList<>();

        Client(String name, int port, RsaKeys keys) throws IOException {
            this.name = name;
            this.socket = new Socket("127.0.0.1", port);
            socket.setSoTimeout(20_000);
            DataInputStream in = new DataInputStream(socket.getInputStream());
            in.readFully(new byte[4]);
            out = socket.getOutputStream();
            out.write(LiveLoadTest.loginFrame(name, keys));
            out.flush();
            int answer = in.read();
            assertEquals(0x40, answer & 0x40, name + "'s login");
            Thread.ofVirtual().start(() -> {
                try {
                    while (true) {
                        int length = in.readUnsignedShort();
                        byte[] f = new byte[length - 2];
                        in.readFully(f);
                        String line;
                        try {
                            line = line(f[0] & 0xff, java.util.Arrays.copyOfRange(f, 1, f.length));
                        } catch (RuntimeException e) {
                            line = "unreadable " + (f[0] & 0xff) + ": " + e;
                        }
                        if (line != null) {
                            synchronized (lines) {
                                lines.add(line);
                            }
                        }
                    }
                } catch (IOException e) {
                    synchronized (lines) {
                        lines.add("closed: " + e);
                    }
                }
            });
        }

        /** The frames a test reads, as text: server messages by type, boxes, the clan packets. */
        private static String line(int opcode, byte[] p) {
            return switch (opcode) {
                case MESSAGE -> {
                    List<String> s = strings(p, 6);
                    yield "message " + (p[4] & 0xff) + (p[5] == 0 ? "" : " from " + s.get(1)) + ": " + s.get(0);
                }
                case BOX, BIG_BOX -> (opcode == BOX ? "box: " : "big box: ") + strings(p, 0).get(0);
                case CLAN -> switch (p[0]) {
                    case 0 -> {
                        List<String> s = strings(p, 1);
                        StringBuilder b = new StringBuilder("clan " + s.get(0) + " <" + s.get(1) + "> led by " + s.get(2));
                        int at = 1 + s.get(0).length() + s.get(1).length() + s.get(2).length() + 3;
                        b.append(p[at] == 1 ? " (leading)" : "").append(':');
                        int n = p[at + 1];
                        at += 2;
                        for (int i = 0; i < n; i++) {
                            String m = strings(p, at).get(0);
                            at += m.length() + 1;
                            b.append(' ').append(m).append('/').append(p[at]).append(p[at + 1] == 1 ? "+" : "-");
                            at += 2;
                        }
                        yield b.toString();
                    }
                    case 1 -> "clan left";
                    case 2 -> "clan invitation from " + strings(p, 1).get(0) + " to " + strings(p, 1).get(1);
                    case 3 -> "clan settings " + p[1] + p[2] + p[3] + " allowed " + p[4] + p[5];
                    case 4 -> {
                        StringBuilder b = new StringBuilder("clan list");
                        int n = ((p[1] & 0xff) << 8) | (p[2] & 0xff);
                        int at = 3;
                        for (int i = 0; i < n; i++) {
                            int id = ((p[at] & 0xff) << 8) | (p[at + 1] & 0xff);
                            List<String> s = strings(p, at + 2);
                            at += 2 + s.get(0).length() + 1 + s.get(1).length() + 1;
                            b.append(" #").append(id).append(' ').append(s.get(0)).append(" <").append(s.get(1)).append("> ")
                                    .append(p[at]).append(" members, search ").append(p[at + 1]);
                            at += 2 + 4 + 2;
                        }
                        yield b.toString();
                    }
                    default -> "clan ?";
                };
                default -> null;
            };
        }

        private static List<String> strings(byte[] p, int from) {
            List<String> out = new ArrayList<>();
            int start = from;
            for (int i = from; i < p.length; i++) {
                if (p[i] == 10) {
                    out.add(new String(p, start, i - start, StandardCharsets.UTF_8));
                    start = i + 1;
                }
            }
            return out;
        }

        void send(int opcode, byte... payload) throws IOException {
            byte[] f = new byte[3 + payload.length];
            int length = payload.length + 1;
            f[0] = (byte) (length >> 8);
            f[1] = (byte) length;
            f[2] = (byte) opcode;
            System.arraycopy(payload, 0, f, 3, payload.length);
            out.write(f);
            out.flush();
        }

        /** 199, option 11: the clan option and its fields. */
        void clan(int option, Object... fields) throws IOException {
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            b.write(11);
            b.write(option);
            for (Object o : fields) {
                if (o instanceof String s) {
                    b.writeBytes((s + "\n").getBytes(StandardCharsets.ISO_8859_1));
                } else {
                    b.write((Integer) o);
                }
            }
            send(199, b.toByteArray());
        }

        /** 111, the custom game setting 11: block clan invitations or not. */
        void blockInvites(boolean block) throws IOException {
            send(111, (byte) 11, (byte) (block ? 1 : 0));
        }

        /** Waits for the lines from {@code from} on to hold one matching {@code what}, and returns those lines. */
        List<String> await(int from, Predicate<String> what) throws InterruptedException {
            long deadline = System.nanoTime() + 15_000_000_000L;
            while (System.nanoTime() < deadline) {
                synchronized (lines) {
                    List<String> since = List.copyOf(lines.subList(from, lines.size()));
                    if (since.stream().anyMatch(what)) {
                        return since;
                    }
                }
                Thread.sleep(20);
            }
            synchronized (lines) {
                throw new AssertionError(name + " never got it; since " + from + ": " + lines.subList(from, lines.size()));
            }
        }

        /** Waits for {@code n} lines from {@code from} on matching {@code what}, and returns them. */
        List<String> awaitCount(int from, Predicate<String> what, int n) throws InterruptedException {
            long deadline = System.nanoTime() + 15_000_000_000L;
            while (System.nanoTime() < deadline) {
                synchronized (lines) {
                    List<String> matching = lines.subList(from, lines.size()).stream().filter(what).toList();
                    if (matching.size() >= n) {
                        return matching;
                    }
                }
                Thread.sleep(20);
            }
            synchronized (lines) {
                throw new AssertionError(name + " never got " + n + "; since " + from + ": " + lines.subList(from, lines.size()));
            }
        }

        int mark() {
            synchronized (lines) {
                return lines.size();
            }
        }

        @Override
        public void close() throws IOException {
            socket.close();
        }
    }

    /** Polls {@code probe} on the game thread until it holds. */
    private static void until(GameServer server, java.util.concurrent.Callable<Boolean> probe) throws Exception {
        long deadline = System.nanoTime() + 15_000_000_000L;
        while (System.nanoTime() < deadline) {
            if (server.call(probe, 10_000)) {
                return;
            }
            Thread.sleep(20);
        }
        throw new AssertionError("never happened");
    }

    @Test
    void clans_as_upstream_has_them_within_one_world(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("clans");
        String hash = BCrypt.hashpw(LiveLoadTest.PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            var store = offline.store();
            for (String name : List.of("ann", "bob", "cy")) {
                store.create(new NewCharacter(name, hash, "127.0.0.1", "127.0.0.1", 10, 120, 648, 0, 1, skills.minLevels().clone(),
                        skills.newXp())).join();
            }
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database), "server_port", "0",
                "server_name", "clans", "session_id_sender_timer", "0", "want_clans", "true"));
        GameServer server = GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, overrides, dir.resolve("logs"));
        RsaKeys keys = RsaKeys.load(dataRoot);
        server.startLiveTicks();
        try (Client ann = new Client("ann", server.port(), keys); Client bob = new Client("bob", server.port(), keys);
                Client cy = new Client("cy", server.port(), keys)) {
            // A packet before the player's join takes the pre-login path, which closes the connection.
            until(server, () -> server.online("ann") != null && server.online("bob") != null && server.online("cy") != null);
            int a = ann.mark();
            ann.clan(0, "a", "AB");
            ann.clan(0, "Abcdefghijklmnopq", "AB");
            ann.clan(0, "Greens", "G");
            ann.clan(0, "Greens", "GREENS");
            ann.clan(0, "Gre-ens", "GRN");
            ann.clan(0, "admins", "GRN");
            List<String> got = ann.await(a, l -> l.contains("Bad clan name"));
            assertEquals(List.of("box: Clan name must be at least 2 characters in length",
                    "box: Clan name length cannot exceed 16 characters in length", "box: Clan tag need to be minimum 2 characters",
                    "box: Clan tag maximum length is 5 characters",
                    "box: Clan name and Clan tag can only contain regular letters and numbers",
                    "box: Bad clan name or clan tag, try with something else"), got.stream().filter(l -> l.startsWith("box")).toList());

            a = ann.mark();
            ann.clan(0, "Greens", "GRN");
            got = ann.await(a, l -> l.contains("You have created clan"));
            assertEquals(List.of("message 9 from ann: @whi@[@cla@Greens@whi@] ann has joined the clan!",
                    "clan Greens <GRN> led by ann (leading): ann/1+", "clan settings 111 allowed 11",
                    "message 0: You have created clan: Greens"), got.stream().filter(l -> l.startsWith("clan") || l.contains("clan")).toList());

            a = ann.mark();
            int b = bob.mark();
            ann.clan(0, "Others", "OTH");
            bob.clan(0, "GREENS", "XY");
            bob.clan(0, "Reds", "grn");
            assertTrue(ann.await(a, l -> l.equals("box: You are already in a clan")).size() > 0);
            assertEquals(List.of("box: There is already a clan with this Clan Name or Clan Tag",
                    "box: There is already a clan with this Clan Name or Clan Tag"), bob.awaitCount(b, l -> l.startsWith("box"), 2));

            // With no p_block_invites key a clan world reads invitations as blocked (Player.java:3462-3471).
            a = ann.mark();
            ann.clan(2, "bob");
            assertTrue(ann.await(a, l -> l.equals("big box: @lre@Clan: % %bob has clan invitations blocked %")).size() > 0);
            bob.blockInvites(true);
            until(server, () -> Boolean.TRUE.equals(server.online("bob").cache.get("p_block_invites")));
            a = ann.mark();
            b = bob.mark();
            ann.clan(2, "bob");
            ann.await(a, l -> l.equals("message 0: This player has clan invitations blocked"));
            bob.await(b, l -> l.equals("message 0: ann tried to send you an invite, you have clans invite setting blocked"));
            bob.blockInvites(false);
            until(server, () -> Boolean.FALSE.equals(server.online("bob").cache.get("p_block_invites")));
            a = ann.mark();
            b = bob.mark();
            ann.clan(2, "bob");
            ann.await(a, l -> l.equals("message 0: You have invited bob to your clan"));
            got = bob.await(b, l -> l.startsWith("clan invitation"));
            assertTrue(got.contains("message 0: ann has invited you to join clan: [@cla@Greens@whi@]"), got.toString());
            assertTrue(got.contains("clan invitation from ann to Greens"), got.toString());
            ann.clan(2, "bob");
            ann.await(a, l -> l.equals("message 0: bob has already and active clan invitation, please try again later."));

            a = ann.mark();
            b = bob.mark();
            bob.clan(3);
            ann.await(a, l -> l.equals("clan Greens <GRN> led by ann (leading): ann/1+ bob/0+"));
            got = bob.await(b, l -> l.startsWith("clan settings"));
            assertEquals(List.of("message 9 from bob: @whi@[@cla@Greens@whi@] bob has joined the clan!",
                    "clan Greens <GRN> led by ann: ann/1+ bob/0+", "clan settings 111 allowed 00"), got);

            // The leader's name exactly is refused; a rank, a setting.
            a = ann.mark();
            b = bob.mark();
            ann.clan(5, "ann");
            ann.clan(6, "bob", 2);
            bob.clan(7, 0, 0);
            ann.clan(7, 0, 0);
            got = ann.await(a, l -> l.contains("You have updated clan settings"));
            assertTrue(got.contains("message 0: You can't kick the leader."), got.toString());
            assertTrue(got.contains("message 9: @whi@[@cla@Greens@whi@] Congratulations! bob has been promoted to general rank."),
                    got.toString());
            got = bob.await(b, l -> l.startsWith("clan settings 011"));
            assertTrue(got.contains("message 0: You are not the leader of this clan"), got.toString());
            assertTrue(got.contains("clan Greens <GRN> led by ann: ann/1+ bob/2+"), got.toString());

            // The leader's name in another case is refused as in its own (design §2): no rank changes, the lead stays.
            a = ann.mark();
            ann.clan(6, "ANN", 0);
            ann.clan(6, "Ann", 2);
            ann.clan(8);
            got = ann.await(a, l -> l.startsWith("clan list"));
            assertEquals(List.of("message 0: You are already the leader of the clan", "message 0: You are already the leader of the clan"),
                    got.stream().filter(l -> l.startsWith("message") || l.startsWith("clan Greens")).toList());

            int c = cy.mark();
            cy.clan(8);
            assertTrue(cy.await(c, l -> l.startsWith("clan list")).contains("clan list #1 Greens <GRN> 2 members, search 1"));

            // Kicking "ANN": the leader test is exact, the removal ignores case, so the leader goes and bob leads.
            a = ann.mark();
            b = bob.mark();
            bob.clan(5, "ANN");
            got = ann.await(a, l -> l.contains("You have left clan"));
            assertEquals(List.of("clan left", "message 0: You have left clan: Greens"), got);
            got = bob.await(b, l -> l.startsWith("clan Greens"));
            assertEquals(List.of("message 9: @whi@[@cla@Greens@whi@] ANN left Greens",
                    "message 9: @whi@[@cla@Greens@whi@] @red@Your clan leader has left the clan!",
                    "message 9: @whi@[@cla@Greens@whi@] @yel@bob is the new clan leader!", "clan Greens <GRN> led by bob (leading): bob/1+"),
                    got);

            // The last member's leave takes the clan with it.
            b = bob.mark();
            bob.clan(1);
            bob.await(b, l -> l.equals("message 0: You have left clan: Greens"));
            c = cy.mark();
            cy.clan(8);
            assertTrue(cy.await(c, l -> l.startsWith("clan list")).contains("clan list"));
        } finally {
            server.close();
        }
    }

    /**
     * A world on its own keeps its clans in its database across restarts, written when upstream's {@code ClanManager}
     * writes them (ClanManager.java:48-56, :106-254). A clean stop saves every clan, settings included (World.java:
     * 439-443). A stop without that save, as a crash, keeps only what each change wrote: a rank, but neither a settings
     * change nor a new clan's settings, which are the table's defaults (add_clans.sqlite:9-11). A deleted clan's id is
     * never given again (AUTOINCREMENT).
     */
    @Test
    void clans_outlive_a_restart_as_upstream_saves_them(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        Database.Config database = TestPostgres.scratch("clans");
        RsaKeys keys = RsaKeys.load(dataRoot);

        GameServer first = boot(dir, dataRoot, database, true);
        try (Client ann = new Client("ann", first.port(), keys); Client bob = new Client("bob", first.port(), keys);
                Client cy = new Client("cy", first.port(), keys)) {
            until(first, () -> first.online("ann") != null && first.online("bob") != null && first.online("cy") != null);
            int a = ann.mark();
            ann.clan(0, "Greens", "GRN");
            ann.await(a, l -> l.contains("You have created clan"));
            bob.blockInvites(false);
            until(first, () -> Boolean.FALSE.equals(first.online("bob").cache.get("p_block_invites")));
            int b = bob.mark();
            ann.clan(2, "bob");
            bob.await(b, l -> l.startsWith("clan invitation"));
            bob.clan(3);
            ann.await(a, l -> l.equals("clan Greens <GRN> led by ann (leading): ann/1+ bob/0+"));
            ann.clan(7, 0, 0);
            ann.await(a, l -> l.startsWith("clan settings 011"));
            int c = cy.mark();
            cy.clan(0, "Reds", "RED");
            cy.await(c, l -> l.contains("You have created clan: Reds"));
            cy.clan(1);
            cy.await(c, l -> l.equals("message 0: You have left clan: Reds"));
        } finally {
            first.close();
        }

        // The clean stop saved Greens' kick setting; Reds is gone, and its id with it.
        GameServer second = boot(dir, dataRoot, database, false);
        try (Client ann = new Client("ann", second.port(), keys); Client cy = new Client("cy", second.port(), keys)) {
            List<String> got = ann.await(0, l -> l.startsWith("clan settings"));
            assertTrue(got.contains("clan Greens <GRN> led by ann (leading): ann/1+ bob/0-"), got.toString());
            assertTrue(got.contains("clan settings 011 allowed 11"), got.toString());
            int a = ann.mark();
            ann.clan(6, "bob", 2);
            ann.await(a, l -> l.equals("clan Greens <GRN> led by ann (leading): ann/1+ bob/2-"));
            ann.clan(7, 1, 0);
            ann.await(a, l -> l.startsWith("clan settings 001"));
            until(second, () -> second.online("cy") != null);
            int c = cy.mark();
            cy.clan(0, "Blues", "BLU");
            cy.await(c, l -> l.contains("You have created clan: Blues"));
            cy.clan(8);
            assertTrue(cy.await(c, l -> l.startsWith("clan list")).contains("clan list #3 Blues <BLU> 1 members, search 1 #1 Greens <GRN> 2"
                    + " members, search 1"));
        } finally {
            second.halt();
        }

        // Without the shutdown's save: the rank was written, the invite setting and Blues' settings were not.
        GameServer third = boot(dir, dataRoot, database, false);
        try (Client ann = new Client("ann", third.port(), keys); Client cy = new Client("cy", third.port(), keys)) {
            List<String> got = ann.await(0, l -> l.startsWith("clan settings"));
            assertTrue(got.contains("clan Greens <GRN> led by ann (leading): ann/1+ bob/2-"), got.toString());
            assertTrue(got.contains("clan settings 011 allowed 11"), got.toString());
            got = cy.await(0, l -> l.startsWith("clan settings"));
            assertTrue(got.contains("clan Blues <BLU> led by cy (leading): cy/1+"), got.toString());
            assertTrue(got.contains("clan settings 112 allowed 11"), got.toString());
            int c = cy.mark();
            cy.clan(8);
            assertTrue(cy.await(c, l -> l.startsWith("clan list")).contains("clan list #3 Blues <BLU> 1 members, search 2 #1 Greens <GRN> 2"
                    + " members, search 1"));
        } finally {
            third.close();
        }
    }

    /**
     * An invitation accepted after its inviter has logged out still joins the inviter's clan: the logout unattaches only
     * the member's {@code playerReference} (ClanManager.java:95-104), and the inviter's {@code Player} keeps its clan, which
     * {@code accept} reads (ClanInvite.java:99-108). The members here are told, and the new member gets the clan and its
     * settings. Runs only with {@code -Dfastrsc.dataRoot}.
     */
    @Test
    void an_invitation_accepted_after_its_inviter_logged_out_joins(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        GameServer server = boot(dir, dataRoot, TestPostgres.scratch("clans"), true);
        RsaKeys keys = RsaKeys.load(dataRoot);
        try (Client ann = new Client("ann", server.port(), keys); Client bob = new Client("bob", server.port(), keys);
                Client cy = new Client("cy", server.port(), keys)) {
            until(server, () -> server.online("ann") != null && server.online("bob") != null && server.online("cy") != null);
            int a = ann.mark();
            ann.clan(0, "Greens", "GRN");
            ann.await(a, l -> l.contains("You have created clan"));
            int c = cy.mark();
            cy.blockInvites(false);
            until(server, () -> Boolean.FALSE.equals(server.online("cy").cache.get("p_block_invites")));
            bob.blockInvites(false);
            until(server, () -> Boolean.FALSE.equals(server.online("bob").cache.get("p_block_invites")));
            ann.clan(2, "cy");
            cy.await(c, l -> l.startsWith("clan invitation"));
            cy.clan(3);
            ann.await(a, l -> l.equals("clan Greens <GRN> led by ann (leading): ann/1+ cy/0+"));
            int b = bob.mark();
            ann.clan(2, "bob");
            bob.await(b, l -> l.startsWith("clan invitation"));
            ann.send(102);
            until(server, () -> server.online("ann") == null);
            c = cy.mark();
            bob.clan(3);
            List<String> got = bob.await(b, l -> l.startsWith("clan settings"));
            assertTrue(got.contains("message 9 from bob: @whi@[@cla@Greens@whi@] bob has joined the clan!"), got.toString());
            assertTrue(got.contains("clan Greens <GRN> led by ann: ann/1- cy/0+ bob/0+"), got.toString());
            assertTrue(cy.await(c, l -> l.contains("bob has joined the clan!")).size() > 0);
        } finally {
            server.close();
        }
    }

    /**
     * An invitation whose inviter logged out, came back and left its clan as its last member, so the clan is gone, joins
     * nobody when it is accepted, nor the clan the inviter has made since, a deliberate deviation (design §2, U186):
     * upstream's accept adds the invited to the deleted clan the inviter's logged-out {@code Player} still points to
     * (ClanInvite.java:99-108), which no list or row holds. Runs only with {@code -Dfastrsc.dataRoot}.
     */
    @Test
    void an_invitation_whose_clan_is_gone_joins_nobody(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        GameServer server = boot(dir, dataRoot, TestPostgres.scratch("clans"), true);
        RsaKeys keys = RsaKeys.load(dataRoot);
        try (Client ann = new Client("ann", server.port(), keys); Client bob = new Client("bob", server.port(), keys)) {
            until(server, () -> server.online("ann") != null && server.online("bob") != null);
            int a = ann.mark();
            ann.clan(0, "Greens", "GRN");
            ann.await(a, l -> l.contains("You have created clan"));
            bob.blockInvites(false);
            until(server, () -> Boolean.FALSE.equals(server.online("bob").cache.get("p_block_invites")));
            int b = bob.mark();
            ann.clan(2, "bob");
            bob.await(b, l -> l.startsWith("clan invitation"));
            // A logout within three seconds of the login is refused (Player.java:831-834): asked until it is taken.
            for (int tries = 0; server.call(() -> server.online("ann") != null, 10_000); tries++) {
                assertTrue(tries < 30, "ann never logged out");
                ann.send(102);
                Thread.sleep(500);
            }
            try (Client again = logInAgain("ann", server, keys)) {
                int g = again.mark();
                again.await(g, l -> l.startsWith("clan Greens"));
                again.clan(1);
                again.await(g, l -> l.equals("clan left"));
                again.clan(0, "Reds", "RED");
                again.await(g, l -> l.contains("You have created clan: Reds"));
                b = bob.mark();
                bob.clan(3);
                bob.clan(8);
                List<String> got = bob.await(b, l -> l.startsWith("clan list"));
                assertTrue(got.stream().anyMatch(l -> l.startsWith("clan list") && l.contains(" Reds <RED> 1 members")), got.toString());
                assertTrue(got.stream().noneMatch(l -> l.contains("has joined the clan") || l.startsWith("clan Reds")), got.toString());
            }
        } finally {
            server.close();
        }
    }

    /** A login of {@code name} again, asked until the world has let its last session go. */
    private static Client logInAgain(String name, GameServer server, RsaKeys keys) throws Exception {
        long deadline = System.nanoTime() + 15_000_000_000L;
        while (true) {
            try {
                return new Client(name, server.port(), keys);
            } catch (AssertionError e) {
                if (System.nanoTime() > deadline) {
                    throw e;
                }
                Thread.sleep(200);
            }
        }
    }

    /** A live Uranium world with clans on {@code database}, made with ann, bob and cy when {@code fresh}. */
    private static GameServer boot(Path dir, Path dataRoot, Database.Config database, boolean fresh) throws IOException {
        if (fresh) {
            String conf = "uranium.conf";
            ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                    .read(dataRoot.resolve(conf)), dataRoot, conf);
            SkillTable skills = SkillTable.of(config);
            String hash = BCrypt.hashpw(LiveLoadTest.PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
            try (OneWorld.Offline offline = OneWorld.offline(database)) {
                var store = offline.store();
                for (String name : List.of("ann", "bob", "cy")) {
                    store.create(new NewCharacter(name, hash, "127.0.0.1", "127.0.0.1", 10, 120, 648, 0, 1, skills.minLevels().clone(),
                            skills.newXp())).join();
                }
            }
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database), "server_port", "0",
                "server_name", "clans", "session_id_sender_timer", "0", "want_clans", "true"));
        GameServer server = GameServer.boot(WorldHost.onItsOwn(), dataRoot, "uranium.conf", overrides, dir.resolve("logs"));
        server.startLiveTicks();
        return server;
    }
}
