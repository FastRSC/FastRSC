package fastrsc.server.net;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Socket;

/** What a listener puts between an accepted socket and the frame decoder: nothing for TCP, the WebSocket layer for its port. */
public interface Wire {

    /** The connection's stream, once whatever it needs first (a TLS handshake, an HTTP upgrade) is done. Reader thread. */
    Link open(Socket socket) throws IOException;

    boolean webSocket();

    /**
     * What a WebSocket's opening said of its client: whether it came over TLS, and its User-Agent, Origin and
     * X-Forwarded-For headers as sent (null where absent), for the login history; and the headers that name a client
     * ({@link TrustedPeers}), by lower-case name, a repeated one's values joined by commas, which only a trusted proxy's
     * connection is read by.
     */
    record Handshake(boolean tls, String userAgent, String origin, String forwardedFor, java.util.Map<String, String> headers) {

        public Handshake {
            headers = java.util.Map.copyOf(headers);
        }

        public Handshake(boolean tls, String userAgent, String origin, String forwardedFor) {
            this(tls, userAgent, origin, forwardedFor, java.util.Map.of());
        }
    }

    /** One connection's byte stream through the wire. */
    interface Link {

        /** What the wire's opening said of the client; null for TCP. */
        default Handshake handshake() {
            return null;
        }

        /** The WebSocket subprotocol the upgrade settled on; null for none, and for TCP. */
        default String subprotocol() {
            return null;
        }

        /** Stream bytes into {@code buf}; -1 at the end. Reader thread. */
        int read(byte[] buf) throws IOException;

        /** Bytes to send, held until {@link #flush}; {@code b} is not kept. Writer thread. */
        default void write(byte[] b) throws IOException {
            write(b, b.length);
        }

        /** The first {@code length} bytes of {@code b} to send, held until {@link #flush}; {@code b} is not kept. */
        void write(byte[] b, int length) throws IOException;

        void flush() throws IOException;

        /**
         * Sends what is written from now uncompressed by the wire, for a stream compressed already, and lets the wire's
         * compressor go; nothing for a wire that compresses nothing. Any thread.
         */
        default void stopDeflating() {}

        /**
         * Ends the stream as its wire ends one, for a close the server asked for: false for TCP, which has nothing to say
         * and whose socket the caller closes; a WebSocket sends a Close of {@code status} (RFC 6455 §7.4.1), drops what is
         * written after it, and closes its socket itself once the peer's Close is read or {@link
         * WebSocketWire#CLOSE_WAIT_MS} has passed. Any thread.
         */
        default boolean close(int status) {
            return false;
        }
    }

    /** TCP: the socket's own streams. */
    Wire TCP = new Wire() {
        public Link open(Socket socket) throws IOException {
            InputStream in = socket.getInputStream();
            OutputStream out = socket.getOutputStream();
            return new Link() {
                public int read(byte[] buf) throws IOException {
                    return in.read(buf);
                }

                public void write(byte[] b, int length) throws IOException {
                    out.write(b, 0, length);
                }

                public void flush() throws IOException {
                    out.flush();
                }
            };
        }

        public boolean webSocket() {
            return false;
        }
    };
}
