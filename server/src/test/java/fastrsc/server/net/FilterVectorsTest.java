package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.persist.IpSanctionList;
import fastrsc.server.social.StaffOrder;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.net.InetAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.concurrent.CompletableFuture;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The parity vectors the Rust server's packet filter and address rules ({@code rust/server}'s {@code PacketFilter},
 * {@code rust/addresses}' {@code ClientAddresses}) are held to: what {@link PacketFilter} answers, logs and writes over
 * scripted connections, packets, logins and sanctions on a clock the script sets, and what {@link ClientAddresses} reads
 * of rules, headers and addresses. Each set is made here from fixed inputs, a line a step, its fields tab-separated, text
 * in hex, and held to its file under {@code rust/server/tests/vectors}; what this makes is always written to
 * {@code build/vectors-made}, to copy over the files when they are meant to change.
 *
 * <p>A filter script's lines: {@code case} names it and gives its conf overrides; then one step a line, its name, its
 * arguments, {@code =} and what it answered; each line the step logged follows it as {@code l}.
 */
class FilterVectorsTest {

    private static final Path FROZEN = Path.of("../rust/server/tests/vectors");
    private static final Path MADE = Path.of("build/vectors-made");
    private static final HexFormat HEX = HexFormat.of();

    private static void check(String name, StringBuilder out) throws IOException {
        byte[] made = out.toString().getBytes(StandardCharsets.UTF_8);
        Path now = Files.createDirectories(MADE).resolve(name);
        Files.write(now, made);
        Path frozen = FROZEN.resolve(name);
        assertTrue(Files.isRegularFile(frozen), frozen + " is missing: " + now + " is what this code makes");
        assertTrue(Arrays.equals(made, Files.readAllBytes(frozen)), frozen + " is not what this code makes now, " + now);
    }

    private static String text(String s) {
        if (s == null) {
            return "-";
        }
        byte[] b = s.getBytes(StandardCharsets.UTF_8);
        return b.length == 0 ? "\"\"" : HEX.formatHex(b);
    }

    private static Connection connection(int ordinal) {
        return PacketFilterBoundsTest.connection(ordinal);
    }

    /** One filter under a script: its clocks, its files, and the lines it logged since the last step. */
    private static final class Script {
        final StringBuilder out;
        final Path root;
        final List<String> logged = new ArrayList<>();
        final Map<Integer, Connection> connections = new LinkedHashMap<>();
        long game;
        long wall;
        PacketFilter f;

        Script(StringBuilder out, Path root, String name, Map<String, String> conf) throws IOException {
            this.out = out;
            this.root = Files.createDirectories(root.resolve(name));
            StringBuilder keys = new StringBuilder();
            new java.util.TreeMap<>(conf).forEach((k, v) -> keys.append(keys.isEmpty() ? "" : ",").append(k).append('=').append(v));
            out.append("case\t").append(name).append('\t').append(keys.isEmpty() ? "-" : keys).append('\n');
            ServerConfig config = ConfigParser.parse(ConfSettings.empty().override(conf), this.root, name);
            f = new PacketFilter(config, () -> game, () -> wall, logged::add);
        }

        Connection c(int ordinal) {
            return connections.computeIfAbsent(ordinal, FilterVectorsTest::connection);
        }

        void step(String name, Object answer, Object... args) {
            out.append(name);
            for (Object a : args) {
                out.append('\t').append(a instanceof String s ? text(s) : String.valueOf(a));
            }
            out.append("\t=\t").append(answer == null ? "-" : String.valueOf(answer)).append('\n');
            String at = root.toAbsolutePath() + root.getFileSystem().getSeparator();
            for (String l : logged) {
                out.append("l\t").append(text(l.replace(at, ""))).append('\n');
            }
            logged.clear();
        }

        void clock(long game, long wall) {
            this.game = game;
            this.wall = wall;
            step("clock", null, game, wall);
        }

        void load() {
            f.load(root);
            step("load", null);
        }

        void file(String name) throws IOException {
            Path p = root.resolve(name);
            step("file", Files.exists(p) ? text(Files.readString(p)) : "-", name);
        }

        void write(String name, String content) throws IOException {
            Files.writeString(root.resolve(name), content);
            step("write", null, name, content);
        }

        void admit(int c, String host) {
            step("admit", f.admit(c(c), host), c, host);
        }

        void connection(int c, String host, boolean bans) {
            step("connection", f.shouldAllowConnection(c(c), host, bans), c, host, bans);
        }

        void packet(int c, String host, boolean bans) {
            step("packet", f.shouldAllowPacket(c(c), host, bans), c, host, bans);
        }

        void remove(int c, String host) {
            f.removeConnection(c(c), host);
            step("remove", null, c, host);
        }

        void forget(int c) {
            f.forget(c(c));
            step("forget", null, c);
        }

        void playerGone(int c) {
            f.removePlayerConnection(c(c));
            step("playergone", null, c);
        }

        void login(String host, boolean bans) {
            step("login", f.shouldAllowLogin(host, bans), host, bans);
        }

        void read(String host) {
            step("read", f.loginReadAllowed(host), host);
        }

        void guess(String host) {
            f.addPasswordAttempt(host);
            step("guess", null, host);
        }

        void guesses(String host) {
            step("guesses", f.passwordAttempts(host), host);
        }

        void accountGuess(long account) {
            f.addAccountGuess(account);
            step("accountguess", null, account);
        }

