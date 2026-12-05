package openrsc.livemap.stream;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.lang.reflect.Proxy;
import java.util.List;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import org.springframework.web.socket.CloseStatus;
import org.springframework.web.socket.TextMessage;
import org.springframework.web.socket.WebSocketSession;

class StreamClientTest {

    /** A socket whose sends wait for {@link #go}, recording what was sent and how it was closed, on which thread. */
    private static final class Socket {
        final CountDownLatch sending = new CountDownLatch(1);
        final CountDownLatch go = new CountDownLatch(1);
        final List<String> sent = new CopyOnWriteArrayList<>();
        final BlockingQueue<String> closes = new LinkedBlockingQueue<>();
        volatile boolean interrupted;

        final WebSocketSession session = (WebSocketSession) Proxy.newProxyInstance(
                WebSocketSession.class.getClassLoader(),
                new Class<?>[] {WebSocketSession.class},
                (p, m, args) -> answer(m.getName(), args));

        private @Nullable Object answer(String method, Object @Nullable [] args) throws java.io.IOException {
            if (method.equals("getId")) {
                return "s";
            }
            if (method.equals("isOpen")) {
                return closes.isEmpty();
            }
            if (method.equals("sendMessage")) {
                sending.countDown();
                try {
                    go.await();
                } catch (InterruptedException e) {
                    interrupted = true;
                    throw new java.io.IOException(e);
                }
                sent.add(((TextMessage) java.util.Objects.requireNonNull(args)[0]).getPayload());
            } else if (method.equals("close")) {
                CloseStatus status = args == null || args.length == 0 ? CloseStatus.NORMAL : (CloseStatus) args[0];
                closes.add(status.getCode() + " " + Thread.currentThread().getName());
            }
            return null;
        }
    }

    @Test
    void aCloseGoesOutAfterTheFrameBeingSentNeverCuttingItShortNorWaitingForIt() throws Exception {
        Socket s = new Socket();
        StreamClient client = new StreamClient(s.session, false, "peer");
        assertTrue(client.offer(new TextMessage("in flight")));
        assertTrue(s.sending.await(5, TimeUnit.SECONDS));

        client.close(CloseStatus.SERVICE_RESTARTED);
        assertFalse(client.isOpen());
        assertFalse(client.offer(new TextMessage("after the close")), "nothing is taken once closed");
        assertNull(s.closes.poll(100, TimeUnit.MILLISECONDS), "not closed under the frame being sent");

        s.go.countDown();
        String close = s.closes.poll(5, TimeUnit.SECONDS);
        assertNotNull(close, "closed once the frame is out");
        assertEquals("1012 map-stream-s", close, "with its status, by the sender");
        assertFalse(s.interrupted, "the frame was not cut short");
        assertEquals(List.of("in flight"), s.sent);
        assertNull(s.closes.poll(100, TimeUnit.MILLISECONDS), "closed once");
    }

    @Test
    void framesQueuedBehindACloseAreDropped() throws Exception {
        Socket s = new Socket();
        StreamClient client = new StreamClient(s.session, false, "peer");
        client.offer(new TextMessage("first"));
        assertTrue(s.sending.await(5, TimeUnit.SECONDS));
        client.offer(new TextMessage("queued"));
        client.close(CloseStatus.POLICY_VIOLATION);
        s.go.countDown();
        assertEquals("1008 map-stream-s", s.closes.poll(5, TimeUnit.SECONDS));
        assertEquals(List.of("first"), s.sent);
    }
}
