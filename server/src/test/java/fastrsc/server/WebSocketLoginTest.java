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
import fastrsc.server.net.WebSocketClient;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.math.BigInteger;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A custom client and a 235 client logging in over TCP, over {@code ws://} and over {@code wss://} on one live world:
 * the same answer, and for the custom client the same packets of the join, in the same order. Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class WebSocketLoginTest {

    private static final String PASSWORD = "password1";

    /** One connection's two directions, whatever carries them. */
    private interface Pipe extends AutoCloseable {
        void send(byte[] b) throws IOException;

        InputStream in();

        @Override
        void close() throws IOException;
    }

    @Test
    void custom_and_235_clients_log_in_over_every_transport(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String[] names = {"t1", "w1", "s1", "t2", "w2", "s2"};
        GameServer server = boot(dir, dataRoot, names);
        RsaKeys keys = RsaKeys.load(dataRoot);
        try {
            server.startLiveTicks();
            assertTrue(server.webSocketPort() > 0, "the WebSocket listener started");
            List<List<Integer>> joins = new ArrayList<>();
            for (int i = 0; i < 3; i++) {
                try (Pipe p = pipe(server, i)) {
                    p.in().readNBytes(4);
                    byte[] password = LoginPacketTest.passwordBlock(String.format("%-20s", PASSWORD), keys);
                    p.send(LoginPacketTest.login(names[i], password, LoginPacketTest.details(keys), 8, new byte[0]));
                    int answer = p.in().read();
                    assertEquals(0x40, answer & 0x40, names[i] + "'s login answered " + answer);
                    joins.add(customJoin(p.in()));
                }
            }
            assertEquals(joins.get(0), joins.get(1), "ws:// as TCP");
            assertEquals(joins.get(0), joins.get(2), "wss:// as TCP");
            assertEquals(19, joins.get(0).get(0), "the server configs first");
            for (int i = 0; i < 3; i++) {
                try (Pipe p = pipe(server, i)) {
                    p.in().readNBytes(4);
                    p.send(frame235(0, login235(keys, names[3 + i])));
                    int answer = p.in().read();
                    assertEquals(0x40, answer & 0x40, names[3 + i] + "'s login answered " + answer);
                    assertTrue(p.in().readNBytes(16).length == 16, "the join's packets follow");
                }
            }
        } finally {
            server.close();
        }
    }

    /**
     * A custom and a 235 client over plain TCP, read and written by the game port's shards, in the world at once beside a
     * custom client over {@code ws://} and a 235 client over {@code wss://} on their own threads: each walks off the spawn
     * tile, and each is sent its player update every tick meanwhile.
     */
    @Test
    void tcp_clients_play_beside_ws_and_wss_clients_at_once(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String[] names = {"tc", "t5", "wc", "s5"};
        int[] transports = {0, 0, 1, 2};
        boolean[] rev235 = {false, true, false, true};
        int[][] to = {{118, 648}, {122, 648}, {120, 646}, {120, 650}};
        GameServer server = boot(dir, dataRoot, names);
        RsaKeys keys = RsaKeys.load(dataRoot);
        List<Pipe> pipes = new ArrayList<>();
        try {
            server.startLiveTicks();
            java.util.concurrent.atomic.AtomicInteger[] updates = new java.util.concurrent.atomic.AtomicInteger[names.length];
            for (int i = 0; i < names.length; i++) {
                Pipe p = pipe(server, transports[i]);
                pipes.add(p);
                p.in().readNBytes(4);
                if (rev235[i]) {
                    p.send(frame235(0, login235(keys, names[i])));
                } else {
                    byte[] password = LoginPacketTest.passwordBlock(String.format("%-20s", PASSWORD), keys);
                    p.send(LoginPacketTest.login(names[i], password, LoginPacketTest.details(keys), 8, new byte[0]));
                }
                int answer = p.in().read();
                assertEquals(0x40, answer & 0x40, names[i] + "'s login answered " + answer);
                java.util.concurrent.atomic.AtomicInteger n = new java.util.concurrent.atomic.AtomicInteger();
                updates[i] = n;
                boolean authentic = rev235[i];
                fastrsc.server.protocol.Isaac out = authentic ? new fastrsc.server.protocol.Isaac(isaacKeys(names[i])) : null;
                Thread.ofPlatform().daemon().start(() -> {
                    try {
                        DataInputStream d = new DataInputStream(p.in());
                        while (true) {
                            int opcode = authentic ? authenticOpcode(d, out) : customOpcode(d);
                            if (opcode == 191) {
                                n.incrementAndGet();
                            }
                        }
                    } catch (IOException e) {
                        // closed at the end
                    }
                });
            }
            for (String name : names) {
                LiveWorld.waitFor(() -> at(server, name) != null, name + " in the world");
            }
            for (int i = 0; i < names.length; i++) {
                byte[] walk = ByteBuffer.allocate(4).putShort((short) to[i][0]).putShort((short) to[i][1]).array();
                if (rev235[i]) {
                    pipes.get(i).send(frame235(new fastrsc.server.protocol.Isaac(isaacKeys(names[i])).encode(187), walk));
                } else {
                    pipes.get(i).send(LiveLoadTest.frame(187, walk));
                }
            }
            int[] counted = new int[names.length];
            for (int i = 0; i < names.length; i++) {
                counted[i] = updates[i].get();
            }
            long from = server.call(() -> server.world().tick(), 10_000);
            for (int i = 0; i < names.length; i++) {
                int[] dest = to[i];
                String name = names[i];
                LiveWorld.waitFor(() -> java.util.Arrays.equals(at(server, name), dest), name + " walked to " + dest[0] + "," + dest[1]);
            }
            LiveWorld.waitFor(() -> server.call(() -> server.world().tick(), 10_000) >= from + 6, "six ticks");
            for (int i = 0; i < names.length; i++) {
                assertTrue(updates[i].get() - counted[i] >= 5, names[i] + " was sent a player update a tick: "
                        + (updates[i].get() - counted[i]));
            }
        } finally {
            for (Pipe p : pipes) {
                p.close();
            }
            server.close();
        }
    }

    /** The keys {@link #login235} gives a name's ciphers. */
    private static int[] isaacKeys(String username) {
        return new int[] {0x11223344, -2, 0x7fffffff, username.hashCode()};
    }

    /** The next custom frame's opcode, the rest of it read past. */
    private static int customOpcode(DataInputStream d) throws IOException {
        int length = d.readUnsignedShort();
        int opcode = d.readUnsignedByte();
        d.readNBytes(length - 3);
        return opcode;
    }

    /** The next authentic frame's opcode, deciphered, the rest of it read past ({@code Outbox}'s framing). */
    private static int authenticOpcode(DataInputStream d, fastrsc.server.protocol.Isaac cipher) throws IOException {
        int b0 = d.readUnsignedByte();
        int sent;
        if (b0 >= 160) {
            int length = (b0 - 160) * 256 + d.readUnsignedByte();
            sent = d.readUnsignedByte();
            d.readNBytes(length - 1);
        } else if (b0 == 1) {
            sent = d.readUnsignedByte();
        } else {
            d.readUnsignedByte();
            sent = d.readUnsignedByte();
            d.readNBytes(b0 - 2);
        }
        return cipher.decode(sent);
    }

    /** The tile of the logged-in player of that name, null for none. */
    private static int[] at(GameServer server, String name) throws Exception {
        return server.call(() -> {
            fastrsc.server.model.player.Player p = server.world().onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
            return p != null && p.loggedIn ? new int[] {p.x, p.y} : null;
        }, 10_000);
    }

    /** The custom frames after the answer up to the first NPC update, the end of the join's view (u16 length counting itself). */
    private static List<Integer> customJoin(InputStream in) throws IOException {
        DataInputStream d = new DataInputStream(in);
        List<Integer> opcodes = new ArrayList<>();
        while (true) {
            int length = d.readUnsignedShort();
            int opcode = d.readUnsignedByte();
            d.readNBytes(length - 3);
            opcodes.add(opcode);
            if (opcode == 79) {
                return opcodes;
            }
        }
    }

    private static Pipe pipe(GameServer server, int transport) throws Exception {
        if (transport == 0) {
            Socket s = new Socket("127.0.0.1", server.port());
            s.setSoTimeout(15_000);
            return new Pipe() {
                public void send(byte[] b) throws IOException {
                    s.getOutputStream().write(b);
                    s.getOutputStream().flush();
                }

                public InputStream in() {
                    try {
                        return s.getInputStream();
                    } catch (IOException e) {
                        throw new IllegalStateException(e);
                    }
                }

                public void close() throws IOException {
                    s.close();
                }
            };
        }
        WebSocketClient c = new WebSocketClient(server.webSocketPort(), transport == 2);
        assertEquals(101, c.upgrade(WebSocketClient.key(), "permessage-deflate"));
        InputStream frames = new InputStream() {
            byte[] payload = new byte[0];
            int at;

            @Override
            public int read() throws IOException {
                while (at >= payload.length) {
                    WebSocketClient.Frame f = c.read();
                    if (f == null) {
                        return -1;
                    }
                    payload = f.payload();
                    at = 0;
                }
                return payload[at++] & 0xFF;
            }
        };
        return new Pipe() {
            public void send(byte[] b) throws IOException {
                c.send(2, b);
            }

            public InputStream in() {
                return frames;
            }

            public void close() throws IOException {
                c.close();
            }
        };
    }

    /** An authentic frame (RSCProtocolDecoder.java:38-146): the length with the opcode, below 160 the payload's last byte first. */
    private static byte[] frame235(int opcode, byte[] payload) {
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        int length = payload.length + 1;
        if (length >= 160) {
            o.write(length / 256 + 160);
            o.write(length & 0xFF);
            o.write(opcode);
            o.writeBytes(payload);
        } else {
            o.write(length);
            if (payload.length > 0) {
                o.write(payload[payload.length - 1]);
            }
            o.write(opcode);
            o.write(payload, 0, Math.max(0, payload.length - 1));
        }
        return o.toByteArray();
    }

    /** A 235 client's login (LoginPacketHandler.java:145-233): its RSA block of keys, password and nonces, and the XTEA name. */
    private static byte[] login235(RsaKeys rsa, String username) {
        int[] keys = {0x11223344, -2, 0x7fffffff, username.hashCode()};
        ByteBuffer plain = ByteBuffer.allocate(61);
        plain.put((byte) 10);
        for (int k : keys) {
            plain.putInt(k);
        }
        plain.put(String.format("%-20s", PASSWORD).getBytes(StandardCharsets.UTF_8));
        plain.put((byte) 0);
        for (int i = 0; i < 5; i++) {
            plain.putInt(username.hashCode() * 31 + i);
        }
        plain.put((byte) 1).put((byte) 2).put((byte) 3);
        byte[] block = new BigInteger(plain.array()).modPow(rsa.exponent(), rsa.modulus()).toByteArray();
        ByteArrayOutputStream x = new ByteArrayOutputStream();
        x.write(0);
        for (int i = 0; i < 6; i++) {
            x.writeBytes(ByteBuffer.allocate(4).putInt(username.hashCode() * 17 + i).array());
        }
        x.writeBytes((username + "\n").getBytes(StandardCharsets.UTF_8));
        byte[] xtea = encipher(x.toByteArray(), keys);
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.writeBytes(new byte[] {0, 0, 0, 0, (byte) 235});
        out.write(block.length >> 8);
        out.write(block.length);
        out.writeBytes(block);
        out.write(xtea.length >> 8);
        out.write(xtea.length);
        out.writeBytes(xtea);
        return out.toByteArray();
    }

    private static byte[] encipher(byte[] data, int[] keys) {
        ByteBuffer in = ByteBuffer.wrap(data);
        ByteBuffer out = ByteBuffer.allocate(data.length);
        for (int i = 0; i < data.length / 8; i++) {
            int v0 = in.getInt();
            int v1 = in.getInt();
            int sum = 0;
            for (int j = 0; j < 32; j++) {
                v0 += (((v1 << 4) ^ (v1 >>> 5)) + v1) ^ (sum + keys[sum & 3]);
                sum += 0x9e3779b9;
                v1 += (((v0 << 4) ^ (v0 >>> 5)) + v0) ^ (sum + keys[(sum >>> 11) & 3]);
            }
            out.putInt(v0).putInt(v1);
        }
        out.put(in);
        return out.array();
    }

    private static GameServer boot(Path dir, Path dataRoot, String[] names) throws IOException {
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("ws");
        String hash = BCrypt.hashpw(PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            var store = offline.store();
            for (String name : names) {
                store.create(new NewCharacter(name, hash, "127.0.0.1", "127.0.0.1", 10, 120, 648, 0, 1, skills.minLevels().clone(),
                        skills.newXp())).join();
            }
        }
        Path cert = dir.resolve("cert.pem");
        Path key = dir.resolve("key.pem");
        try (InputStream c = WebSocketLoginTest.class.getResourceAsStream("net/cert.pem");
                InputStream k = WebSocketLoginTest.class.getResourceAsStream("net/key.pem")) {
            Files.write(cert, c.readAllBytes());
            Files.write(key, k.readAllBytes());
        }
        int wsPort;
        try (ServerSocket free = new ServerSocket(0)) {
            wsPort = free.getLocalPort();
        }
        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database),
                "server_port", "0", "server_name", "ws", "session_id_sender_timer", "0", "max_logins_per_second", "1000",
                "max_connections_per_second", "1000", "want_feature_websockets", "true", "ws_server_port", Integer.toString(wsPort)));
        overrides.put("ssl_server_cert_path", cert.toString());
        overrides.put("ssl_server_key_path", key.toString());
        overrides.put("enforce_custom_client_version", "false");
        return GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, overrides, dir.resolve("logs"));
    }
}