        void accountGuesses(String host, long account, boolean adminAccount, String home) {
            PacketFilter.Guesses g = f.guesses(host, account);
            step("accountguesses", g.hostOver() + " " + g.accountWaits() + " " + g.refuse(adminAccount, home), host, account,
                    adminAccount, home);
        }

        void accounts() {
            step("accounts", f.accountsHeld());
        }

        void exceeded(String host, boolean admin) {
            step("exceeded", f.guessesExceeded(host, admin), host, admin);
        }

        void admin(String host) {
            f.addAdminHost(host);
            step("admin", null, host);
        }

        void ban(String host, long until, String reason) {
            f.ipBanHost(host, until, reason);
            step("ban", null, host, until, reason);
        }

        void mute(String host, long until, String reason) {
            f.ipMuteHost(host, until, reason);
            step("mute", null, host, until, reason);
        }

        void banned(String host) {
            step("banned", f.isHostIpBanned(host), host);
        }

        void muted(String host) {
            step("muted", f.isHostIpMuted(host), host);
        }

        void muteOf(String host) {
            step("muteof", f.ipMuteOf(host), host);
        }

        void sweep() {
            f.sweep();
            step("sweep", null);
        }

        void held() {
            step("held", f.hostsHeld() + " " + f.connectionsHeld());
        }

        void rates(String host) {
            step("rates", f.connectionsPerSecond(host) + " " + f.connectionCount(host), host);
        }

        void playerIn(String host, long hash) {
            f.addLoggedInPlayer(host, hash);
            step("playerin", null, host, hash);
        }

        void playerOut(String host, long hash) {
            f.removeLoggedInPlayer(host, hash);
            step("playerout", null, host, hash);
        }

        void players(String host) {
            step("players", f.playersCount(host), host);
        }

        /** Every player whose hash is odd is found online no more. */
        void recalculate() {
            step("recalculate", f.recalculateLoggedIn((hash, host) -> hash % 2 == 0));
        }

        void idle(String host) {
            step("idle", f.cleanIdleConnections(host), host);
        }

        void reloadBans() {
            f.reloadIpBans();
            step("reloadbans", null);
        }

        void reloadMutes() {
            f.reloadIpMutes();
            step("reloadmutes", null);
        }

        void clearBans() {
            step("clearbans", f.clearAllIpBans());
        }

        void clearMutes() {
            step("clearmutes", f.clearAllIpMutes());
        }

        /** The holds in the maps' order, as a staff command lists them. */
        void holds() {
            step("holds", holds(f.ipBans()) + " " + holds(f.ipMutes()) + " " + f.bannedHosts());
        }

        private static String holds(Map<String, Long> m) {
            StringBuilder s = new StringBuilder("[");
            m.forEach((host, until) -> s.append(host).append('=').append(until).append(','));
            return s.append(']').toString();
        }

        void has(String host) {
            step("has", f.ipBans().containsKey(host) + " " + f.ipMutes().getOrDefault(host, 7L), host);
        }
    }

