package fastrsc.tools.rerecord;

import fastrsc.harness.recording.Meta;
import fastrsc.harness.replay.Boot;
import fastrsc.harness.replay.TargetServer;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.math.BigInteger;
import java.net.Socket;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.Consumer;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.node.ObjectNode;

/**
 * Hostile and broken clients against a reference jar, which records each session itself ({@code EmbeddedServer.recordTo}),
 * so that {@code rrec verify} holds fastrsc to the reference's answer byte for byte. Each scenario is one recording: custom
 * clients log in to accounts the boot creates ({@code auto_create_accounts}), are set up with {@code ::testreset} and made
 * ordinary players, then send well-formed packets carrying hostile values, and sequences across ticks (races, logouts in
 * the middle of a trade). The boot is a base recording's: its data root, conf and settings. {@code --data-root} boots the
 * reference jar's own data root instead, the base root's RSA pair in it, as {@link Rerecord} takes it ({@link
 * Rerecord#dataRoot}): the base's root holds the base jar's {@code plugins.jar}, so on another jar the plugins would stay
 * the base's.
 *
 * <p>usage: Hostile [--data-root &lt;dir&gt;] &lt;base.rrec&gt; &lt;reference.jar&gt; &lt;out dir&gt; &lt;log dir&gt;
 * [scenario...]
 */
public final class Hostile {

    private static final long TICK_TIMEOUT_MS = 60_000;
    private static final long ACCEPT_TIMEOUT_MS = 10_000;
    private static final int CUSTOM_CLIENT = 10010;
    private static final String PASSWORD = "hostile";

    /**
     * The custom client's limits block after the login's uid, as the 10010 client sends it (LoginPacketHandler.java:509-535),
     * its map hash and Android flag: a Uranium bot's login, so the reference takes the same client limitations.
     */
    private static final String LIMITS = "022f00000638000003430000050f000d002f11000500360018000000d50100060000002a000000090000"
            + "000e00630000002504147fffffff36330a00";

    private Hostile() {}

    public static void main(String[] args) throws Exception {
        Rerecord.Args parsed = Rerecord.Args.of(args);
        String[] a = parsed.rest();
        Path base = Path.of(a[0]);
        Path jar = Path.of(a[1]);
        Path outDir = Files.createDirectories(Path.of(a[2]));
        Path logDir = Files.createDirectories(Path.of(a[3]));
        Map<String, Consumer<Driver>> all = Scenarios.all();
        List<String> names = new ArrayList<>();
        for (int i = 4; i < a.length; i++) {
            names.add(a[i]);
        }
        if (names.isEmpty()) {
            names.addAll(all.keySet());
        }
        System.setProperty("openrsc.record", "true");
        System.setProperty("openrsc.record.digest", "true");
        Meta meta = fastrsc.harness.recording.Recording.scan(base).meta();
        Path dataRoot = Rerecord.dataRoot(Path.of(meta.dataRootPath()), parsed.dataRoot());
        Client235.Rsa rsa = Client235.Rsa.load(dataRoot);
        int failed = 0;
        for (String name : names) {
            Consumer<Driver> scenario = all.get(name);
            if (scenario == null) {
                throw new IllegalArgumentException("no scenario " + name + "; there are " + all.keySet());
            }
            Path out = outDir.resolve("Hostile#" + name + ".rrec");
            try {
                run(meta, dataRoot, jar, rsa, out, logDir.resolve(name), "Hostile", name, Map.of(), scenario);
                System.out.println("RECORDED " + out);
            } catch (RuntimeException e) {
                failed++;
                System.out.println("FAILED " + name + ": " + e);
                e.printStackTrace(System.out);
            }
        }
        System.exit(failed == 0 ? 0 : 1);
    }

