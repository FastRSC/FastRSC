package fastrsc.load;

import java.math.BigInteger;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.LongAdder;

/**
 * The clients of one world, what they share (where the server is, how to log in, the world's atlas and rules) and what
 * they count: logins, the bytes they received, what they did, and for one client in {@link #SAMPLE} the server messages
 * they were sent, digits folded, which shows the activities working.
 */
final class Population {

    static final int SAMPLE = Integer.getInteger("load.sample", 20);

    final String host;
    final int port;
    final String password;
    final int clientVersion;
    final BigInteger exponent;
    final BigInteger modulus;
    final Rules rules;
    /**
     * The first two octets of a loopback network each client connects from an address of its own in, or null for the
     * host's: a world's per-address rules (logins a second, players an address) then never set its clients against each
     * other, as they do from 127.0.0.1 when a whole crowd logs in again at once after its world's death.
     */
    final String localNet;

    /** What a world's conf decides for its clients. */
    record Rules(Atlas atlas, fastrsc.server.login.SkillTable skills, boolean[] stackable, boolean notes, boolean dropX, boolean rightClickBank, boolean batching,
            boolean customBanks, int bankerCommand, byte[] limitations) {}

    final LongAdder bytesIn = new LongAdder();
    /** Client-ticks by the number of players in view. */
    final LongAdder[] inView = new LongAdder[256];
    {
        for (int i = 0; i < inView.length; i++) {
            inView[i] = new LongAdder();
        }
    }
    final LongAdder sent = new LongAdder();
    final AtomicLong logins = new AtomicLong();
    final AtomicLong loginNanos = new AtomicLong();
    final AtomicLong loginMaxNanos = new AtomicLong();
    final AtomicLong unanswered = new AtomicLong();
    final AtomicLong disconnects = new AtomicLong();
    final AtomicLong errors = new AtomicLong();
    private final Map<Integer, AtomicLong> refusals = new ConcurrentHashMap<>();
    private final Map<String, LongAdder> actions = new ConcurrentHashMap<>();
    private final Map<String, LongAdder> messages = new ConcurrentHashMap<>();
    private final List<Client> clients = new ArrayList<>();
    private final List<Thread> threads = new ArrayList<>();
    private volatile boolean stopping;
    private volatile boolean still;

    Population(String host, int port, String password, int clientVersion, BigInteger exponent, BigInteger modulus, Rules rules,
            String localNet) {
        this.host = host;
        this.localNet = localNet;
        this.port = port;
        this.password = password;
        this.clientVersion = clientVersion;
        this.exponent = exponent;
        this.modulus = modulus;
        this.rules = rules;
    }

    boolean stopping() {
        return stopping;
    }

    /** Whether the clients stand where they are, doing nothing but their heartbeat. */
    boolean still() {
        return still;
    }

    void standStill() {
        still = true;
    }

    void refused(int code) {
        refusals.computeIfAbsent(code, c -> new AtomicLong()).incrementAndGet();
    }

    void loggedIn(long nanos) {
        logins.incrementAndGet();
        loginNanos.addAndGet(nanos);
        loginMaxNanos.accumulateAndGet(nanos, Math::max);
    }

    void did(String action) {
        actions.computeIfAbsent(action, k -> new LongAdder()).increment();
    }

    void message(String text) {
        StringBuilder b = new StringBuilder(Math.min(48, text.length()));
        for (int i = 0; i < text.length() && b.length() < 64; i++) {
            char ch = text.charAt(i);
            b.append(Character.isDigit(ch) ? '#' : ch);
        }
        messages.computeIfAbsent(b.toString(), k -> new LongAdder()).increment();
    }

    long[] inView() {
        long[] out = new long[inView.length];
        for (int i = 0; i < out.length; i++) {
            out[i] = inView[i].sum();
        }
        return out;
    }

    Map<Integer, Long> refusals() {
        Map<Integer, Long> out = new TreeMap<>();
        refusals.forEach((k, v) -> out.put(k, v.get()));
        return out;
    }

    Map<String, Long> actions() {
        Map<String, Long> out = new TreeMap<>();
        actions.forEach((k, v) -> out.put(k, v.sum()));
        return out;
    }

    /** The {@code n} most frequent sampled messages. */
    List<Map.Entry<String, Long>> topMessages(int n) {
        List<Map.Entry<String, Long>> l = new ArrayList<>();
        messages.forEach((k, v) -> l.add(Map.entry(k, v.sum())));
        l.sort(Map.Entry.<String, Long>comparingByValue().reversed());
        return l.subList(0, Math.min(n, l.size()));
    }

    synchronized Client client(int i) {
        return i >= 0 && i < clients.size() ? clients.get(i) : null;
    }

    synchronized int started() {
        return clients.size();
    }

    synchronized int online() {
        int n = 0;
        for (Client c : clients) {
            if (c.online) {
                n++;
            }
        }
        return n;
    }

    /** One more client, started now. */
    synchronized void add(Client c) {
        clients.add(c);
        threads.add(Thread.ofVirtual().name("client " + clients.size()).start(c));
    }

    /** Asks every client to log out, and waits up to {@code millis} for them. */
    void stop(long millis) throws InterruptedException {
        stopping = true;
        List<Thread> ts;
        synchronized (this) {
            ts = new ArrayList<>(threads);
        }
        long deadline = System.currentTimeMillis() + millis;
        for (Thread t : ts) {
            t.join(Math.max(1, deadline - System.currentTimeMillis()));
        }
    }
}
