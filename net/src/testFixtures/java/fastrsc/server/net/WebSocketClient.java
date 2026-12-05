package fastrsc.server.net;

import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.security.SecureRandom;
import java.security.cert.X509Certificate;
import java.util.Base64;
import java.util.zip.DataFormatException;
import java.util.zip.Deflater;
import java.util.zip.Inflater;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLSocket;
import javax.net.ssl.TrustManager;
import javax.net.ssl.X509TrustManager;

/** A WebSocket client for the tests: plain or TLS (trusting any certificate), masked frames out, permessage-deflate. */
public final class WebSocketClient implements AutoCloseable {

    /** A frame read: its opcode, whether RSV1 marked it compressed, its payload decompressed, its payload's length sent. */
    public record Frame(int opcode, boolean compressed, byte[] payload, int wireLength) {}

    final Socket socket;
    public final InputStream in;
    final OutputStream out;
    /** The response's head as it came. */
    public String response = "";
    /** The client compresses what it sends: the upgrade granted permessage-deflate. */
    public boolean deflate;
    private final Deflater deflater = new Deflater(Deflater.DEFAULT_COMPRESSION, true);
    private final Inflater inflater = new Inflater(true);
    private final SecureRandom random = new SecureRandom();

    public WebSocketClient(int port, boolean tls) throws Exception {
        this(port, tls, "127.0.0.1");
    }

    /** @param from the loopback address it connects from */
    public WebSocketClient(int port, boolean tls, String from) throws Exception {
        Socket s = new Socket(java.net.InetAddress.getByName("127.0.0.1"), port, java.net.InetAddress.getByName(from), 0);
        s.setSoTimeout(10_000);
        if (tls) {
            SSLContext c = SSLContext.getInstance("TLS");
            c.init(null, new TrustManager[] {new X509TrustManager() {
                public void checkClientTrusted(X509Certificate[] chain, String auth) {}

                public void checkServerTrusted(X509Certificate[] chain, String auth) {}

                public X509Certificate[] getAcceptedIssuers() {
                    return new X509Certificate[0];
                }
            }}, null);
            SSLSocket ssl = (SSLSocket) c.getSocketFactory().createSocket(s, "localhost", port, true);
            ssl.startHandshake();
            s = ssl;
        }
        this.socket = s;
        this.in = s.getInputStream();
        this.out = s.getOutputStream();
    }

    /** Sends the request head with the given lines and reads the response's head; its status code. */
    public int request(String... lines) throws IOException {
        StringBuilder b = new StringBuilder();
        for (String l : lines) {
            b.append(l).append("\r\n");
        }
        b.append("\r\n");
        out.write(b.toString().getBytes(StandardCharsets.ISO_8859_1));
        out.flush();
        ByteArrayOutputStream head = new ByteArrayOutputStream();
        while (!head.toString(StandardCharsets.ISO_8859_1).endsWith("\r\n\r\n")) {
            int c = in.read();
            if (c < 0) {
                break;
            }
            head.write(c);
        }
        response = head.toString(StandardCharsets.ISO_8859_1);
        String[] status = response.split(" ", 3);
        return status.length > 1 ? Integer.parseInt(status[1]) : -1;
    }

    public static String key() {
        byte[] k = new byte[16];
        new SecureRandom().nextBytes(k);
        return Base64.getEncoder().encodeToString(k);
    }

    /** A Close frame's body: the status, then a reason. */
    public static byte[] closeBody(int status, String reason) {
        byte[] r = reason.getBytes(StandardCharsets.UTF_8);
        byte[] b = java.util.Arrays.copyOf(new byte[] {(byte) (status >> 8), (byte) status}, 2 + r.length);
        System.arraycopy(r, 0, b, 2, r.length);
        return b;
    }

