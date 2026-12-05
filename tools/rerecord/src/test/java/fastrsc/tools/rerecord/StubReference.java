package fastrsc.tools.rerecord;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.time.Duration;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * The server contract as a host sees the reference's accept, admission and pre-login answers, and nothing else: an
 * accept runs as one task on the server's worker event loop, which marks the connection accepted ({@link #awaitAccepted}
 * answers), runs on for {@link #ACTIVE_TAIL_MS}, and only then queues it for admission (reference
 * RSCConnectionHandler.channelActive), whose pass sends a 4-byte session id {@link #SESSION_ID_DELAY_MS} later. A {@link #tickOnce} admits what is queued at its pass before the tick,
 * and records the tick it was admitted for. The first bytes a client sends are answered {@link #ANSWER_DELAY_MS} later,
 * as by a pass between ticks, with {@link #ANSWER} bytes, unless the client has closed by then; the server closes the
 * connection {@link #CLOSE_DELAY_MS} after, as it does one it answers before a login.
 */
public final class StubReference {

    static final long ACTIVE_TAIL_MS = 200;
    static final long ANSWER_DELAY_MS = 200;
    static final long SESSION_ID_DELAY_MS = 50;
    static final long CLOSE_DELAY_MS = 100;
    static final int ANSWER = 10;

    /** The reference's {@code Server}, as far as the driver reaches into it. */
    static final class Server {
        final List<ExecutorService> workerGroup = List.of(Executors.newSingleThreadExecutor());
    }

    final Server server = new Server();
    private final ServerSocket listener;
    private final List<Socket> accepted = new ArrayList<>();
    private final List<Thread> answerers = new ArrayList<>();
    private final Map<Integer, Integer> ordinals = new HashMap<>();
    private final List<Integer> queued = new ArrayList<>();
    private final TreeMap<Integer, Long> admitted = new TreeMap<>();
    private final TreeMap<Integer, Boolean> answered = new TreeMap<>();
    private final Set<Integer> idSent = new HashSet<>();
    private final TreeMap<Integer, Boolean> idBeforeInput = new TreeMap<>();
    private final TreeMap<Integer, Boolean> closedFirst = new TreeMap<>();
    private long tick;

    public StubReference() throws IOException {
        listener = new ServerSocket(0, 50, InetAddress.getLoopbackAddress());
        Thread.ofPlatform().daemon().start(this::accept);
    }

    private void accept() {
        int next = 0;
        while (true) {
            Socket s;
            try {
                s = listener.accept();
            } catch (IOException e) {
                return;
            }
            int ordinal = next++;
            server.workerGroup.getFirst().submit(() -> {
                Thread answering = Thread.ofPlatform().daemon().unstarted(() -> answer(s, ordinal));
                synchronized (this) {
                    accepted.add(s);
                    answerers.add(answering);
                    ordinals.put(s.getPort(), ordinal);
                    notifyAll();
                }
                answering.start();
                try {
                    Thread.sleep(ACTIVE_TAIL_MS);
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                }
                synchronized (this) {
                    queued.add(ordinal);
                }
                Thread.ofPlatform().daemon().start(() -> {
                    try {
                        Thread.sleep(SESSION_ID_DELAY_MS);
                        synchronized (this) {
                            s.getOutputStream().write(new byte[4]);
                            idSent.add(ordinal);
                        }
                    } catch (IOException | InterruptedException e) {
                        // closed
                    }
                });
            });
        }
    }

    private void answer(Socket s, int ordinal) {
        try {
            InputStream in = s.getInputStream();
            if (in.read() < 0) {
                return;
            }
            synchronized (this) {
                idBeforeInput.put(ordinal, idSent.contains(ordinal));
            }
            AtomicBoolean ended = new AtomicBoolean();
            Thread.ofPlatform().daemon().start(() -> {
                try {
                    in.transferTo(OutputStream.nullOutputStream());
                } catch (IOException e) {
                    // closed
                }
                ended.set(true);
            });
            Thread.sleep(ANSWER_DELAY_MS);
            boolean answers = !ended.get();
            synchronized (this) {
                answered.put(ordinal, answers);
            }
            if (answers) {
                s.getOutputStream().write(new byte[ANSWER]);
                Thread.sleep(CLOSE_DELAY_MS);
                synchronized (this) {
                    closedFirst.put(ordinal, !ended.get());
                }
                s.close();
            }
        } catch (IOException | InterruptedException e) {
            synchronized (this) {
                answered.put(ordinal, false);
            }
        }
    }

    /**
     * Waits until every accepted connection's input has been read to its first byte or its end and answered or not, so
     * that {@link #idBeforeInput}, {@link #answered} and {@link #closedFirst} hold all there is: the server reads on its
     * own thread, which a client that wrote and closed has not waited for. Call it once the clients have closed.
     */
    void awaitAnswers() throws InterruptedException {
        List<Thread> threads;
        synchronized (this) {
            threads = List.copyOf(answerers);
        }
        for (Thread t : threads) {
            if (!t.join(Duration.ofSeconds(10))) {
                throw new IllegalStateException("a connection's input did not end: is its client still open?");
            }
        }
    }

    /** Whether each connection that sent anything had been sent its session id when its first bytes came. */
    synchronized Map<Integer, Boolean> idBeforeInput() {
        return new TreeMap<>(idBeforeInput);
    }

    /** Whether the server closed each connection it answered before its client did. */
    synchronized Map<Integer, Boolean> closedFirst() {
        return new TreeMap<>(closedFirst);
    }

    /** Whether each connection that sent anything had its answer before it closed. */
    synchronized Map<Integer, Boolean> answered() {
        return new TreeMap<>(answered);
    }

    /** Each connection's ordinal and the tick it was admitted before. */
    synchronized Map<Integer, Long> admitted() {
        return new TreeMap<>(admitted);
    }

    public int port() {
        return listener.getLocalPort();
    }

    public void hostExclusive(boolean on) {}

    public synchronized boolean tickOnce(long timeoutMs) {
        for (int ordinal : queued) {
            admitted.put(ordinal, tick);
        }
        queued.clear();
        tick++;
        return true;
    }

    public synchronized int awaitAccepted(int clientPort, long timeoutMs) throws InterruptedException {
        long end = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(timeoutMs);
        while (!ordinals.containsKey(clientPort)) {
            long left = end - System.nanoTime();
            if (left <= 0) {
                return -1;
            }
            TimeUnit.NANOSECONDS.timedWait(this, left);
        }
        return ordinals.get(clientPort);
    }

    public void wroteOn(int clientPort, long totalBytes) {}

    public void closedOn(int clientPort) {}

    public void initDigest() {}

    public byte[] digest() {
        return new byte[0];
    }

    public String dump() {
        return "{}";
    }

    public void seed(long seed) {}

    public void stop() throws IOException {
        listener.close();
        server.workerGroup.getFirst().shutdownNow();
        synchronized (this) {
            for (Socket s : accepted) {
                s.close();
            }
        }
    }
}
