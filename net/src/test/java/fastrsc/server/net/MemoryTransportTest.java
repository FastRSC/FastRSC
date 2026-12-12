package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.OutputStream;
import java.net.Socket;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;

/** {@code MemoryTransport}: a connection's frames and counts are a socket's, its events in the caller's order. */
class MemoryTransportTest {

    /** A custom login cut across two writes, then frames of 4, 0 and 2 bytes, cut anywhere. */
    private static final List<String> CHUNKS = List.of("0030" + "00" + "aa".repeat(30), "aa".repeat(17) + "0005bb01",
            "020304" + "0001", "f8" + "0003" + "c0", "ffee");

    private static String describe(NetEvent e) {
        return switch (e) {
            case NetEvent.Read r -> "read " + r.frame().opcode() + " " + HexFormat.of().formatHex(r.frame().payload()) + " "
                    + r.frame().wireBytes() + " " + r.frame().length();
            case NetEvent.Closed c -> "closed";
            default -> e.getClass().getSimpleName();
        };
    }

    @Test
    void framesAndCountsAreASockets() throws Exception {
        LinkedBlockingQueue<NetEvent> fromSocket = new LinkedBlockingQueue<>();
        SocketTransport sockets = new SocketTransport(true, line -> {});
        List<String> socket = new ArrayList<>();
        try {
            sockets.start(0, fromSocket::add);
            try (Socket s = new Socket("127.0.0.1", sockets.port())) {
                OutputStream out = s.getOutputStream();
                NetEvent accepted = fromSocket.poll(5, TimeUnit.SECONDS);
                assertTrue(accepted instanceof NetEvent.Accepted, String.valueOf(accepted));
                for (String chunk : CHUNKS) {
                    out.write(HexFormat.of().parseHex(chunk));
                    out.flush();
                    Thread.sleep(50);
                }
                for (int n = 0; n < 4; n++) {
                    NetEvent e = fromSocket.poll(5, TimeUnit.SECONDS);
                    socket.add(describe(e));
                }
                // Each count is made after its frame is handed over: once all four are, the socket's count is theirs.
                long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
                while (accepted.connection().bytesHandled() < 65 && System.nanoTime() < deadline) {
                    Thread.sleep(5);
                }
                socket.add("handled " + accepted.connection().bytesHandled());
            }
        } finally {
            sockets.close();
        }

        List<String> memory = new ArrayList<>();
        List<NetEvent> events = new ArrayList<>();
        MemoryTransport t = new MemoryTransport(line -> {});
        t.start(0, events::add);
        MemoryTransport.Memory c = t.connect(43594, "127.0.0.1");
        assertTrue(events.removeFirst() instanceof NetEvent.Accepted);
        for (String chunk : CHUNKS) {
            c.receive(HexFormat.of().parseHex(chunk));
        }
        for (NetEvent e : events) {
            memory.add(describe(e));
        }
        memory.add("handled " + c.bytesHandled());
        assertEquals(socket, memory);
    }

    @Test
    void writesWaitForTheHostAndACloseIsToldOnce() {
        List<NetEvent> events = new ArrayList<>();
        MemoryTransport t = new MemoryTransport(line -> {});
        t.start(0, events::add);
        MemoryTransport.Memory a = t.connect(1, "10.0.0.1");
        MemoryTransport.Memory b = t.connect(2, "10.0.0.2");
        assertEquals(0, a.ordinal());
        assertEquals(1, b.ordinal());
        a.write(new byte[] {1, 2});
        byte[] lent = {3, 4, 5};
        List<byte[]> returned = new ArrayList<>();
        a.write(lent, 2, returned::add);
        assertEquals(List.of(lent), returned);
        assertArrayEquals(new byte[] {1, 2, 3, 4}, a.drain());
        assertArrayEquals(new byte[0], a.drain());
        assertEquals(4, a.bytesWritten());
        a.closeAfterWrites();
        a.close();
        b.clientClose();
        a.receive(new byte[] {0, 1, 19});
        assertEquals(List.of("Accepted", "Accepted", "closed", "closed"), events.stream().map(e -> describe(e)).toList());
        assertTrue(a.closed() && a.closing());
        assertEquals(b, t.connectionFrom(0, 2));
    }
}
