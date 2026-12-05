package fastrsc.load;

import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.math.BigInteger;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.SplittableRandom;
import java.util.TreeMap;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.LongAdder;

/**
 * The persistence bench's players: {@link Client}'s walk, chat, combat style and heartbeat on the custom client's
 * protocol, each on a virtual thread with a second one draining what the server sends, with every login's latency kept
 * (from the login packet to the answer) and an administrator's command.
 */
final class PersistLoad {

    final String host;
    final int port;
    final String password;
    final int clientVersion;
    final BigInteger exponent;
    final BigInteger modulus;
    final LongAdder bytesIn = new LongAdder();
    final AtomicLong unanswered = new AtomicLong();
    final AtomicLong disconnects = new AtomicLong();
    final AtomicLong errors = new AtomicLong();
    /** Each login answered with success: {wall ms at the answer, nanos from the login packet}. */
    final ConcurrentLinkedQueue<long[]> logins = new ConcurrentLinkedQueue<>();
    /** Each login left unanswered: {wall ms at the time-out, ms since this player's last logout request, or -1}. */
    final ConcurrentLinkedQueue<long[]> timeouts = new ConcurrentLinkedQueue<>();
    private final Map<Integer, AtomicLong> refusals = new ConcurrentHashMap<>();
    private final List<Player> players = new ArrayList<>();
    private final List<Thread> threads = new ArrayList<>();
    private volatile boolean stopping;

    PersistLoad(String host, int port, String password, int clientVersion, BigInteger exponent, BigInteger modulus) {
        this.host = host;
        this.port = port;
        this.password = password;
        this.clientVersion = clientVersion;
        this.exponent = exponent;
        this.modulus = modulus;
    }

    Map<Integer, Long> refusals() {
        Map<Integer, Long> out = new TreeMap<>();
        refusals.forEach((k, v) -> out.put(k, v.get()));
        return out;
    }

    int started() {
        return players.size();
    }

    int online() {
        int n = 0;
        for (Player p : players) {
            if (p.online) {
                n++;
            }
        }
        return n;
    }

    Player add(String name, int homeX, int homeY, long seed) {
        Player p = new Player(name, homeX, homeY, seed);
        players.add(p);
        threads.add(Thread.ofVirtual().name("player " + players.size()).start(p));
        return p;
    }

    /** One player online, at random, logs out and in again. */
    void relogRandom(SplittableRandom r) {
        for (int tries = 0; tries < 20 && !players.isEmpty(); tries++) {
            Player p = players.get(r.nextInt(players.size()));
            if (p.online && p.command == null && !p.name.endsWith("admin")) {
                p.relog = true;
                return;
            }
        }
    }

    /** Stops every player without logging out: the server sees its connections close. */
    void abandon() {
        stopping = true;
    }

    /** Asks every player to log out, and waits up to {@code millis} for them. */
    void stop(long millis) throws InterruptedException {
        stopping = true;
        long deadline = System.currentTimeMillis() + millis;
        for (Thread t : threads) {
            t.join(Math.max(1, deadline - System.currentTimeMillis()));
        }
    }

    private static final String[] LINES = {"hello", "selling lobsters", "anyone for a duel", "buying iron ore", "lol",
        "where is the bank", "nice weather", "level up!", "trade me", "brb"};

    final class Player implements Runnable {
        private final String name;
        private final int homeX;
        private final int homeY;
        private final SplittableRandom random;
        volatile boolean online;
        private volatile OutputStream out;
        /** A command to send once online, then cleared. */
        volatile String command;
        /** Log out (the logout request, 102) and in again. */
        volatile boolean relog;
        private long lastLogout = -1;

        Player(String name, int homeX, int homeY, long seed) {
            this.name = name;
            this.homeX = homeX;
            this.homeY = homeY;
            this.random = new SplittableRandom(seed);
        }