    /** One recording of {@code scenario}, tested as {@code <prefix>#<name>}, with {@code extra} over the boot's overrides. */
    static void run(Meta meta, Path dataRoot, Path jar, Client235.Rsa rsa, Path out, Path logDir, String prefix, String name,
            Map<String, String> extra, Consumer<Driver> scenario) throws Exception {
        Files.createDirectories(logDir);
        Boot boot = Boot.plan(meta, dataRoot, logDir.resolve("confs"), true, Boot.Place.here());
        if (boot.refusal() != null) {
            throw new IllegalStateException(boot.refusal());
        }
        Map<String, String> overrides = new TreeMap<>(boot.overrides());
        overrides.putAll(extra);
        TargetServer target = TargetServer.load(jar, dataRoot, logDir, prefix.toLowerCase() + "-" + name);
        target.start(boot.conf(), overrides);
        Object handle = handle(target);
        Method recordTo = handle.getClass().getMethod("recordTo", String.class, String.class);
        ObjectNode label = Meta.JSON.createObjectNode();
        label.put("test", prefix + "#" + name);
        label.put("world", meta.leaseField("world"));
        label.put("kind", meta.leaseField("kind"));
        label.put("seed", name.hashCode());
        label.put("sequence", 0);
        label.put("source", prefix.toLowerCase());
        if (!extra.isEmpty()) {
            label.put("overrides", new TreeMap<>(extra).toString());
        }
        recordTo.invoke(handle, out.toString(), label.toString());
        target.hostExclusive(true);
        target.seed(name.hashCode());
        Driver d = new Driver(target, rsa, handle);
        try {
            scenario.accept(d);
            d.finish();
        } finally {
            String summary = (String) recordTo.invoke(handle, null, "{\"status\":\"passed\"}");
            System.out.println("SUMMARY " + name + " " + summary);
            d.closeAll();
            target.stop();
            target.close();
        }
    }

    private static Object handle(TargetServer target) throws ReflectiveOperationException {
        Field f = TargetServer.class.getDeclaredField("handle");
        f.setAccessible(true);
        return f.get(target);
    }

    /** A custom client's frame: a u16 length counting the opcode, the opcode, the payload (RSCProtocolDecoder.java:325-340). */
    static byte[] frame(int opcode, byte[] payload) {
        byte[] out = new byte[3 + payload.length];
        int length = payload.length + 1;
        out[0] = (byte) (length >> 8);
        out[1] = (byte) length;
        out[2] = (byte) opcode;
        System.arraycopy(payload, 0, out, 3, payload.length);
        return out;
    }

    /** Big-endian fields, as {@code Packet}'s readers take them. */
    static final class Payload {
        private final ByteArrayOutputStream b = new ByteArrayOutputStream();

        Payload u8(int v) {
            b.write(v);
            return this;
        }

        Payload u16(int v) {
            b.write(v >> 8);
            b.write(v);
            return this;
        }

        Payload i32(int v) {
            return u16(v >>> 16).u16(v & 0xFFFF);
        }

        Payload i64(long v) {
            return i32((int) (v >>> 32)).i32((int) v);
        }

        Payload line(String s) {
            b.writeBytes(s.getBytes(StandardCharsets.ISO_8859_1));
            b.write('\n');
            return this;
        }

        Payload bytes(byte[] v) {
            b.writeBytes(v);
            return this;
        }

        byte[] done() {
            return b.toByteArray();
        }
    }

    static Payload p() {
        return new Payload();
    }

    /** The scripted clients of one scenario, ticked in lockstep. */
    static final class Driver {
        final TargetServer target;
        final Client235.Rsa rsa;
        final Object handle;
        final List<Client> clients = new ArrayList<>();
        /** The limits block the custom logins send, {@link #LIMITS} unless a scenario names another. */
        String limits = LIMITS;
        long ticks;

        Driver(TargetServer target, Client235.Rsa rsa, Object handle) {
            this.target = target;
            this.rsa = rsa;
            this.handle = handle;
        }

