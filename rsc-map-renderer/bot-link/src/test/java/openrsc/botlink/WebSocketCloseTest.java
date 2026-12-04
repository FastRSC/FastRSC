// SPDX-License-Identifier: MIT
package openrsc.botlink;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;

/**
 * A WebSocket link ends with a Close each way (RFC 6455 §5.5.1, §7.1.2): this side's close sends 1000 and drops the
 * connection once the server answers, or {@link Pipe.WebSocketPipe#CLOSE_WAIT_MS} on; the server's Close is answered
 * with its own status; a text message, which the server never sends, is refused with 1008; and a lost link's Close
 * says why it was lost, or there is none.
 */
class WebSocketCloseTest {

    private static final long CLOSE_WAIT_NANOS = TimeUnit.MILLISECONDS.toNanos(Pipe.WebSocketPipe.CLOSE_WAIT_MS);

    private static BotLink.Options options() {
        return BotLink.Options.defaults("test/1").openTimeout(Duration.ofSeconds(10));
    }

    /** The status of the client's Close as the server read it, within 5 s; -1 for none. */
    private static int closeStatus(FakeBotServer.Conn c) throws InterruptedException {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
        while (c.ws.closeStatus < 0 && System.nanoTime() < deadline) {
            Thread.sleep(10);
        }
        return c.ws.closeStatus;
    }

    private static byte[] close(int status) {
        return ByteBuffer.allocate(2).putShort((short) status).array();
    }

    @Test
    void closing_a_link_sends_a_normal_close() throws Exception {
        try (FakeBotServer s = new FakeBotServer(true)) {
            BotLink link = BotLink.connect(s.uri(), FakeBotServer.SESSION, options());
            FakeBotServer.Conn c = s.next();
            link.close();
            assertEquals(1000, closeStatus(c), "a Close of 1000 before the connection goes");
        }
    }

    @Test
    void a_close_the_server_leaves_unanswered_drops_the_connection_after_the_wait() throws Exception {
        try (FakeBotServer s = new FakeBotServer(true)) {
            s.wsHoldOpen = true;
            BotLink link = BotLink.connect(s.uri(), FakeBotServer.SESSION, options());
            FakeBotServer.Conn c = s.next();
            long t0 = System.nanoTime();
            link.close();
            long gone = c.gone.get(15, TimeUnit.SECONDS);
            assertEquals(1000, c.ws.closeStatus);
            assertEquals(1, c.ws.closes.get());
            assertTrue(
                    gone - t0 >= CLOSE_WAIT_NANOS,
                    "dropped " + (gone - t0) / 1_000_000 + " ms after the close, not waiting for the answer");
        }
    }

    @Test
    void the_servers_close_is_answered_with_its_status_and_ends_the_link() throws Exception {
        try (FakeBotServer s = new FakeBotServer(true);
                BotLink link = BotLink.connect(s.uri(), FakeBotServer.SESSION, options())) {
            FakeBotServer.Conn c = s.next();
            c.wsFrame(8, close(1001));
            assertEquals(1001, closeStatus(c), "the Close echoed");
            Throwable why = link.lost().get(5, TimeUnit.SECONDS);
            assertTrue(why.getMessage().contains("1001"), why.getMessage());
        }
    }

    @Test
    void a_close_racing_the_servers_close_is_the_one_close_sent() throws Exception {
        try (FakeBotServer s = new FakeBotServer(true)) {
            s.wsHoldOpen = true;
            for (int round = 0; round < 5; round++) {
                BotLink link = BotLink.connect(s.uri(), FakeBotServer.SESSION, options());
                FakeBotServer.Conn c = s.next();
                CountDownLatch go = new CountDownLatch(1);
                Thread server = Thread.ofVirtual().start(() -> {
                    try {
                        go.await();
                        c.wsFrame(8, close(1001));
                    } catch (IOException | InterruptedException e) {
                        // the client dropped the connection first
                    }
                });
                go.countDown();
                link.close();
                server.join();
                c.gone.get(15, TimeUnit.SECONDS);
                int status = c.ws.closeStatus;
                assertTrue(status == 1000 || status == 1001, "round " + round + ": " + status);
                assertEquals(1, c.ws.closes.get(), "round " + round + ": one Close, ours or the echo");
                assertTrue(link.lost().isDone());
            }
        }
    }

    @Test
    void a_text_message_is_refused_with_1008_and_the_answer_read_drops_the_connection() throws Exception {
        try (FakeBotServer s = new FakeBotServer(true)) {
            s.wsHoldOpen = true;
            s.wsAnswerClose = true;
            try (BotLink link = BotLink.connect(s.uri(), FakeBotServer.SESSION, options())) {
                FakeBotServer.Conn c = s.next();
                c.wsFrame(1, "hello".getBytes(StandardCharsets.UTF_8));
                long gone = c.gone.get(15, TimeUnit.SECONDS);
                assertEquals(1008, c.ws.closeStatus, "1003 the client library refuses to send");
                long after = gone - c.ws.closeNanos;
                assertTrue(
                        after < CLOSE_WAIT_NANOS / 2,
                        "dropped " + after / 1_000_000 + " ms after the answer: it was waited out, not read");
                link.lost().get(5, TimeUnit.SECONDS);
            }
        }
    }

    @Test
    void a_link_the_server_broke_the_protocol_on_closes_with_1008() throws Exception {
        try (FakeBotServer s = new FakeBotServer(true);
                BotLink link = BotLink.connect(s.uri(), FakeBotServer.SESSION, options())) {
            FakeBotServer.Conn c = s.next();
            c.send(new Wire.Out().uv(2).uv(0).str("x").uv(1000).control(Wire.WELCOME));
            assertEquals(1008, closeStatus(c), "1002 the client library refuses to send");
            assertTrue(link.lost().get(5, TimeUnit.SECONDS) instanceof Wire.ProtocolException);
        }
    }

    @Test
    void a_link_the_servers_error_ended_closes_with_1000() throws Exception {
        try (FakeBotServer s = new FakeBotServer(true);
                BotLink link = BotLink.connect(s.uri(), FakeBotServer.SESSION, options())) {
            FakeBotServer.Conn c = s.next();
            c.send(new Wire.Out().uv(7).str("server stopping").control(Wire.ERROR));
            assertEquals(1000, closeStatus(c));
            assertTrue(link.lost().get(5, TimeUnit.SECONDS) instanceof BotLink.LinkError);
        }
    }

    @Test
    void a_link_lost_to_silence_drops_its_connection_without_a_close() throws Exception {
        try (FakeBotServer s = new FakeBotServer(true)) {
            s.deafLinks.set(1);
            BotLink.Options quick = options()
                    .liveness(new BotLink.Liveness(
                            Duration.ofMillis(100),
                            Duration.ofSeconds(1),
                            Duration.ofSeconds(1),
                            Duration.ofSeconds(1)));
            try (BotLink link = BotLink.connect(s.uri(), FakeBotServer.SESSION, quick)) {
                FakeBotServer.Conn c = s.next();
                Throwable why = link.lost().get(10, TimeUnit.SECONDS);
                assertTrue(why.getMessage().startsWith("no PONG"), why.getMessage());
                c.gone.get(10, TimeUnit.SECONDS);
                assertEquals(0, c.ws.closes.get(), "no Close, which a silent server would not answer");
            }
        }
    }
}