        @Override
        public void run() {
            try {
                while (!stopping) {
                    try (Socket socket = new Socket(host, port)) {
                        socket.setTcpNoDelay(true);
                        socket.setSoTimeout(30_000);
                        DataInputStream in = new DataInputStream(socket.getInputStream());
                        OutputStream o = socket.getOutputStream();
                        in.readFully(new byte[4]);
                        long asked = System.nanoTime();
                        o.write(loginFrame(name, password, clientVersion, exponent, modulus));
                        o.flush();
                        int response;
                        try {
                            response = in.read();
                        } catch (SocketTimeoutException e) {
                            unanswered.incrementAndGet();
                            long now = System.currentTimeMillis();
                            timeouts.add(new long[] {now, lastLogout < 0 ? -1 : now - lastLogout});
                            continue;
                        }
                        if (response < 0 || (response & 0x40) == 0) {
                            refusals.computeIfAbsent(response, c -> new AtomicLong()).incrementAndGet();
                            Thread.sleep(2000 + random.nextInt(2000));
                            continue;
                        }
                        logins.add(new long[] {System.currentTimeMillis(), System.nanoTime() - asked});
                        socket.setSoTimeout(0);
                        out = o;
                        online = true;
                        Thread reader = Thread.ofVirtual().start(() -> drain(in));
                        try {
                            play(o);
                        } finally {
                            online = false;
                        }
                        if (stopping) {
                            return;
                        }
                        disconnects.incrementAndGet();
                    } catch (IOException e) {
                        errors.incrementAndGet();
                    }
                    Thread.sleep(1000 + random.nextInt(2000));
                }
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        }

        private void drain(InputStream in) {
            byte[] buf = new byte[16 * 1024];
            try {
                for (int n; (n = in.read(buf)) >= 0; ) {
                    bytesIn.add(n);
                }
            } catch (IOException e) {
                // closed
            }
            online = false;
        }

        private void play(OutputStream o) throws IOException, InterruptedException {
            long now = System.nanoTime();
            long walk = now + ms(random.nextInt(1000, 6000));
            long chat = now + ms(random.nextInt(5000, 60_000));
            long style = now + ms(random.nextInt(30_000, 120_000));
            long beat = now + ms(5000);
            while (online && !stopping) {
                now = System.nanoTime();
                if (relog) {
                    relog = false;
                    lastLogout = System.currentTimeMillis();
                    send(o, 102, new byte[0]);
                    long until = System.nanoTime() + ms(15_000);
                    while (online && System.nanoTime() < until) {
                        Thread.sleep(50);
                    }
                    return;
                }
                String c = command;
                if (c != null) {
                    command = null;
                    send(o, 38, c.getBytes(StandardCharsets.ISO_8859_1));
                }
                if (now >= walk) {
                    int x = homeX + random.nextInt(-6, 7);
                    int y = homeY + random.nextInt(-6, 7);
                    send(o, 187, new byte[] {(byte) (x >> 8), (byte) x, (byte) (y >> 8), (byte) y});
                    walk = now + ms(random.nextInt(3000, 8000));
                }
                if (now >= chat) {
                    send(o, 216, fastrsc.server.protocol.ChatCipher.encode(LINES[random.nextInt(LINES.length)]));
                    chat = now + ms(random.nextInt(30_000, 90_000));
                }
                if (now >= style) {
                    send(o, 29, new byte[] {(byte) random.nextInt(4)});
                    style = now + ms(random.nextInt(60_000, 180_000));
                }
                if (now >= beat) {
                    send(o, 67, new byte[0]);
                    beat = now + ms(5000);
                }
                long next = Math.min(Math.min(walk, chat), Math.min(style, beat));
                Thread.sleep(Math.max(1, Math.min(200, (next - System.nanoTime()) / 1_000_000)));
            }
        }

        private void send(OutputStream o, int opcode, byte[] payload) throws IOException {
            o.write(frame(opcode, payload));
            o.flush();
        }
    }

    /** A frame of the custom protocol: a two-byte length (the payload and the opcode), the opcode, the payload. */
    static byte[] frame(int opcode, byte[] payload) {
        byte[] out = new byte[3 + payload.length];
        int length = payload.length + 1;
        out[0] = (byte) (length >> 8);
        out[1] = (byte) length;
        out[2] = (byte) opcode;
        System.arraycopy(payload, 0, out, 3, payload.length);
        return out;
    }

    /** The custom client's login (LoginPacketHandler.java:476-535): the password in an RSA block, no limitations. */
    static byte[] loginFrame(String name, String password, int clientVersion, BigInteger exponent, BigInteger modulus) {
        try {
            java.io.ByteArrayOutputStream b = new java.io.ByteArrayOutputStream();
            java.io.DataOutputStream d = new java.io.DataOutputStream(b);
            d.writeByte(0);
            d.writeInt(clientVersion);
            d.write((name + "\n").getBytes(StandardCharsets.ISO_8859_1));
            d.writeByte(1);
            byte[] padded = String.format("%-20s", password).getBytes(StandardCharsets.ISO_8859_1);
            byte[] block = new BigInteger(1, padded).modPow(exponent, modulus).toByteArray();
            d.writeShort(block.length);
            d.write(block);
            // The login details block, which upstream decrypts and logs (LoginPacketHandler.java:494-501): an empty one
            // throws there and closes the connection.
            byte[] details = new BigInteger(1, "load client".getBytes(StandardCharsets.ISO_8859_1)).modPow(exponent, modulus).toByteArray();
            d.writeShort(details.length);
            d.write(details);
            d.writeLong(0);
            return frame(0, b.toByteArray());
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }

    private static long ms(long ms) {
        return ms * 1_000_000;
    }
}