    @Test
    void filter(@TempDir Path root) throws Exception {
        StringBuilder out = new StringBuilder();

        // Connections against the per-IP count and rate, 127.0.0.1's and an admin's exemptions, the flood ban's end.
        Script s = new Script(out, root, "connections", Map.of("max_connections_per_ip", "3", "max_connections_per_second", "2",
                "network_flood_ip_ban_minutes", "5"));
        s.clock(1_000_000, 5_000_000);
        s.load();
        s.file("ipbans.txt");
        s.file("ipmutes.txt");
        for (int i = 0; i < 3; i++) {
            s.admit(i, "10.0.0.1");
        }
        s.rates("10.0.0.1");
        s.banned("10.0.0.1");
        s.holds();
        s.clock(1_000_999, 5_000_999);
        s.admit(3, "10.0.0.2");
        s.admit(4, "10.0.0.2");
        s.clock(1_001_000, 5_001_000);
        s.admit(5, "10.0.0.2");
        s.admit(6, "10.0.0.2");
        s.rates("10.0.0.2");
        s.remove(3, "10.0.0.2");
        s.remove(4, "10.0.0.2");
        s.remove(4, "10.0.0.2");
        s.rates("10.0.0.2");
        for (int i = 10; i < 16; i++) {
            s.admit(i, "127.0.0.1");
        }
        s.rates("127.0.0.1");
        s.admin("10.0.0.3");
        for (int i = 20; i < 26; i++) {
            s.connection(i, "10.0.0.3", true);
        }
        s.banned("10.0.0.3");
        s.connection(30, "10.0.0.1", true);
        s.connection(31, "10.0.0.4", true);
        s.connection(32, "10.0.0.4", true);
        s.connection(33, "10.0.0.4", true);
        s.connection(34, "10.0.0.4", true);
        s.banned("10.0.0.4");
        s.clock(1_001_000, 5_301_000);
        s.banned("10.0.0.4");
        s.clock(1_001_000, 5_301_001);
        s.banned("10.0.0.4");
        s.connection(35, "10.0.0.4", true);
        s.idle("10.0.0.4");
        s.idle("10.9.9.9");
        s.held();
        s.sweep();
        s.held();
        s.clock(1_002_001, 5_302_001);
        s.sweep();
        s.held();
        s.holds();
        s.file("ipbans.txt");

        // Packets against the per-connection rate; a ban for a flood with it on; a connection's times going with it.
        s = new Script(out, root, "packets", Map.of("max_packets_per_second", "4", "network_flood_ip_ban_minutes", "1"));
        s.clock(2_000_000, 9_000_000);
        s.load();
        for (int i = 0; i < 6; i++) {
            s.packet(1, "10.1.0.1", false);
        }
        s.banned("10.1.0.1");
        s.clock(2_000_999, 9_000_999);
        s.packet(1, "10.1.0.1", false);
        s.clock(2_001_000, 9_001_000);
        s.packet(1, "10.1.0.1", false);
        for (int i = 0; i < 6; i++) {
            s.packet(2, "10.1.0.2", true);
        }
        s.banned("10.1.0.2");
        s.packet(3, "10.1.0.2", true);
        s.clock(2_001_000, 9_061_001);
        s.packet(3, "10.1.0.2", true);
        s.admin("10.1.0.3");
        for (int i = 0; i < 6; i++) {
            s.packet(4, "10.1.0.3", true);
        }
        // Times out of order, as a clock set back gives them.
        s.clock(2_000_500, 9_061_001);
        s.packet(1, "10.1.0.1", false);
        s.clock(2_001_600, 9_061_001);
        s.packet(1, "10.1.0.1", false);
        s.held();
        s.forget(1);
        s.playerGone(2);
        s.remove(3, "10.1.0.2");
        s.held();
        s.packet(5, "127.0.0.1", true);
        for (int i = 0; i < 6; i++) {
            s.packet(5, "127.0.0.1", true);
        }
        s.banned("127.0.0.1");

        // Logins, login reads and password guesses.
        s = new Script(out, root, "logins", Map.of("max_logins_per_second", "2", "max_password_guesses_per_five_minutes", "3"));
        s.clock(3_000_000, 1_000);
        s.load();
        for (int i = 0; i < 4; i++) {
            s.login("10.2.0.1", true);
        }
        s.clock(3_001_000, 2_000);
        s.login("10.2.0.1", true);
        s.read("10.2.0.1");
        s.f.loginReadsPerSecond = 1;
        s.step("reads", null, 1);
        for (int i = 0; i < 5; i++) {
            s.read("2001:db8:1:2:0:0:0:" + i);
        }
        s.read("2001:db8:1:2:ffff:0:0:1");
        s.read("2001:db8:1:3:0:0:0:1");
        s.read("127.0.0.1");
        s.f.loginReadsPerSecond = 6;
        s.step("reads", null, 6);
        for (int i = 0; i < 7; i++) {
            s.read("10.2.0.2");
        }
        s.admin("10.2.0.3");
        for (int i = 0; i < 8; i++) {
            s.read("10.2.0.3");
        }
        s.clock(3_002_000, 3_000);
        s.read("2001:db8:1:2:0:0:0:1");
        for (int i = 0; i < 3; i++) {
            s.exceeded("10.2.0.4", false);
            s.guess("10.2.0.4");
        }
        s.guesses("10.2.0.4");
        s.exceeded("10.2.0.4", false);
        s.exceeded("10.2.0.4", true);
        for (int i = 0; i < 4; i++) {
            s.guess("127.0.0.1");
        }
        s.exceeded("127.0.0.1", false);
        s.clock(3_301_999, 4_000);
        s.guesses("10.2.0.4");
        s.clock(3_302_000, 5_000);
        s.guesses("10.2.0.4");
        s.exceeded("10.2.0.4", false);
        s.ban("10.2.0.5", -1, "by ipban command");
        s.login("10.2.0.5", false);
        s.login("10.2.0.5", true);
        s.playerIn("10.2.0.6", 7);
        s.playerIn("10.2.0.6", 7);
        s.playerIn("10.2.0.6", 8);
        s.playerIn("10.2.0.7", 9);
        s.playerIn("10.2.0.8", 10);
        s.players("10.2.0.6");
        s.recalculate();
        s.players("10.2.0.6");
        s.players("10.2.0.7");
        s.playerOut("10.2.0.6", 7);
        s.playerOut("10.2.0.6", 8);
        s.playerOut("10.2.0.9", 8);
        s.players("10.2.0.6");
        s.held();
        s.sweep();
        s.held();
        for (String host : new String[] {"10.1.2.3", "2001:db8:1:2:3:4:5:6", "2001:db8::1", "a:b:c:d", "a:b:c:d:", "::1", ""}) {
            s.step("network", text(PacketFilter.network(host)), host);
        }

        // The two files: made, read, appended to, rewritten, reloaded; who is never held; an IPv6 hold's /56.
        s = new Script(out, root, "files", Map.of());
        s.clock(4_000_000, 1_000_000);
        s.write("ipbans.txt", "10.0.0.1\n  10.0.0.9  \r\n\n2001:0db8:0001:0203::/64\nnot an address\n");
        s.load();
        s.file("ipmutes.txt");
        s.holds();
        s.banned("10.0.0.1");
        s.banned("10.0.0.9");
        s.banned("2001:db8:1:2ff:0:0:0:0");
        s.banned("not an address");
        s.banned("");
        s.ban("10.0.0.2", -1, "by ipban command");
        s.file("ipbans.txt");
        s.ban("10.0.0.1", 0, "by ipban command");
        s.file("ipbans.txt");
        s.ban("10.0.0.1", 0, "by ipban command");
        s.ban("10.0.0.3", 1_060_000, "packets per second limit");
        s.file("ipbans.txt");
        s.ban("10.0.0.3", -1, "by ipban command");
        s.file("ipbans.txt");
        s.ban("10.0.0.3", 1_060_000, "by ipban command");
        s.ban("10.0.0.3", -1, "by ipban command");
        s.file("ipbans.txt");
        s.ban("127.0.0.1", -1, "by ipban command");
        s.ban("127.0.0.1", 0, "by ipban command");
        s.mute("127.0.0.1", 5, "by ipmute command");
        s.mute("127.0.0.1", 0, "by ipmute command");
        s.admin("10.0.0.6");
        s.ban("10.0.0.6", -1, "by ipban command");
        s.mute("10.0.0.6", 0, "by ipmute command");
        for (String host : new String[] {"0.0.0.0", "0:0:0:0:0:0:0:0", "not an address", "", "::"}) {
            s.ban(host, -1, "by ipban command");
            s.mute(host, 1_000_500, "by ipmute command");
            s.banned(host);
        }
        s.ban("2a01:4f8:1:2a00::17", -1, "by ipban command");
        s.file("ipbans.txt");
        for (String host : new String[] {"2a01:4f8:1:2a00:0:0:0:0", "2a01:4f8:1:2aff:0:0:0:0", "[2a01:4f8:1:2a17::1]:43594",
                "2a01:4f8:1:2b00:0:0:0:0"}) {
            s.banned(host);
            s.has(host);
        }
        s.ban("2a01:4f8:1:2a99::", 0, "by ipban command");
        s.file("ipbans.txt");
        s.ban("10.1.2.3:43594", 1_001_000, "by ipban command");
        s.banned("10.1.2.3");
        s.mute("10.0.0.4", -1, "by ipmute command");
        s.mute("10.0.0.5", 1_001_000, "by ipmute command");
        s.file("ipmutes.txt");
        s.muteOf("10.0.0.4");
        s.muteOf("10.0.0.5");
        s.muteOf("10.0.0.7");
        s.muted("10.0.0.5");
        s.clock(4_000_000, 1_001_000);
        s.muted("10.0.0.5");
        s.clock(4_000_000, 1_001_001);
        s.muted("10.0.0.5");
        s.banned("10.1.2.3");
        s.mute("10.0.0.4", 0, "by ipmute command");
        s.file("ipmutes.txt");
        s.holds();
        s.ban("10.0.0.7", 1_100_000, "by ipban command");
        s.reloadBans();
        s.banned("10.0.0.3");
        s.banned("10.0.0.7");
        s.write("ipbans.txt", "");
        s.reloadBans();
        s.banned("10.0.0.3");
        s.banned("10.0.0.7");
        s.mute("10.0.0.7", 1_100_000, "by ipmute command");
        s.reloadMutes();
        s.muted("10.0.0.7");
        s.holds();
        s.step("clearbans", s.f.clearAllIpBans());
        s.clearMutes();
        s.holds();
        s.reloadBans();
        s.holds();
        s.f.publicOnly = true;
        s.step("public", null, true);
        for (String host : new String[] {"10.0.0.9", "192.168.1.5", "0:0:0:0:0:0:0:1", "fd00:0:0:0:0:0:0:0", "5.6.7.8"}) {
            s.ban(host, -1, "by ipban command");
            s.mute(host, 1_200_000, "by ipmute command");
            s.banned(host);
            s.muted(host);
        }
        s.file("ipbans.txt");
        s.f.publicOnly = false;
        s.step("public", null, false);
        s.ban("10.0.0.9", -1, "by ipban command");
        s.banned("10.0.0.9");
        // The maps' order over many hosts.
        for (int i = 0; i < 40; i++) {
            s.ban("11." + i * 7 % 13 + "." + i + "." + (i * 31 & 0xFF), 2_000_000 + i, "many");
        }
        s.holds();

        // A deployment's: the store's holds and list, each change told, the versions' order, the reach.
        s = new Script(out, root, "shared", Map.of("network_flood_ip_ban_minutes", "2", "max_connections_per_ip", "1"));
        s.clock(5_000_000, 7_000_000);
        Script shared = s;
        Map<String, Long> bans = new LinkedHashMap<>();
        bans.put("10.3.0.1", -1L);
        bans.put("10.3.0.2", 7_100_000L);
        bans.put("2a01:4f8:1:2a17:0:0:0:0", -1L);
        bans.put("2a01:4f8:1:2a18:0:0:0:0", 7_100_000L);
        Map<String, Long> mutes = new LinkedHashMap<>();
        mutes.put("10.3.0.3", 7_050_000L);
        long[] stored = {0};
        s.f.loadShared(new IpSanctionList.Held(bans, List.of("10.3.0.1", "10.3.0.9"), 5),
                new IpSanctionList.Held(mutes, List.of(), 0), new PacketFilter.Shared() {
                    @Override
                    public void changed(StaffOrder.IpSanctioned o) {
                        shared.logged.add("changed " + o.mute() + " " + o.host() + " " + o.until() + " " + o.list() + " " + o.version()
                                + " " + o.world());
                    }

                    @Override
                    public void told(StaffOrder o) {
                        shared.logged.add("told " + o);
                    }

                    @Override
                    public CompletableFuture<Long> stored(boolean mute, String host) {
                        shared.logged.add("stored " + mute + " " + host);
                        return CompletableFuture.completedFuture(stored[0]);
                    }
                });
        s.step("loadshared", null);
        s.holds();
        s.banned("2a01:4f8:1:2a00:0:0:0:1");
        s.ban("10.3.0.4", -1, "by ipban command");
        s.ban("10.3.0.4", -1, "by ipban command");
        s.ban("10.3.0.2", -1, "by ipban command");
        s.ban("10.3.0.1", -1, "by ipban command");
        s.ban("10.3.0.1", 0, "by ipban command");
        s.ban("10.3.0.9", -1, "by ipban command");
        s.mute("10.3.0.3", 0, "by ipmute command");
        s.mute("10.3.0.5", 7_200_000, "by ipmute command");
        s.admit(1, "10.3.0.6");
        s.admit(2, "10.3.0.6");
        // A flood from a host banned already, for a while or for good, bans it no further.
        // A deliberate deviation (design §2, D-flood-ban-once).
        s.admit(3, "10.3.0.6");
        s.admit(4, "10.3.0.4");
        s.admit(5, "10.3.0.4");
        s.holds();
        s.reloadBans();
        s.holds();
        s.step("clearbans", s.f.clearAllIpBans());
        s.clearMutes();
        s.reloadMutes();
        s.holds();
        for (StaffOrder.IpSanctioned o : new StaffOrder.IpSanctioned[] {
                new StaffOrder.IpSanctioned(false, "10.4.0.1", -1, StaffOrder.Listed.ADDED, 5, 2),
                new StaffOrder.IpSanctioned(false, "10.4.0.1", -1, StaffOrder.Listed.ADDED, 6, 2),
                new StaffOrder.IpSanctioned(false, "10.4.0.2", 7_300_000, StaffOrder.Listed.UNTOUCHED, 8, 2),
                new StaffOrder.IpSanctioned(false, "10.4.0.3", -1, StaffOrder.Listed.ADDED, 7, 2),
                new StaffOrder.IpSanctioned(false, "10.4.0.4", -1, StaffOrder.Listed.ADDED, 0, 0),
                new StaffOrder.IpSanctioned(false, "10.4.0.1", 0, StaffOrder.Listed.REMOVED, 9, 3),
                new StaffOrder.IpSanctioned(true, "2a01:4f8:1:2a42::9", -1, StaffOrder.Listed.ADDED, 1, 3),
                new StaffOrder.IpSanctioned(true, "10.4.0.5", 7_300_000, StaffOrder.Listed.UNTOUCHED, 2, 3)}) {
            s.step("elsewhere", s.f.sanctionedElsewhere(o), o.mute(), o.host(), o.until(), o.list().name(), o.version());
        }
        s.holds();
        s.f.reloadedElsewhere(new StaffOrder.IpSanctionsReloaded(false, 9));
        s.step("reloadedelsewhere", null, false, 9);
        s.holds();
        s.f.reloadedElsewhere(new StaffOrder.IpSanctionsReloaded(false, 10));
        s.step("reloadedelsewhere", null, false, 10);
        s.holds();
        s.f.clearedElsewhere(new StaffOrder.IpSanctionsCleared(true, 2));
        s.step("clearedelsewhere", null, true, 2);
        s.holds();
        s.f.clearedElsewhere(new StaffOrder.IpSanctionsCleared(true, 3));
        s.step("clearedelsewhere", null, true, 3);
        s.holds();
        s.ban("10.4.0.6", 7_400_000, "by ipban command");
        for (long there : new long[] {0, -1, 7_300_000, 7_500_000}) {
            stored[0] = there;
            s.step("reach", s.f.heldForReach(false, "10.4.0.6").join(), false, "10.4.0.6", there);
            s.step("reach", s.f.heldForReach(true, "10.4.0.6").join(), true, "10.4.0.6", there);
        }

        // An account's wrong passwords from any hosts: past ten in five minutes, a next guess waits 30 s from the last
        // but from the host the account last logged in from, 127.0.0.1 or an admin's host, and the host's own guesses
        // hold all but an admin's account. A deliberate deviation (design §2, D-account-guesses).
        s = new Script(out, root, "accounts", Map.of("max_password_guesses_per_five_minutes", "3"));
        s.clock(1_000_000, 9_000_000);
        for (int i = 0; i < 9; i++) {
            s.accountGuess(77);
        }
        s.accountGuesses("10.5.0.1", 77, false, "10.5.0.9");
        s.accountGuess(77);
        s.accountGuesses("10.5.0.1", 77, false, "10.5.0.9");
        s.accountGuesses("10.5.0.9", 77, false, "10.5.0.9");
        s.accountGuesses("10.5.0.1", 77, true, "");
        s.accountGuesses("127.0.0.1", 77, false, "");
        s.admin("10.5.0.2");
        s.accountGuesses("10.5.0.2", 77, false, "");
        s.accountGuesses("10.5.0.1", 78, false, "");
        s.accountGuesses("10.5.0.1", PacketFilter.NO_ACCOUNT, false, "");
        s.clock(1_029_999, 9_029_999);
        s.accountGuesses("10.5.0.1", 77, false, "10.5.0.9");
        s.clock(1_030_000, 9_030_000);
        s.accountGuesses("10.5.0.1", 77, false, "10.5.0.9");
        s.accountGuess(77);
        s.accountGuesses("10.5.0.1", 77, false, "10.5.0.9");
        s.accounts();
        for (int i = 0; i < 3; i++) {
            s.guess("10.5.0.3");
        }
        s.accountGuesses("10.5.0.3", 78, false, "10.5.0.3");
        s.accountGuesses("10.5.0.3", 78, true, "10.5.0.3");
        s.clock(1_300_000, 9_300_000);
        s.accountGuesses("10.5.0.1", 77, false, "10.5.0.9");
        s.sweep();
        s.accounts();
        s.clock(1_330_000, 9_330_000);
        s.sweep();
        s.accounts();

        // A connection's packet times against a deque of boxed times.
        for (int seed = 0; seed < 8; seed++) {
            Random r = new Random(seed);
            PacketFilter.Times times = new PacketFilter.Times();
            ArrayDeque<Long> deque = new ArrayDeque<>();
            long now = 1_000_000;
            StringBuilder line = new StringBuilder("times\t").append(seed);
            for (int step = 0; step < 400; step++) {
                if (r.nextInt(8) == 0) {
                    now += r.nextInt(5) == 0 ? 2_000 : 640;
                }
                long t = seed % 4 == 0 && r.nextInt(50) == 0 ? now - r.nextInt(1_500) : now;
                int n = r.nextInt(6);
                for (int i = 0; i < n; i++) {
                    times.add(t);
                    deque.add(t);
                }
                long window = r.nextBoolean() ? 1_000 : 300_000;
                long at = now;
                deque.removeIf(x -> at - x >= window);
                int recent = times.recent(now, window);
                assertTrue(recent == deque.size(), "seed " + seed + ", step " + step);
                line.append('\t').append(t).append(' ').append(n).append(' ').append(now).append(' ').append(window).append(' ')
                        .append(recent);
            }
            out.append(line).append('\n');
        }
        check("filter.txt", out);
    }