    /** The usual upgrade on {@code /}, offering the binary subprotocol and these extensions; the status. */
    public int upgrade(String key, String extensions) throws IOException {
        int status = extensions == null
                ? request("GET / HTTP/1.1", "Host: localhost", "Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Key: " + key,
                        "Sec-WebSocket-Version: 13", "Sec-WebSocket-Protocol: binary")
                : request("GET / HTTP/1.1", "Host: localhost", "Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Key: " + key,
                        "Sec-WebSocket-Version: 13", "Sec-WebSocket-Protocol: binary", "Sec-WebSocket-Extensions: " + extensions);
        deflate = response.toLowerCase().contains("sec-websocket-extensions: permessage-deflate");
        return status;
    }

    public void send(int opcode, byte[] payload) throws IOException {
        send(opcode, payload, true, deflate && opcode < 8);
    }

    public void send(int opcode, byte[] payload, boolean masked, boolean compress) throws IOException {
        send(true, opcode, payload, masked, compress, compress);
    }

    /**
     * One frame, {@code fin} or not, its payload compressed with {@code compress} and RSV1 set with {@code rsv1}: a
     * permessage-deflate message's later fragments are compressed with the bit clear (RFC 7692 §6.1).
     */
    public void send(boolean fin, int opcode, byte[] payload, boolean masked, boolean compress, boolean rsv1)
            throws IOException {
        byte[] p = compress ? compress(payload) : payload;
        ByteArrayOutputStream f = new ByteArrayOutputStream();
        f.write((fin ? 0x80 : 0) | (rsv1 ? 0x40 : 0) | opcode);
        int maskBit = masked ? 0x80 : 0;
        if (p.length < 126) {
            f.write(maskBit | p.length);
        } else if (p.length < 65536) {
            f.write(maskBit | 126);
            f.write(p.length >> 8);
            f.write(p.length);
        } else {
            f.write(maskBit | 127);
            for (int i = 7; i >= 0; i--) {
                f.write((int) ((long) p.length >> (i * 8)));
            }
        }
        byte[] mask = new byte[4];
        if (masked) {
            random.nextBytes(mask);
            f.write(mask, 0, 4);
        }
        for (int i = 0; i < p.length; i++) {
            f.write(p[i] ^ (masked ? mask[i & 3] : 0));
        }
        out.write(f.toByteArray());
        out.flush();
    }

    /** The next frame, decompressed; null at the end of the stream. */
    public Frame read() throws IOException {
        int b0 = in.read();
        if (b0 < 0) {
            return null;
        }
        DataInputStream d = new DataInputStream(in);
        int b1 = d.readUnsignedByte();
        long len = b1 & 0x7F;
        if (len == 126) {
            len = d.readUnsignedShort();
        } else if (len == 127) {
            len = d.readLong();
        }
        byte[] p = new byte[(int) len];
        d.readFully(p);
        boolean compressed = (b0 & 0x40) != 0;
        return new Frame(b0 & 0x0F, compressed, compressed ? decompress(p) : p, p.length);
    }

    /** {@code b} deflated as one message, the tail taken off, in the connection's context: to split into fragments. */
    public byte[] deflated(byte[] b) {
        return compress(b);
    }

    private byte[] compress(byte[] b) {
        deflater.setInput(b);
        byte[] buf = new byte[b.length + 64];
        int n = deflater.deflate(buf, 0, buf.length, Deflater.SYNC_FLUSH);
        return java.util.Arrays.copyOf(buf, n - 4);
    }

    private byte[] decompress(byte[] b) throws IOException {
        byte[] all = java.util.Arrays.copyOf(b, b.length + 4);
        all[b.length + 2] = (byte) 0xFF;
        all[b.length + 3] = (byte) 0xFF;
        inflater.setInput(all);
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        byte[] buf = new byte[4096];
        try {
            int n;
            while ((n = inflater.inflate(buf)) > 0) {
                o.write(buf, 0, n);
            }
        } catch (DataFormatException e) {
            throw new IOException(e);
        }
        return o.toByteArray();
    }

    @Override
    public void close() throws IOException {
        socket.close();
    }
}
