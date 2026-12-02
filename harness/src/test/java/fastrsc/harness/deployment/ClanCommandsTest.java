package fastrsc.harness.deployment;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.server.login.RsaKeys;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.lang.reflect.Method;
import java.net.Socket;
import java.net.URL;
import java.net.URLClassLoader;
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
 * Content's clan and global-chat commands on one world on its own, live over sockets (RegularPlayer.java:499-580,
 * :624-675, :767-776): {@code ::claninvite} and {@code ::clanaccept}, clan chat over {@code ::c}, {@code ::joinclan}
 * refused and then let in, {@code ::clankick} and {@code ::g}. The world is the deployment jar's engine and content in a
 * class loader of their own, booted as a world on its own on a scratch database of an embedded Postgres.
 *
 * <p>Runs only with {@code -Pfastrsc.dataRoot=<data root> -Pfastrsc.deploymentJar=<fastrsc-deployment.jar>}.
 */
class ClanCommandsTest {

    private static final String PASSWORD = "password1";
    private static final String PREFIX = "@gre@System message:@whi@ ";

    @Test
    void clan_and_global_commands_on_one_world(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        String jarName = System.getProperty("fastrsc.deploymentJar");
        assumeTrue(root != null && jarName != null && Files.isDirectory(Path.of(root)) && Files.isRegularFile(Path.of(jarName)),
                "needs -Pfastrsc.dataRoot and -Pfastrsc.deploymentJar");
        Path dataRoot = Path.of(root);
        RsaKeys keys = RsaKeys.load(dataRoot);
        System.setProperty("log4j.shutdownHookEnabled", "false");
        System.setProperty("log4j2.disable.jmx", "true");
        try (LocalPostgres pg = LocalPostgres.start(); URLClassLoader loader = new URLClassLoader("clan-commands",
                new URL[] {Path.of(jarName).toUri().toURL()}, ClassLoader.getPlatformClassLoader())) {
            Class<?> host = loader.loadClass("fastrsc.server.WorldHost");
            Class<?> server = loader.loadClass("fastrsc.server.GameServer");
            Map<String, String> overrides = new TreeMap<>(Map.of("server_port", "0", "server_name", "commands",
                    "session_id_sender_timer", "0", "want_clans", "true", "want_global_rules_agreement", "false",
                    "store_host", pg.host(), "store_scratch", "true", "test_capability", "true",
                    "auto_create_accounts", "true", "auto_create_group_id", "10"));
            Object world = server.getMethod("boot", host, Path.class, String.class, Map.class, Path.class)
                    .invoke(null, host.getMethod("onItsOwn").invoke(null), dataRoot, "uranium.conf", overrides, dir.resolve("logs"));
            Method close = server.getMethod("close");
            try {
                server.getMethod("startLiveTicks").invoke(world);
                int port = (int) server.getMethod("port").invoke(world);
                scenario(port, keys);
            } finally {
                close.invoke(world);
            }
        }
    }

