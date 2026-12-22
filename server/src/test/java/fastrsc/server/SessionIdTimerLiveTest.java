package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.embeddedpg.HeldPort;
import fastrsc.server.net.PreLoginGate;
import fastrsc.server.net.WebSocketClient;
import fastrsc.testing.TestInputs;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Socket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.function.BooleanSupplier;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.FutureTask;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The session id at {@code session_id_sender_timer}'s 640 ms from the accept on a live world, over TCP, {@code ws://} and
 * {@code wss://}, on the connection's own timer whatever the ticks do, as upstream's thread sends it
 * (RSCConnectionHandler.java:37-46, RSCSessionIdSender.java:26-44): four bytes to a client that sent nothing, eight to a
 * 196 to 204 client that asked for it first, none to one that sent anything else. Each connection's timer is held until
 * the test runs it, its deadline checked against when the connection was made. Needs {@code -Dfastrsc.dataRoot}.
 */
class SessionIdTimerLiveTest {

    /** How long the test waits for what must come before it calls the run hung: no claim on how fast anything is. */
    private static final long HANG_SECONDS = 60;

    /** A connection's timer as its gate set it, run when the test chooses. */
    private record Held(PreLoginGate gate, FutureTask<?> timer, long deadlineNanos, long setNanos) {}

    /** One connection's two directions, whatever carries them. */
    private interface Pipe extends AutoCloseable {
        void send(byte[] b) throws IOException;

        InputStream in();

        @Override
        void close() throws IOException;
    }

    @Test
    void the_session_id_comes_at_640_ms_from_the_accept_on_every_wire(@TempDir Path dir) throws Exception {
        String root = TestInputs.dataRoot().toString();
        Path cert = dir.resolve("cert.pem");
        Path key = dir.resolve("key.pem");
        try (InputStream c = SessionIdTimerLiveTest.class.getResourceAsStream("net/cert.pem");
                InputStream k = SessionIdTimerLiveTest.class.getResourceAsStream("net/key.pem")) {
            Files.write(cert, c.readAllBytes());
            Files.write(key, k.readAllBytes());
        }
        int wsPort = HeldPort.forTheJvm();
        LinkedBlockingQueue<Held> held = new LinkedBlockingQueue<>();
        PreLoginGate.timers((gate, timer, deadline) -> {
            FutureTask<?> t = new FutureTask<>(timer, null);
            held.add(new Held(gate, t, deadline, System.nanoTime()));
            return t;
        });
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of("session_id_sender_timer", "640",
                "want_feature_websockets", "true", "ws_server_port", Integer.toString(wsPort), "ssl_server_cert_path",
                cert.toString(), "ssl_server_key_path", key.toString(), "max_connections_per_second", "1000"))) {
            for (int wire = 0; wire < 3; wire++) {
                String name = new String[] {"TCP", "ws://", "wss://"}[wire];
                long t0 = System.nanoTime();
                try (Pipe p = pipe(live.server, wire)) {
                    Held h = timerSet(held, t0, name + ": a client that sent nothing");
                    h.timer().run();
                    byte[] id = p.in().readNBytes(4);
                    assertEquals(4, id.length, name);
                }
                t0 = System.nanoTime();
                try (Pipe p = pipe(live.server, wire)) {
                    Held h = timerSet(held, t0, name + ": a session request");
                    // A 203 client's session request: opcode 32, its byte a part of the name's hash (RSCConnectionHandler.java:76-93).
                    p.send(new byte[] {2, 12, 32});
                    until(h.gate()::read, name + ": the session request read");
                    h.timer().run();
                    byte[] id = p.in().readNBytes(8);
                    assertEquals(8, id.length, name);
                    assertEquals(0, id[0] | id[1] | id[2] | id[3], name + ": the id as a long");
                }
                t0 = System.nanoTime();
                try (Pipe p = pipe(live.server, wire)) {
                    Held h = timerSet(held, t0, name + ": another frame first");
                    sentFirst(p, h, name);
                }
            }
        } finally {
            PreLoginGate.timers(null);
        }
    }

    /**
     * Any other frame first: no id (RSCConnectionHandler.java:67). Opcode 33, a byte before it, read before the timer runs;
     * once it has run and made the id the connection's, nothing comes.
     */
    private static void sentFirst(Pipe p, Held h, String name) throws Exception {
        p.send(new byte[] {2, 5, 33});
        until(h.gate()::read, name + ": the frame read");
        h.timer().run();
        until(() -> h.gate().sessionId() != -1, name + ": the id the connection's");
        CompletableFuture<Integer> got = CompletableFuture.supplyAsync(() -> {
            try {
                return p.in().read();
            } catch (IOException e) {
                return -2;
            }
        });
        Thread.sleep(1500);
        assertTrue(!got.isDone(), name + ": nothing to a client that sent a frame first, got " + got.getNow(null));
    }

    /**
     * The timer of the connection made from {@code t0}, set for 640 ms from its accept: an accept after {@code t0} and
     * before the timer was set.
     */
    private static Held timerSet(LinkedBlockingQueue<Held> held, long t0, String what) throws InterruptedException {
        Held h = held.poll(HANG_SECONDS, TimeUnit.SECONDS);
        if (h == null) {
            throw new AssertionError(what + ": no timer set");
        }
        long accepted = h.deadlineNanos() - TimeUnit.MILLISECONDS.toNanos(640);
        assertTrue(accepted >= t0 && accepted <= h.setNanos(), what + ": the timer counts from " + (accepted - t0)
                + " ns after the connect began, set " + (h.setNanos() - t0) + " ns after it");
        return h;
    }

    /** Waits for {@code done}, which comes from the server's threads. */
    private static void until(BooleanSupplier done, String what) throws InterruptedException {
        long end = System.nanoTime() + TimeUnit.SECONDS.toNanos(HANG_SECONDS);
        while (!done.getAsBoolean()) {
            if (System.nanoTime() > end) {
                throw new AssertionError(what + ": not within " + HANG_SECONDS + " s");
            }
            Thread.sleep(1);
        }
    }

    private static Pipe pipe(GameServer server, int wire) throws Exception {
        if (wire == 0) {
            Socket s = new Socket("127.0.0.1", server.port());
            s.setTcpNoDelay(true);
            s.setSoTimeout(15_000);
            OutputStream out = s.getOutputStream();
            InputStream in = s.getInputStream();
            return new Pipe() {
                public void send(byte[] b) throws IOException {
                    out.write(b);
                    out.flush();
                }

                public InputStream in() {
                    return in;
                }

                public void close() throws IOException {
                    s.close();
                }
            };
        }
        WebSocketClient c = new WebSocketClient(server.webSocketPort(), wire == 2);
        assertEquals(101, c.upgrade(WebSocketClient.key(), null));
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
}
