package fastrsc.server.net;

import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.net.Inet4Address;
import java.net.InetAddress;
import java.net.ProtocolException;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;

/**
 * The PROXY protocol's header, v1 (a text line) or v2 (binary), that a trusted proxy sends ahead of a game port's stream
 * to name the client it took the connection from (HAProxy's proxy-protocol.txt); {@link ClientAddresses}' game port.
 * It is read a byte at a time until it can no longer be one, so a stream that opens with none loses only the bytes that
 * told it apart, which {@link Absent} hands back.
 */
public final class ProxyHeader {

    static final byte[] V1 = "PROXY ".getBytes(StandardCharsets.US_ASCII);
    static final byte[] V2 = {0x0D, 0x0A, 0x0D, 0x0A, 0x00, 0x0D, 0x0A, 0x51, 0x55, 0x49, 0x54, 0x0A};
    /** v1's longest line, CRLF included. */
    static final int V1_MAX = 107;
    /** The most of v2's addresses and TLVs taken; the protocol allows 65,535, no proxy in practice near it. */
    static final int V2_MAX = 4096;

    /** What a stream opened with. */
    public sealed interface Result {}

    /** A header naming the client. */
    public record Proxied(InetAddress client) implements Result {}

    /** A header that names none: v2's LOCAL (the proxy's own health check), v1's UNKNOWN, v2's UNSPEC and UNIX families. */
    public record Local() implements Result {}

    /** No header: the bytes read before that was plain, which are the stream's first. */
    public record Absent(byte[] read) implements Result {}

    private ProxyHeader() {}

    /**
     * Reads the header at the head of {@code in}.
     *
     * @throws ProtocolException for a header begun and malformed
     * @throws EOFException for a stream ended inside one
     */
    public static Result read(InputStream in) throws IOException {
        byte[] seen = new byte[V2.length];
        int n = 0;
        boolean v1 = true;
        boolean v2 = true;
        while (true) {
            int b = in.read();
            if (b < 0) {
                if (n == 0) {
                    return new Absent(new byte[0]);
                }
                throw new EOFException("the stream ended inside a PROXY header's signature");
            }
            seen[n] = (byte) b;
            v1 &= n < V1.length && V1[n] == (byte) b;
            v2 &= V2[n] == (byte) b;
            n++;
            if (!v1 && !v2) {
                return new Absent(Arrays.copyOf(seen, n));
            }
            if (v1 && n == V1.length) {
                return v1(in);
            }
            if (v2 && n == V2.length) {
                return v2(in);
            }
        }
    }

    /** The rest of a v1 line, after "PROXY ". */
    private static Result v1(InputStream in) throws IOException {
        StringBuilder line = new StringBuilder();
        int max = V1_MAX - V1.length;
        while (true) {
            int b = in.read();
            if (b < 0) {
                throw new EOFException("the stream ended inside a PROXY line");
            }
            if (--max < 0) {
                throw new ProtocolException("a PROXY line past " + V1_MAX + " bytes");
            }
            if (b == '\r') {
                int lf = in.read();
                if (lf < 0) {
                    throw new EOFException("the stream ended inside a PROXY line");
                }
                if (lf != '\n') {
                    throw new ProtocolException("a PROXY line's CR without its LF");
                }
                break;
            }
            if (b < 0x20 || b > 0x7E) {
                throw new ProtocolException("a PROXY line holds byte " + b);
            }
            line.append((char) b);
        }
        String[] f = line.toString().split(" ", -1);
        if (f[0].equals("UNKNOWN")) {
            return new Local();
        }
        if (f.length != 5 || !(f[0].equals("TCP4") || f[0].equals("TCP6"))) {
            throw new ProtocolException("a PROXY line is TCP4 or TCP6 and four fields, or UNKNOWN: " + line);
        }
        InetAddress src = ClientAddresses.literal(f[1]);
        InetAddress dst = ClientAddresses.literal(f[2]);
        boolean four = f[0].equals("TCP4");
        if (src == null || dst == null || four != (src instanceof Inet4Address && !f[1].contains(":"))
                || four != (dst instanceof Inet4Address && !f[2].contains(":")) || !port(f[3]) || !port(f[4])) {
            throw new ProtocolException("a PROXY line's addresses or ports are not its family's: " + line);
        }
        return new Proxied(src);
    }

    private static boolean port(String s) {
        return !s.isEmpty() && s.length() <= 5 && s.chars().allMatch(c -> c >= '0' && c <= '9')
                && (s.length() == 1 || s.charAt(0) != '0') && Integer.parseInt(s) <= 65535;
    }

    /** The rest of a v2 header, after its signature. */
    private static Result v2(InputStream in) throws IOException {
        byte[] head = readFully(in, 4);
        int version = (head[0] & 0xF0) >> 4;
        int command = head[0] & 0x0F;
        int family = head[1] & 0xFF;
        int length = (head[2] & 0xFF) << 8 | head[3] & 0xFF;
        if (version != 2 || command > 1) {
            throw new ProtocolException("a PROXY v2 header of version " + version + ", command " + command);
        }
        if (length > V2_MAX) {
            throw new ProtocolException("a PROXY v2 header of " + length + " bytes, past " + V2_MAX);
        }
        byte[] body = readFully(in, length);
        if (command == 0) {
            return new Local();
        }
        // The address family's high nibble, the transport's low: 1 INET, 2 INET6; 1 STREAM, 2 DGRAM.
        int af = family >> 4;
        int transport = family & 0x0F;
        if (af == 0 || af == 3 || transport == 0) {
            return new Local();
        }
        // A datagram's addresses name no client of a stream port.
        if ((af != 1 && af != 2) || transport != 1) {
            throw new ProtocolException("a PROXY v2 header of family " + family);
        }
        int size = af == 1 ? 4 : 16;
        if (length < 2 * size + 4) {
            throw new ProtocolException("a PROXY v2 header too short for its addresses: " + length + " bytes");
        }
        return new Proxied(InetAddress.getByAddress(Arrays.copyOf(body, size)));
    }

    private static byte[] readFully(InputStream in, int n) throws IOException {
        byte[] b = in.readNBytes(n);
        if (b.length < n) {
            throw new EOFException("the stream ended inside a PROXY v2 header");
        }
        return b;
    }
}
