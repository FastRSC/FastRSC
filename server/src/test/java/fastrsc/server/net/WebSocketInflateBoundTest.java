package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * A permessage-deflate message is inflated against 65,536 bytes, the most a frame's payload may be, and one that
 * inflates past them closes the connection, a deliberate deviation (design §2, U6):
 * upstream's handler inflates with no bound on Netty 4.1.33 (RSCMultiPortDecoder.java:59), so a small frame of
 * compressed zeros costs it the whole inflation.
 */
class WebSocketInflateBoundTest {

    private static final int BOUND = 65536;
    /** A custom client's frame of five bytes: opcode 45, two bytes of payload. */
    private static final byte[] PACKET = {0, 3, 45, 7, 8};

    private SocketTransport transport;
    private int ws;
    private final BlockingQueue<NetEvent> events = new LinkedBlockingQueue<>();

    @BeforeEach
    void start() throws Exception {
        transport = new SocketTransport(false, line -> {});
        transport.start(0, events::add);
        ws = transport.listen(0, new WebSocketWire(WebSocketWireTest::tls));
    }

    @AfterEach
    void stop() {
        transport.close();
    }

    private NetEvent next() throws InterruptedException {
        NetEvent e = events.poll(10, TimeUnit.SECONDS);
        assertNotNull(e, "no event");
        return e;
    }

    /** {@code length} bytes of {@link #PACKET} end to end, the last one cut where the length falls. */
    private static byte[] packets(int length) {
        byte[] b = new byte[length];
        for (int i = 0; i < length; i++) {
            b[i] = PACKET[i % PACKET.length];
        }
        return b;
    }

    private WebSocketClient deflating() throws Exception {
        WebSocketClient c = new WebSocketClient(ws, false);
        assertEquals(101, c.upgrade(WebSocketClient.key(), "permessage-deflate"));
        assertTrue(c.deflate, c.response);
        assertInstanceOf(NetEvent.Accepted.class, next());
        return c;
    }

    @Test
    void a_message_that_inflates_to_the_bound_is_read() throws Exception {
        try (WebSocketClient c = deflating()) {
            // 13107 whole packets and the first byte of the next, whose other four the second message brings.
            byte[] all = packets(BOUND + 4);
            c.send(2, java.util.Arrays.copyOf(all, BOUND));
            for (int i = 0; i < BOUND / PACKET.length; i++) {
                Frame f = assertInstanceOf(NetEvent.Read.class, next(), "packet " + i).frame();
                assertEquals(45, f.opcode());
            }
            c.send(2, java.util.Arrays.copyOfRange(all, BOUND, all.length));
            assertEquals(45, assertInstanceOf(NetEvent.Read.class, next(), "the connection reads on").frame().opcode());
            // The stream's context is kept across the two, so the connection is whole: a ping is answered.
            c.send(9, new byte[] {1});
            assertEquals(10, c.read().opcode());
        }
    }

    @Test
    void a_message_that_inflates_one_byte_past_the_bound_closes_the_connection() throws Exception {
        try (WebSocketClient c = deflating()) {
            c.send(2, packets(BOUND + 1));
            assertInstanceOf(NetEvent.Closed.class, next(), "none of its packets is read");
            assertEquals(-1, c.in.read(), "closed, nothing sent");
        }
    }

    /** 32 MiB of zeros in a frame of some 32 KiB, which the frame's own length check lets through. */
    @Test
    void a_small_frame_of_compressed_zeros_closes_the_connection() throws Exception {
        try (WebSocketClient c = deflating()) {
            c.send(2, new byte[32 << 20]);
            assertInstanceOf(NetEvent.Closed.class, next(), "nothing of it is read");
            assertEquals(-1, c.in.read(), "closed, nothing sent");
        }
    }
}
