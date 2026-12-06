package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.net.WebSocketClient;
import fastrsc.testing.TestInputs;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The session id at {@code session_id_sender_timer}'s 640 ms from the accept on a live world, over TCP, {@code ws://} and
 * {@code wss://}, on the connection's own timer whatever the ticks do, as upstream's thread sends it
 * (RSCConnectionHandler.java:37-46, RSCSessionIdSender.java:26-44): four bytes to a client that sent nothing, eight to a
 * 196 to 204 client that asked for it first, none to one that sent anything else. Needs
 * {@code -Dfastrsc.dataRoot}.
 */
class SessionIdTimerLiveTest {

    /** How late past 640 ms the id may come on a builder busy with other test JVMs. */
    private static final long LATE_MS = 100;

    /** How soon after the connect a frame is sent for the server to read it before the timer runs, half its 640 ms. */
    private static final long FIRST_MS = 320;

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
        int wsPort;
        try (ServerSocket free = new ServerSocket(0)) {
            wsPort = free.getLocalPort();
        }
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of("session_id_sender_timer", "640",
                "want_feature_websockets", "true", "ws_server_port", Integer.toString(wsPort), "ssl_server_cert_path",
                cert.toString(), "ssl_server_key_path", key.toString(), "max_connections_per_second", "1000"))) {
            for (int wire = 0; wire < 3; wire++) {
                String name = new String[] {"TCP", "ws://", "wss://"}[wire];
                // First, so that no timed connection is the wire's first, whose TLS handshake on wss:// loads and compiles
                // JSSE on both ends.
                sentFirst(live.server, wire, name);
                long t0 = System.nanoTime();
                try (Pipe p = pipe(live.server, wire)) {
                    long open = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - t0);
                    byte[] id = p.in().readNBytes(4);
                    long ms = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - t0);
                    assertEquals(4, id.length, name);
                    assertOnTime(ms, open, name + ": a client that sent nothing");
                }
                t0 = System.nanoTime();
                try (Pipe p = pipe(live.server, wire)) {
                    long open = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - t0);
                    // A 203 client's session request: opcode 32, its byte a part of the name's hash (RSCConnectionHandler.java:76-93).
                    p.send(new byte[] {2, 12, 32});
                    byte[] id = p.in().readNBytes(8);
                    long ms = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - t0);
                    assertEquals(8, id.length, name);
                    assertEquals(0, id[0] | id[1] | id[2] | id[3], name + ": the id as a long");
                    assertOnTime(ms, open, name + ": a session request");
                }
            }
        }
    }

    /**
     * Any other frame first: no id (RSCConnectionHandler.java:67). Opcode 33, a byte before it. First means read before the
     * timer runs, 640 ms from the accept whatever the handshake (RSCConnectionHandler.java:37-46): a connection whose wire
     * took longer than {@link #FIRST_MS} to open and take the frame, a cold TLS handshake on a busy builder, tests nothing,
     * so it is left and another made.
     */
    private static void sentFirst(GameServer server, int wire, String name) throws Exception {
        java.util.List<Long> late = new java.util.ArrayList<>();
        for (int attempt = 0; attempt < 5; attempt++) {
            long t0 = System.nanoTime();
            try (Pipe p = pipe(server, wire)) {
                p.send(new byte[] {2, 5, 33});
                long sent = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - t0);
                if (sent > FIRST_MS) {
                    late.add(sent);
                    continue;
                }
                CompletableFuture<Integer> got = CompletableFuture.supplyAsync(() -> {
                    try {
                        return p.in().read();
                    } catch (IOException e) {
                        return -2;
                    }
                });
                Thread.sleep(1500);
                assertTrue(!got.isDone(), name + ": nothing to a client that sent a frame first, " + sent
                        + " ms after the connect, got " + got.getNow(null));
                return;
            }
        }
        throw new AssertionError(name + ": no frame sent within " + FIRST_MS + " ms of the connect, sent after " + late + " ms");
    }

    /**
     * The id {@code ms} after the connect, the wire open (its TLS handshake and upgrade done) {@code open} after it: at
     * 640 ms, or at once on the open where the client's own handshake took longer, since nothing goes out before it.
     */
    private static void assertOnTime(long ms, long open, String what) {
        assertTrue(ms >= 635 && ms <= Math.max(640, open) + LATE_MS, what + ", its id after " + ms + " ms, the wire open after " + open + " ms");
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