        /** Whether the reference has the player in its world list, by username as the world spells it. */
        @SuppressWarnings("unchecked")
        boolean online(String username) {
            try {
                List<String> names = (List<String>) handle.getClass().getMethod("players").invoke(handle);
                return names.stream().anyMatch(n -> n.equalsIgnoreCase(username));
            } catch (ReflectiveOperationException e) {
                throw new IllegalStateException(e);
            }
        }

        /**
         * The client, or, when the server has let it go (a handler that threw upstream asks the player to leave,
         * PayloadProcessorManager.java:166-168), the same account logged in again on a new connection with the same setup.
         */
        Client alive(Client c) {
            if (!c.ended && !c.closed && online(c.username)) {
                return c;
            }
            for (int i = 0; i < 20 && online(c.username); i++) {
                tick();
            }
            c.close();
            tick();
            return loginAs(c.username, c.setup, c.group);
        }

        void tick() {
            if (!target.tickOnce(TICK_TIMEOUT_MS)) {
                throw new IllegalStateException("tick " + ticks + " did not run");
            }
            ticks++;
        }

        void tick(int n) {
            for (int i = 0; i < n; i++) {
                tick();
            }
        }

        /**
         * A custom client in: its login (LoginPacketHandler.java:473-534), the privacy settings and a {@code ::testreset}
         * as a bot sends them, then the setup's group so it plays as an ordinary player (10, a user).
         */
        Client login(String username, String setup) {
            return loginAs(username, setup, 10);
        }

        /** {@link #login} into an upstream group (Group.java:8-16): staff for the staff scenarios. */
        Client loginAs(String username, String setup, int group) {
            Client c = open(false);
            c.write(frame(0, loginPayload(username)));
            tick();
            try {
                int response = c.response.get(TICK_TIMEOUT_MS, TimeUnit.MILLISECONDS);
                if ((response & 0x40) == 0) {
                    throw new IllegalStateException(username + " refused: " + response);
                }
            } catch (java.util.concurrent.ExecutionException | java.util.concurrent.TimeoutException | InterruptedException e) {
                throw new IllegalStateException(username + ": no login response", e);
            }
            c.username = username;
            c.setup = setup;
            c.group = group;
            tick();
            c.send(64, p().u8(0).u8(0).u8(0).u8(0).done());
            String json = setup.isEmpty() ? "{\"reset\":true}" : "{\"reset\":true," + setup + "}";
            c.command("testreset " + json);
            tick(2);
            c.command("testreset {\"reset\":false,\"group\":" + group + "}");
            tick(2);
            if (c.ended) {
                throw new IllegalStateException(username + ": the server closed the connection during the setup");
            }
            audit("after " + username + "'s setup");
            return c;
        }

        /**
         * A client of 69 in (LoginPacketHandler.java:403-465): its login on the tick its connection opens, so the server sends
         * no session id (RSCSessionIdSender.java:26-44), then the setup as a {@code ::testreset} in chat, the commands' form
         * there (Payload69Parser.java:246-263), and the group.
         */
        Client login69(String username, String setup, int group) {
            Client c = open(true);
            c.retro = true;
            c.write(Client69.frame(Client69.LOGIN, Client69.loginPayload(69, username, PASSWORD)));
            tick();
            try {
                int response = c.response.get(TICK_TIMEOUT_MS, TimeUnit.MILLISECONDS);
                if (response != 0 && response != 1) {
                    throw new IllegalStateException(username + " refused: " + response);
                }
            } catch (java.util.concurrent.ExecutionException | java.util.concurrent.TimeoutException | InterruptedException e) {
                throw new IllegalStateException(username + ": no login response", e);
            }
            c.username = username;
            c.setup = setup;
            tick();
            String json = setup.isEmpty() ? "{\"reset\":true}" : "{\"reset\":true," + setup + "}";
            c.command("testreset " + json);
            tick(2);
            if (group != 1) {
                c.command("testreset {\"reset\":false,\"group\":" + group + "}");
                tick(2);
            }
            if (c.ended) {
                throw new IllegalStateException(username + ": the server closed the connection during the setup");
            }
            return c;
        }