    // ---- client addresses ----

    private static String address(InetAddress a) {
        return a == null ? "-" : a.getHostAddress();
    }

    private static void rules(StringBuilder out, String trusted, String headers, String proxy, boolean publicOnly, String local,
            String[][] requests, String[][] sessions) throws Exception {
        ClientAddresses r;
        try {
            r = ClientAddresses.of(trusted, headers, proxy, publicOnly, local);
        } catch (ConfigException e) {
            out.append(String.join("\t", "rules", text(trusted), text(headers), text(proxy), String.valueOf(publicOnly), text(local),
                    "refused", text(e.getMessage()))).append('\n');
            return;
        }
        out.append(String.join("\t", "rules", text(trusted), text(headers), text(proxy), String.valueOf(publicOnly), text(local), "ok",
                String.valueOf(r.trusted().size()), text(String.join(" ", r.headers())), r.proxyProtocol().name(),
                text(String.join("|", r.operatorLocal())), String.valueOf(r.on()))).append('\n');
        for (String[] q : requests) {
            InetAddress peer = InetAddress.ofLiteral(q[0]);
            Map<String, String> sent = new LinkedHashMap<>();
            StringBuilder given = new StringBuilder();
            for (int i = 1; i + 1 < q.length; i += 2) {
                sent.put(q[i], q[i + 1]);
                given.append('\t').append(text(q[i])).append('\t').append(text(q[i + 1]));
            }
            TrustedPeers.Resolved got = r.resolve(peer, sent::get);
            out.append("resolve\t").append(text(q[0])).append('\t').append(r.trusts(peer)).append('\t').append(r.admits(peer))
                    .append('\t').append(got instanceof TrustedPeers.Resolved.Client c ? "client\t" + c.address().getHostAddress()
                            : "refused\t" + text(((TrustedPeers.Resolved.Refused) got).why()))
                    .append(given).append('\n');
        }
        for (String[] q : sessions) {
            out.append(String.join("\t", "standing", text(q[0]), text(q[1]), r.standing(q[0], q[1]).name(),
                    String.valueOf(r.operatorLocal(q[1])))).append('\n');
        }
    }