    private static void scenario(int port, RsaKeys keys) throws Exception {
        try (Client ann = new Client("ann", port, keys); Client bob = new Client("bob", port, keys);
                Client cy = new Client("cy", port, keys); Client dan = new Client("dan", port, keys)) {
            for (Client c : List.of(ann, bob, cy, dan)) {
                c.await(0, l -> l.equals("op 191"));
            }
            bob.send(111, (byte) 11, (byte) 0);
            ann.clan(0, "Greens", "GRN");
            ann.await(0, l -> l.equals("message 0: You have created clan: Greens"));

            int a = ann.mark();
            int b = bob.mark();
            ann.command("claninvite bob");
            List<String> got = ann.await(a, l -> l.equals("message 0: " + PREFIX + "bob has been invited into clan Greens"));
            assertTrue(got.contains("message 0: You have invited bob to your clan"), got.toString());
            got = bob.await(b, l -> l.equals("clan invitation from ann to Greens"));
            assertTrue(got.contains("message 0: ann has invited you to join clan: [@cla@Greens@whi@]"), got.toString());

            bob.command("clanaccept");
            bob.await(b, l -> l.equals("message 0: " + PREFIX + "You have joined clan Greens"));
            ann.await(a, l -> l.equals("message 9 from bob: @whi@[@cla@Greens@whi@] bob has joined the clan!"));

            // Clan chat over ::c: to every member, from the sender under its staff name; refused to one in no clan.
            a = ann.mark();
            b = bob.mark();
            int c = cy.mark();
            bob.command("c hello all");
            String line = "message 9 from bob: @whi@[@cla@Greens@whi@] @cya@bob:@whi@ hello all ";
            ann.await(a, l -> l.equals(line));
            bob.await(b, l -> l.equals(line));
            cy.command("c hi");
            cy.await(c, l -> l.equals("message 0: " + PREFIX + "You are not in a clan."));
            assertTrue(cy.since(c).stream().noneMatch(l -> l.contains("hello all")), cy.since(c).toString());

            // ::joinclan only while the clan's search setting is 0.
            cy.command("joinclan Greens");
            cy.await(c, l -> l.equals("message 0: " + PREFIX + "This clan is not accepting join requests"));
            ann.clan(7, 2, 0);
            ann.await(a, l -> l.startsWith("clan settings 110"));
            cy.command("joinclan greens");
            cy.await(c, l -> l.equals("message 0: You have joined Greens"));
            ann.await(a, l -> l.equals("message 9 from cy: @whi@[@cla@Greens@whi@] cy has joined the clan!"));

            // ::clankick tests the kick setting, 0, as the clan interface's kick does (design §2, U16; upstream asks
            // Clan.isAllowed(3), past the three settings, and throws: Clan.java:18, :219, RegularPlayer.java:565).
            a = ann.mark();
            b = bob.mark();
            c = cy.mark();
            ann.command("clankick");
            ann.await(a, l -> l.equals("message 0: " + PREFIX + " Invalid Syntax: ::CLANKICK [name]"));
            ann.command("clankick cy");
            ann.await(a, l -> l.equals("message 0: " + PREFIX + "cy has been kicked from clan Greens"));
            cy.await(c, l -> l.equals("message 0: " + PREFIX + "You have been kicked from clan Greens"));
            ann.clan(8);
            got = ann.await(a, l -> l.startsWith("clan list"));
            assertTrue(got.contains("clan list #1 Greens <GRN> 2 members, search 0"), got.toString());
            ann.command("c after the kick");
            String after = "message 9 from ann: @whi@[@cla@Greens@whi@] @cya@ann:@whi@ after the kick ";
            ann.await(a, l -> l.equals(after));
            bob.await(b, l -> l.equals(after));
            assertTrue(cy.since(c).stream().noneMatch(l -> l.contains("after the kick")), cy.since(c).toString());

            // ::g on a world with the global friend: to every player, the sender's line its own.
            int d = dan.mark();
            a = ann.mark();
            dan.command("g hello world");
            String global = "message 3: @cya@Global$@ora@[@gre@dan@ora@]: @cya@Hello world ";
            dan.await(d, l -> l.equals(global));
            ann.await(a, l -> l.equals(global));
            assertEquals(1, ann.since(a).stream().filter(global::equals).count(), ann.since(a).toString());
        }
    }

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
            out.write(login(name, keys));
            out.flush();
            int answer = in.read();
            assertEquals(0x40, answer & 0x40, name + "'s login");
            Thread.ofVirtual().start(() -> {
                try {
                    while (true) {
                        int length = in.readUnsignedShort();
                        byte[] f = new byte[length - 2];
                        in.readFully(f);
                        String line = line(f[0] & 0xff, java.util.Arrays.copyOfRange(f, 1, f.length));
                        synchronized (lines) {
                            lines.add(line);
                        }
                    }
                } catch (IOException e) {
                    synchronized (lines) {
                        lines.add("closed: " + e);
                    }
                }
            });
        }

        /** The custom client's login (LoginPacketHandler.java:476-535): the password and details in RSA blocks. */
        private static byte[] login(String name, RsaKeys keys) throws IOException {
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            java.io.DataOutputStream d = new java.io.DataOutputStream(b);
            d.writeByte(0);
            d.writeInt(Player.CUSTOM_CLIENT);
            d.write((name + "\n").getBytes(StandardCharsets.ISO_8859_1));
            d.writeByte(1);
            for (String block : List.of(String.format("%-20s", PASSWORD), "test client")) {
                byte[] rsa = new java.math.BigInteger(1, block.getBytes(StandardCharsets.ISO_8859_1)).modPow(keys.exponent(), keys.modulus())
                        .toByteArray();
                d.writeShort(rsa.length);
                d.write(rsa);
            }
            d.writeLong(0);
            return Player.frame(0, b.toByteArray());
        }

        /** Server messages by type, boxes and the clan packets as text; any other frame by its opcode. */
        private static String line(int opcode, byte[] p) {
            return switch (opcode) {
                case 131 -> {
                    List<String> s = strings(p, 6);
                    yield "message " + (p[4] & 0xff) + ((p[5] & 1) == 0 ? "" : " from " + s.get(1)) + ": " + s.get(0);
                }
                case 89, 222 -> (opcode == 89 ? "box: " : "big box: ") + strings(p, 0).get(0);
                case 112 -> switch (p[0]) {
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
                    default -> "clan " + p[0];
                };
                default -> "op " + opcode;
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
            out.write(Player.frame(opcode, payload));
            out.flush();
        }

        /** 38: a command, without its {@code ::}. */
        void command(String text) throws IOException {
            send(38, text.getBytes(StandardCharsets.ISO_8859_1));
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

        int mark() {
            synchronized (lines) {
                return lines.size();
            }
        }

        List<String> since(int from) {
            synchronized (lines) {
                return List.copyOf(lines.subList(from, lines.size()));
            }
        }

        /** Waits for the lines from {@code from} on to hold one matching {@code what}, and returns those lines. */
        List<String> await(int from, Predicate<String> what) throws InterruptedException {
            long deadline = System.nanoTime() + 15_000_000_000L;
            while (System.nanoTime() < deadline) {
                List<String> since = since(from);
                if (since.stream().anyMatch(what)) {
                    return since;
                }
                Thread.sleep(20);
            }
            throw new AssertionError(name + " never got it; since " + from + ": " + since(from).stream().filter(l -> !l.startsWith("op "))
                    .toList());
        }

        @Override
        public void close() throws IOException {
            socket.close();
        }
    }
}