        /**
         * A login the server may refuse: the login response byte (LoginResponse), or -1 for none; the connection is closed
         * after, whatever the answer, and a player let in is left for the server to log out.
         */
        int attempt(String username) {
            Client c = open(false);
            c.write(frame(0, loginPayload(username)));
            tick();
            int response;
            try {
                response = c.response.get(TICK_TIMEOUT_MS, TimeUnit.MILLISECONDS);
            } catch (java.util.concurrent.ExecutionException | java.util.concurrent.TimeoutException | InterruptedException e) {
                response = -1;
            }
            System.out.println("ATTEMPT " + username + " " + response);
            c.close();
            tick();
            return response;
        }

        /**
         * A connection, accepted, its output drained on a thread of its own and its login response kept: the byte after the
         * custom client's session id, or a 69 client's code after the {@code 00 00} its login is answered with first
         * (LoginPacketHandler.java:429-438).
         */
        Client open(boolean retro) {
            try {
                Socket s = new Socket("127.0.0.1", target.port());
                s.setTcpNoDelay(true);
                int ordinal = target.awaitAccepted(s.getLocalPort(), ACCEPT_TIMEOUT_MS);
                if (ordinal < 0) {
                    throw new IllegalStateException("not accepted");
                }
                Client c = new Client(this, s, ordinal);
                clients.add(c);
                Thread.ofVirtual().start(() -> {
                    try {
                        InputStream in = s.getInputStream();
                        byte[] id = in.readNBytes(retro ? 2 : 4);
                        int r = in.read();
                        if (id.length == (retro ? 2 : 4) && r >= 0) {
                            c.response.complete(r);
                        }
                        byte[] buf = new byte[8192];
                        for (int n; (n = in.read(buf)) >= 0; ) {
                            c.received.addAndGet(n);
                        }
                    } catch (IOException e) {
                        // closed
                    } finally {
                        c.response.completeExceptionally(new IOException("closed"));
                        c.ended = true;
                    }
                });
                return c;
            } catch (IOException e) {
                throw new IllegalStateException(e);
            }
        }

        private byte[] loginPayload(String username) {
            byte[] padded = String.format("%-20s", PASSWORD).getBytes(StandardCharsets.ISO_8859_1);
            byte[] block = new BigInteger(1, padded).modPow(rsa.pub().getPublicExponent(), rsa.pub().getModulus()).toByteArray();
            byte[] details = new BigInteger(1, "hostile client".getBytes(StandardCharsets.ISO_8859_1))
                    .modPow(rsa.pub().getPublicExponent(), rsa.pub().getModulus()).toByteArray();
            return p().u8(0).i32(CUSTOM_CLIENT).line(username).u8(1).u16(block.length).bytes(block).u16(details.length).bytes(details)
                    .i64(0).bytes(HexFormat.of().parseHex(limits)).done();
        }

        /** The NPC of {@code id} nearest to ({@code x}, {@code y}), by the reference's dump: its server index, or -1. */
        int npc(int id, int x, int y) {
            JsonNode npcs = Meta.JSON.readTree(target.dump()).path("categories").path("npcs");
            int best = -1;
            int bestDistance = Integer.MAX_VALUE;
            for (JsonNode n : npcs) {
                if (n.path("id").asInt() != id || n.path("removed").asBoolean()) {
                    continue;
                }
                int d = Math.max(Math.abs(n.path("x").asInt() - x), Math.abs(n.path("y").asInt() - y));
                if (d < bestDistance) {
                    bestDistance = d;
                    best = n.path("key").asInt();
                }
            }
            return best;
        }