    @Test
    void addresses() throws Exception {
        StringBuilder out = new StringBuilder();
        String[][] none = {};
        String[][] requests = {
                {"127.0.0.1"}, {"127.0.0.1", "cf-connecting-ip", "198.51.100.7"},
                {"127.0.0.1", "cf-connecting-ip", "198.51.100.7", "x-forwarded-for", "203.0.113.1"},
                {"127.0.0.1", "x-forwarded-for", "203.0.113.1"}, {"127.0.0.1", "cf-connecting-ip", "  "},
                {"127.0.0.1", "cf-connecting-ip", "\u2003", "x-forwarded-for", "5.6.7.8"},
                {"192.0.2.50", "cf-connecting-ip", "198.51.100.7"}, {"192.0.2.50", "cf-connecting-ip", "garbage"},
                {"127.0.0.1", "x-forwarded-for", "1.1.1.1, 198.51.100.7, 10.1.2.3"},
                {"127.0.0.1", "x-forwarded-for", "198.51.100.7,10.1.2.3,10.9.9.9"},
                {"127.0.0.1", "x-forwarded-for", "10.1.2.3, 10.9.9.9"}, {"127.0.0.1", "x-forwarded-for", "127.0.0.1"},
                {"127.0.0.1", "x-forwarded-for", "198.51.100.7:5123, 10.1.2.3"},
                {"::1", "x-forwarded-for", "2001:db8::7, fd00::2"},
                {"127.0.0.1", "x-forwarded-for", "[2001:db8:1:2:3:4:5:6]:443"},
                {"::1", "x-forwarded-for", "::ffff:198.51.100.7"}, {"2001:db8::9", "x-forwarded-for", "198.51.100.7"},
                {"127.0.0.1", "x-forwarded-for", "garbage, 198.51.100.7"}, {"127.0.0.1", "x-forwarded-for", "5.6.7.8,"},
                {"127.0.0.1", "x-forwarded-for", ",5.6.7.8"}, {"127.0.0.1", "x-forwarded-for", "\t5.6.7.8\u0001 , 10.0.0.1 "},
                {"127.0.0.1", "x-forwarded-for", "2a01:4f8:1:2:3:4:5:6"}, {"127.0.0.1", "x-forwarded-for", "10.1.2.3"},
                {"127.0.0.1", "x-forwarded-for", "192.168.1.5"}, {"127.0.0.1", "x-forwarded-for", "fd00::1"},
                {"127.0.0.1", "x-forwarded-for", "::ffff:10.1.2.3"}, {"10.200.0.1", "x-forwarded-for", "8.8.8.8"},
                {"fd12:3456::1", "x-forwarded-for", "8.8.8.8"}, {"fe80::1", "x-forwarded-for", "8.8.8.8"},
                {"192.168.1.5", "cf-connecting-ip", "5.6.7.8"}};
        for (String bad : new String[] {"garbage", "example.com", "198.51.100.7, ", "198.51.100.7,,", "198.51.100.300", "1.2.3.4:99999",
                "[2001:db8::1", "2001:db8::1:80:x", "unknown", "198.51.100.7 203.0.113.1", "127.1", "2130706433", "0x7f.0.0.1",
                "fe80::1%1", "fe80::1%eth0", "010.1.2.3", "a".repeat(200)}) {
            requests = Arrays.copyOf(requests, requests.length + 1);
            requests[requests.length - 1] = new String[] {"127.0.0.1", "cf-connecting-ip", bad};
        }
        String[][] sessions = {{"127.0.0.1", "Bot0001"}, {"0:0:0:0:0:0:0:1", "bot1500"}, {"192.168.1.5", "PROBE042"},
                {"10.0.0.9", "ops bot"}, {"10.0.0.9", "Ops_Bot"}, {"10.0.0.9", "  Ops_Bot  "}, {"127.0.0.1", "Bob"},
                {"127.0.0.1", "Ops Bot2"}, {"127.0.0.1", "NotBot1"}, {"fe80:0:0:0:0:0:0:1%eth0", "Bob"}, {"5.6.7.8", "Bob"},
                {"5.6.7.8", "Bot0001"}, {"127.0.0.1", "BOT\u0130"}, {"127.0.0.1", ""}, {"garbage", "Bot1"}};
        rules(out, "", "", "off", false, "", requests, sessions);
        rules(out, "127.0.0.1", "CF-Connecting-IP X-Forwarded-For", "off", false, "", requests, sessions);
        rules(out, "127.0.0.1 10.0.0.0/8", "X-Forwarded-For", "Optional", false, "", requests, sessions);
        rules(out, "::1 fd00::/8,127.0.0.1", "X-Forwarded-For", " required ", false, "", requests, sessions);
        rules(out, "127.0.0.1 ::1", "CF-Connecting-IP", "required", true, "Bot* Probe*, Ops_Bot", requests, sessions);
        rules(out, "127.0.0.1", "", "required", true, "", requests, sessions);
        rules(out, "", "", "", true, "Bot*\tPROBE*\n\u000bx", requests, sessions);
        rules(out, "192.168.4.0/22", "", "off", false, "", new String[][] {{"192.168.4.1"}, {"192.168.7.255"}, {"192.168.8.0"},
                {"192.168.3.255"}, {"::1"}}, none);
        rules(out, "0.0.0.0/0 ::/0", "", "off", false, "", new String[][] {{"192.0.2.50"}, {"::1"}, {"2a01::1"}}, none);
        rules(out, "10.0.0.0/7 2a01:4f8::/29 10.0.0.1/32 ::1/128 1.2.3.4/+8", "", "off", false, "", new String[][] {{"11.1.1.1"},
                {"12.0.0.0"}, {"2a01:4ff::1"}, {"2a01:500::1"}, {"1.9.9.9"}, {"2.0.0.0"}}, none);
        for (String[] bad : new String[][] {{"", "X-Forwarded-For", "off", "false", ""}, {"", "", "required", "false", ""},
                {"localhost", "", "off", "false", ""}, {"10.0.0.0/33", "", "off", "false", ""}, {"10.0.0.0/x", "", "off", "false", ""},
                {"10.0.0.0/-1", "", "off", "false", ""}, {"::/129", "", "off", "false", ""}, {"10.0.0.0/", "", "off", "false", ""},
                {"/8", "", "off", "false", ""}, {"127.0.0.1", "X-Forwarded:For", "off", "false", ""},
                {"127.0.0.1", "", "sometimes", "false", ""}, {"", "", "off", "false", "Bot*"}, {"", "", "off", "true", "*"},
                {"", "", "off", "true", "St*ress"}, {"", "", "off", "true", "**"}, {"", "", "off", "true", "thirteenchars"},
                {"", "", "off", "true", "thirteenchar**"}, {"", "", "off", "true", "twelve_chars thirteenchar*"},
                {"127.0.0.1", "X-Forwarded-F\u00f6r", "off", "false", ""}}) {
            rules(out, bad[0], bad[1], bad[2], bad[3].equals("true"), bad[4], none, none);
        }
        // The conf's keys.
        for (String[] conf : new String[][] {{}, {"public_clients_only", "yes"}, {"public_clients_only", " TRUE "},
                {"public_clients_only", "true", "operator_local_accounts", "Bot* Probe*, Ops_Bot"},
                {"operator_local_accounts", "Bot*"},
                {"trusted_proxies", "127.0.0.1/32 ::1", "client_address_headers", "CF-Connecting-IP", "proxy_protocol", "required"}}) {
            Map<String, String> keys = new LinkedHashMap<>();
            StringBuilder given = new StringBuilder();
            for (int i = 0; i < conf.length; i += 2) {
                keys.put(conf[i], conf[i + 1]);
                given.append('\t').append(conf[i]).append('\t').append(text(conf[i + 1]));
            }
            String got;
            try {
                ClientAddresses r = ClientAddresses.read(ConfSettings.empty().override(keys));
                got = "ok\t" + r.trusted().size() + "\t" + text(String.join(" ", r.headers())) + "\t" + r.proxyProtocol().name() + "\t"
                        + r.publicOnly() + "\t" + text(String.join("|", r.operatorLocal())) + "\t" + r.equals(ClientAddresses.NONE);
            } catch (ConfigException e) {
                got = "refused\t" + text(e.getMessage());
            }
            out.append("read\t").append(conf.length / 2).append(given).append('\t').append(got).append('\n');
        }
        // An address in each form a row, a header or a staff member holds one in.
        String[] forms = {"2a01:04f8:0001:0002::/64", "[2A01:4F8:1:2::99]:443", "/2a01:4f8:1:2:aa:bb:cc:dd", " /5.6.7.8:43594 ", "::1",
                "::ffff:5.6.7.8", "", "localhost", "5.6.7", "5.6.7.8/24", "fe80::1%eth0", "2a01::/x", "0.0.0.0", "::", "0:0:0:0:0:0:0:0",
                "127.0.0.1", "/127.0.0.1:5", "junk", "10.1.2.3", "192.168.1.5", "127.0.0.2", "fd00::1", "5.6.7.8",
                "5.6.7.8:1", "2a01:4f8:1:2ff:1:2:3:4", "2a01:4f8:1:2a17::", "5.6.7.8:", "5.6.7.8:0", "5.6.7.8:65535", "5.6.7.8:65536",
                "5.6.7.8:123456", "5.6.7.8:\u0663\u0664", "[::1]", "[::1]:80", "[::1]:", "[::1]x", "[]", "[5.6.7.8]:80", "::1:80",
                "2a01::/128", "2a01::/1280", "2a01::/", "2a01::/12/64", "\u20035.6.7.8\u2003", "\u00a05.6.7.8", "//5.6.7.8",
                "2A01:4F8::1", "1.1.1.1", "8.8.8.8", "100.63.255.255", "100.64.0.0", "100.127.255.255", "100.128.0.0", "172.15.255.255",
                "172.16.0.1", "172.31.255.255", "172.32.0.0", "192.167.255.255", "192.169.0.0", "223.255.255.255", "224.1.1.1",
                "240.0.0.1", "255.255.255.255", "169.254.169.254", "192.0.0.8", "192.0.2.1", "198.18.0.1", "198.51.100.7", "203.0.113.1",
                "2a01:4f8::1", "2606:4700::6810:84e5", "2001:0:53aa:64c::1", "2002:c000:204::1", "2001:4860:4860:0:0:0:0:0",
                "fc00::1", "fdff::1", "fe80::1", "fe80:0:0:0:0:0:0:1%2", "ff00::1", "2001:db8:1::1", "3fff::1", "3fff:1000::1",
                "2001:2::1", "2001:2:0:1::1", "64:ff9b::1.2.3.4", "::1.2.3.4", "4000::1", "1fff::1"};
        for (String f : forms) {
            InetAddress hop = ClientAddresses.hop(f);
            List<String> held = ClientAddresses.held(f);
            out.append(String.join("\t", "form", text(f), address(hop), text(ClientAddresses.canonical(f)),
                    text(ClientAddresses.sanctionKey(f)), String.valueOf(ClientAddresses.relatable(f, false)),
                    String.valueOf(ClientAddresses.relatable(f, true)), String.valueOf(ClientAddresses.isPublic(f)),
                    String.valueOf(held.size()), text(held.getFirst()), text(held.getLast()), text(PacketFilter.key(f)))).append('\n');
        }
        for (String[] pair : new String[][] {{"2a01:4f8:1:2a17::", "2a01:4f8:1:2a00:0:0:0:0"},
                {"2a01:4f8:1:2a17::", "2a01:4f8:1:2b00:0:0:0:0"}, {"5.6.7.8", "5.6.7.9"}, {"5.6.7.8:1", "/5.6.7.8"}, {"junk", "junk"},
                {"junk", "junk "}, {"junk", "5.6.7.8"}}) {
            out.append(String.join("\t", "same", text(pair[0]), text(pair[1]), String.valueOf(ClientAddresses.sameHold(pair[0], pair[1]))))
                    .append('\n');
        }
        check("addresses.txt", out);
    }
}
