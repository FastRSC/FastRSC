package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.net.InetAddress;
import java.net.ProtocolException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/**
 * The PROXY protocol's v1 and v2 headers as a trusted proxy sends them ahead of a game port's stream, and what a stream
 * without one loses to the look. A deliberate deviation (design §2, D-trusted-proxies).
 */
class ProxyHeaderTest {

    private static ProxyHeader.Result read(byte[] b) throws IOException {
        return ProxyHeader.read(new ByteArrayInputStream(b));
    }

    private static ProxyHeader.Result read(String s) throws IOException {
        return read(s.getBytes(StandardCharsets.US_ASCII));
    }

    private static String client(ProxyHeader.Result r) {
        return assertInstanceOf(ProxyHeader.Proxied.class, r).client().getHostAddress();
    }

    /** A v2 header: version 2, {@code command}, {@code family}, then {@code body}. */
    static byte[] v2(int command, int family, byte[] body) {
        ByteBuffer b = ByteBuffer.allocate(16 + body.length);
        b.put(ProxyHeader.V2).put((byte) (0x20 | command)).put((byte) family).putShort((short) body.length).put(body);
        return b.array();
    }

    /** A v2 PROXY header over TCP from {@code src} to {@code dst}, with {@code tlvs} after the addresses. */
    static byte[] v2(String src, String dst, byte[] tlvs) {
        byte[] s = InetAddress.ofLiteral(src).getAddress();
        byte[] d = InetAddress.ofLiteral(dst).getAddress();
        ByteBuffer body = ByteBuffer.allocate(s.length * 2 + 4 + tlvs.length);
        body.put(s).put(d).putShort((short) 51234).putShort((short) 43591).put(tlvs);
        return v2(1, s.length == 4 ? 0x11 : 0x21, body.array());
    }

    @Test
    void v1_names_the_client_of_either_family() throws IOException {
        assertEquals("198.51.100.7", client(read("PROXY TCP4 198.51.100.7 192.168.0.10 51234 43591\r\n")));
        assertEquals("2001:db8:0:0:0:0:0:7", client(read("PROXY TCP6 2001:db8::7 2001:db8::1 51234 43591\r\n")));
        assertInstanceOf(ProxyHeader.Local.class, read("PROXY UNKNOWN\r\n"));
        assertInstanceOf(ProxyHeader.Local.class, read("PROXY UNKNOWN ffff::1 ffff::2 1 2\r\n"));
    }

    @Test
    void v1_leaves_the_stream_after_its_line_unread() throws IOException {
        InputStream in = new ByteArrayInputStream("PROXY TCP4 198.51.100.7 10.0.0.1 1 2\r\n\u0000\u0001\u0013".getBytes(StandardCharsets.ISO_8859_1));
        client(ProxyHeader.read(in));
        assertArrayEquals(new byte[] {0, 1, 19}, in.readAllBytes());
    }

    @Test
    void v1_malformed_is_refused() {
        for (String bad : new String[] {
            "PROXY TCP4 198.51.100.7 10.0.0.1 1\r\n",
            "PROXY TCP4 2001:db8::7 10.0.0.1 1 2\r\n",
            "PROXY TCP6 198.51.100.7 2001:db8::1 1 2\r\n",
            "PROXY TCP4 198.51.100.7 10.0.0.1 1 65536\r\n",
            "PROXY TCP4 198.51.100.7 10.0.0.1 01 2\r\n",
            "PROXY TCP4 host.example 10.0.0.1 1 2\r\n",
            "PROXY TCP4 127.1 10.0.0.1 1 2\r\n",
            "PROXY TCP6 fe80::1%1 2001:db8::1 1 2\r\n",
            "PROXY UDP4 198.51.100.7 10.0.0.1 1 2\r\n",
            "PROXY TCP4  198.51.100.7 10.0.0.1 1 2\r\n",
            "PROXY TCP4 198.51.100.7 10.0.0.1 1 2\rX",
            "PROXY TCP4 198.51.100.7\u0000 10.0.0.1 1 2\r\n",
            "PROXY " + "A".repeat(ProxyHeader.V1_MAX) + "\r\n",
        }) {
            assertThrows(ProtocolException.class, () -> read(bad), bad);
        }
    }

