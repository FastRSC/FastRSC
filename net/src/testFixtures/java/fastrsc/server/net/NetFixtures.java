package fastrsc.server.net;

import java.io.InputStream;
import java.net.InetAddress;
import java.nio.ByteBuffer;
import javax.net.ssl.SSLContext;

/** What the connection layer's tests and the server's share: a TLS context of a self-signed pair, PROXY v2 headers. */
public final class NetFixtures {

    private NetFixtures() {}

    /** A server context of this folder's self-signed {@code cert.pem} and {@code key.pem}. */
    public static SSLContext tls() {
        try (InputStream cert = NetFixtures.class.getResourceAsStream("cert.pem");
                InputStream key = NetFixtures.class.getResourceAsStream("key.pem")) {
            return Tls.context(cert.readAllBytes(), key.readAllBytes());
        } catch (Exception e) {
            throw new IllegalStateException(e);
        }
    }

    /** A v2 PROXY header: its command (0 LOCAL, 1 PROXY), its family and transport byte, and its body. */
    public static byte[] proxyV2(int command, int family, byte[] body) {
        ByteBuffer b = ByteBuffer.allocate(16 + body.length);
        b.put(ProxyHeader.V2).put((byte) (0x20 | command)).put((byte) family).putShort((short) body.length).put(body);
        return b.array();
    }

    /** A v2 PROXY header over TCP from {@code src} to {@code dst}, with {@code tlvs} after the addresses. */
    public static byte[] proxyV2(String src, String dst, byte[] tlvs) {
        byte[] s = InetAddress.ofLiteral(src).getAddress();
        byte[] d = InetAddress.ofLiteral(dst).getAddress();
        ByteBuffer body = ByteBuffer.allocate(s.length * 2 + 4 + tlvs.length);
        body.put(s).put(d).putShort((short) 51234).putShort((short) 43591).put(tlvs);
        return proxyV2(1, s.length == 4 ? 0x11 : 0x21, body.array());
    }
}