        /**
         * One line of what every player carries and banks and what lies on the ground near Lumbridge, from the reference's
         * dump, by item id: what a scenario's items add up to before and after, so a dupe or a loss shows.
         */
        void audit(String when) {
            JsonNode c = Meta.JSON.readTree(target.dump()).path("categories");
            StringBuilder b = new StringBuilder("AUDIT " + when);
            for (String category : new String[] {"players.inv", "players.bank"}) {
                for (JsonNode p : c.path(category)) {
                    Map<Integer, Long> t = new TreeMap<>();
                    for (JsonNode slot : p.path("slots")) {
                        t.merge(slot.path("id").asInt(), slot.path("amount").asLong(), Long::sum);
                    }
                    b.append(" | ").append(category.substring(8)).append(' ').append(p.path("key").asString()).append(' ').append(t);
                }
            }
            Map<Integer, Long> ground = new TreeMap<>();
            for (JsonNode tile : c.path("ground")) {
                if (Math.abs(tile.path("x").asInt() - 122) <= 20 && Math.abs(tile.path("y").asInt() - 647) <= 20) {
                    for (JsonNode item : tile.path("items")) {
                        ground.merge(item.path("id").asInt(), item.path("amount").asLong(), Long::sum);
                    }
                }
            }
            b.append(" | ground ").append(ground);
            System.out.println(b);
        }

        /** Logs every client out that is still in, then lets the server finish with them. */
        void finish() {
            audit("end");
            for (Client c : clients) {
                if (c.username != null && !c.closed && !c.ended) {
                    c.logout();
                }
            }
            tick(4);
            for (Client c : clients) {
                c.close();
            }
            tick(4);
        }

        void closeAll() {
            for (Client c : clients) {
                try {
                    c.socket.close();
                } catch (IOException e) {
                    // closing anyway
                }
            }
        }
    }

    /** One scripted connection. */
    static final class Client {
        final Driver driver;
        final Socket socket;
        final int ordinal;
        final CompletableFuture<Integer> response = new CompletableFuture<>();
        final AtomicLong received = new AtomicLong();
        String username;
        String setup;
        boolean retro;
        int group = 10;
        long written;
        volatile boolean ended;
        boolean closed;

        Client(Driver driver, Socket socket, int ordinal) {
            this.driver = driver;
            this.socket = socket;
            this.ordinal = ordinal;
        }

        void write(byte[] bytes) {
            if (closed || ended) {
                return;
            }
            try {
                socket.getOutputStream().write(bytes);
                socket.getOutputStream().flush();
                written += bytes.length;
                driver.target.wroteOn(socket.getLocalPort(), written);
            } catch (IOException e) {
                close();
            }
        }

        void send(int opcode, byte[] payload) {
            write(frame(opcode, payload));
        }

        void command(String command) {
            if (retro) {
                write(Client69.frame(Client69.op("CHAT_MESSAGE"),
                        ("::" + command).getBytes(StandardCharsets.ISO_8859_1)));
            } else {
                send(38, p().line(command).done());
            }
        }

        /** Public chat, enciphered as the custom client writes it (PayloadCustomParser.java:508-511). */
        void chat(String message) {
            send(216, fastrsc.server.protocol.ChatCipher.encode(message));
        }

        /** A logout request; a 69 client's confirmation, its family having no request (Logout.java:12-21). */
        void logout() {
            if (retro) {
                write(Client69.frame(Client69.op("CONFIRM_LOGOUT"), new byte[0]));
            } else {
                send(102, new byte[0]);
            }
        }

        void close() {
            if (closed) {
                return;
            }
            closed = true;
            try {
                socket.close();
            } catch (IOException e) {
                // closing anyway
            }
            driver.target.closedOn(socket.getLocalPort());
        }
    }

    /** A map that keeps the order scenarios are named in. */
    static <V> Map<String, V> ordered() {
        return new LinkedHashMap<>();
    }

    static byte[] be(int... shorts) {
        ByteBuffer b = ByteBuffer.allocate(shorts.length * 2);
        for (int s : shorts) {
            b.putShort((short) s);
        }
        return b.array();
    }
}