    @Test
    void v2_names_the_client_of_either_family_and_skips_its_tlvs() throws IOException {
        assertEquals("198.51.100.7", client(read(v2("198.51.100.7", "192.168.0.10", new byte[0]))));
        assertEquals("2001:db8:0:0:0:0:0:7", client(read(v2("2001:db8::7", "2001:db8::1", new byte[0]))));
        byte[] tlvs = {0x04, 0x00, 0x03, 'a', 'b', 'c', (byte) 0xE0, 0x00, 0x01, 0x00};
        byte[] withTlvs = v2("198.51.100.7", "192.168.0.10", tlvs);
        ByteArrayOutputStream stream = new ByteArrayOutputStream();
        stream.writeBytes(withTlvs);
        stream.writeBytes(new byte[] {0, 1, 19});
        InputStream in = new ByteArrayInputStream(stream.toByteArray());
        assertEquals("198.51.100.7", client(ProxyHeader.read(in)));
        assertArrayEquals(new byte[] {0, 1, 19}, in.readAllBytes(), "the stream after the header is the game's");
    }

    @Test
    void v2_local_unspec_and_unix_name_no_client() throws IOException {
        assertInstanceOf(ProxyHeader.Local.class, read(v2(0, 0x00, new byte[0])));
        assertInstanceOf(ProxyHeader.Local.class, read(v2(0, 0x11, new byte[12])), "LOCAL whatever its family");
        assertInstanceOf(ProxyHeader.Local.class, read(v2(1, 0x00, new byte[0])));
        assertInstanceOf(ProxyHeader.Local.class, read(v2(1, 0x31, new byte[216])));
    }

    @Test
    void v2_malformed_is_refused() {
        assertThrows(ProtocolException.class, () -> read(v2(2, 0x11, new byte[12])), "command 2");
        byte[] v1 = v2(1, 0x11, new byte[12]);
        v1[12] = 0x11;
        assertThrows(ProtocolException.class, () -> read(v1), "version 1 in a v2 signature");
        assertThrows(ProtocolException.class, () -> read(v2(1, 0x11, new byte[11])), "too short for two IPv4 addresses");
        assertThrows(ProtocolException.class, () -> read(v2(1, 0x21, new byte[35])), "too short for two IPv6 addresses");
        assertThrows(ProtocolException.class, () -> read(v2(1, 0x41, new byte[12])), "no such family");
        assertThrows(ProtocolException.class, () -> read(v2(1, 0x12, new byte[12])), "a datagram's");
        assertThrows(ProtocolException.class, () -> read(v2(1, 0x11, new byte[ProxyHeader.V2_MAX + 1])), "past the bound");
    }

    @Test
    void truncated_headers_are_refused() {
        byte[] whole = v2("198.51.100.7", "192.168.0.10", new byte[0]);
        for (int n = 1; n < whole.length; n++) {
            byte[] cut = java.util.Arrays.copyOf(whole, n);
            assertThrows(EOFException.class, () -> read(cut), n + " bytes of v2");
        }
        String line = "PROXY TCP4 198.51.100.7 10.0.0.1 1 2\r\n";
        for (int n = 1; n < line.length(); n++) {
            String cut = line.substring(0, n);
            assertThrows(EOFException.class, () -> read(cut), n + " bytes of v1");
        }
    }

    @Test
    void a_stream_without_one_loses_only_the_bytes_that_told_it_apart() throws IOException {
        // A custom client's first frame, a session request: 0, 1, opcode 19 (RSCProtocolDecoder's length then opcode).
        assertArrayEquals(new byte[] {0}, assertInstanceOf(ProxyHeader.Absent.class, read(new byte[] {0, 1, 19})).read());
        assertArrayEquals("PROXZ".getBytes(StandardCharsets.US_ASCII),
                assertInstanceOf(ProxyHeader.Absent.class, read("PROXZ")).read());
        assertArrayEquals(new byte[] {0x0D, 0x0A, 0x0D, 0x0B},
                assertInstanceOf(ProxyHeader.Absent.class, read(new byte[] {0x0D, 0x0A, 0x0D, 0x0B, 9})).read());
        assertArrayEquals(new byte[0], assertInstanceOf(ProxyHeader.Absent.class, read(new byte[0])).read(), "an empty stream");
    }
}
