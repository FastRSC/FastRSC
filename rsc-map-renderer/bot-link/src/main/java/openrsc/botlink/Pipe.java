// SPDX-License-Identifier: MIT
package openrsc.botlink;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.WebSocket;
import java.nio.ByteBuffer;
import java.security.cert.X509Certificate;
import java.time.Duration;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.concurrent.atomic.AtomicBoolean;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLSocket;
import javax.net.ssl.TrustManager;
import javax.net.ssl.X509TrustManager;

/**
 * One link's byte stream: a socket (plain or TLS) or a WebSocket's binary messages, whose boundaries carry nothing.
 * {@link #send} is called by one thread at a time; the listener hears bytes from one thread at a time, then once that
 * the stream ended.
 */
interface Pipe {

    void send(byte[] bytes) throws IOException;

    /** Ends the pipe, for {@code why}: what a WebSocket's Close says, if it sends one. Idempotent. */
    void close(Why why);

    /** Why this side ends a pipe. */
    enum Why {
        /** This side is done with the link, or the server ended it in order. */
        DONE,
        /** The server sent what the protocol does not allow. */
        PROTOCOL,
        /** The server went silent or the connection broke: the connection drops, nothing more sent. */
        FAILED
    }

    /** The port of the server the pipe reached. */
    int remotePort();

    int localPort();

    interface Listener {
        void bytes(byte[] b, int off, int n);

        void ended(Throwable cause);
    }

    /**
     * Opens a pipe to {@code uri}: {@code ws://} and {@code wss://} as a WebSocket with the bot subprotocol,
     * {@code tcp://host:port} in the clear, {@code tls://host:port} over TLS.
     */
    static Pipe open(URI uri, Duration timeout, boolean trustAnyCertificate, Listener listener) throws IOException {
        String scheme = uri.getScheme() == null ? "" : uri.getScheme().toLowerCase(java.util.Locale.ROOT);
        return switch (scheme) {
            case "ws", "wss" -> WebSocketPipe.open(uri, timeout, trustAnyCertificate, listener);
            case "tcp", "tls" -> SocketPipe.open(uri, timeout, scheme.equals("tls"), trustAnyCertificate, listener);
            default -> throw new IOException("a bot link is ws://, wss://, tcp:// or tls://, not " + uri);
        };
    }

    /** Whether {@code uri} is {@code tcp://} or {@code ws://}: no TLS. */
    static boolean plaintext(URI uri) {
        String scheme = uri.getScheme() == null ? "" : uri.getScheme().toLowerCase(java.util.Locale.ROOT);
        return scheme.equals("tcp") || scheme.equals("ws");
    }

    /** Whether {@code uri}'s host is a loopback address; false for none, or one that does not resolve. */
    static boolean loopback(URI uri) {
        if (uri.getHost() == null) {
            return false;
        }
        try {
            return java.net.InetAddress.getByName(uri.getHost()).isLoopbackAddress();
        } catch (java.net.UnknownHostException e) {
            return false;
        }
    }

    /** A context that takes any certificate: a local server's self-signed one, in tests. */
    static SSLContext trustingContext() throws IOException {
        try {
            SSLContext c = SSLContext.getInstance("TLS");
            c.init(
                    null,
                    new TrustManager[] {
                        new X509TrustManager() {
                            @Override
                            public void checkClientTrusted(X509Certificate[] chain, String authType) {}

                            @Override
                            public void checkServerTrusted(X509Certificate[] chain, String authType) {}

                            @Override
                            public X509Certificate[] getAcceptedIssuers() {
                                return new X509Certificate[0];
                            }
                        }
                    },
                    null);
            return c;
        } catch (java.security.GeneralSecurityException e) {
            throw new IOException(e);
        }
    }

    final class SocketPipe implements Pipe {
        private final Socket socket;
        private final OutputStream out;
        private final AtomicBoolean ended = new AtomicBoolean();
        private final Listener listener;

        private SocketPipe(Socket socket, Listener listener) throws IOException {
            this.socket = socket;
            this.out = socket.getOutputStream();
            this.listener = listener;
        }

        static Pipe open(URI uri, Duration timeout, boolean tls, boolean trustAny, Listener listener)
                throws IOException {
            if (uri.getHost() == null || uri.getPort() <= 0) {
                throw new IOException("a tcp:// or tls:// link names a host and a port: " + uri);
            }
            Socket s = new Socket();
            try {
                s.connect(new InetSocketAddress(uri.getHost(), uri.getPort()), (int) timeout.toMillis());
                s.setTcpNoDelay(true);
                if (tls) {
                    SSLContext ctx = trustAny ? trustingContext() : SSLContext.getDefault();
                    SSLSocket ssl =
                            (SSLSocket) ctx.getSocketFactory().createSocket(s, uri.getHost(), uri.getPort(), true);
                    ssl.setSoTimeout((int) timeout.toMillis());
                    ssl.startHandshake();
                    ssl.setSoTimeout(0);
                    s = ssl;
                }
            } catch (IOException | java.security.NoSuchAlgorithmException e) {
                try {
                    s.close();
                } catch (IOException ignored) {
                    // the connect failed already
                }
                throw e instanceof IOException io ? io : new IOException(e);
            }
            SocketPipe p = new SocketPipe(s, listener);
            Thread.ofVirtual().name("botlink-read-" + uri.getPort()).start(p::readLoop);
            return p;
        }

        private void readLoop() {
            Throwable cause = null;
            try (InputStream in = socket.getInputStream()) {
                byte[] buf = new byte[16384];
                int n;
                while ((n = in.read(buf)) >= 0) {
                    if (n > 0) {
                        listener.bytes(buf, 0, n);
                    }
                }
            } catch (IOException | RuntimeException e) {
                cause = e;
            } finally {
                end(cause);
            }
        }

        private void end(Throwable cause) {
            if (ended.compareAndSet(false, true)) {
                close(Why.FAILED);
                listener.ended(cause);
            }
        }

        @Override
        public void send(byte[] bytes) throws IOException {
            out.write(bytes);
            out.flush();
        }

        @Override
        public void close(Why why) {
            try {
                socket.close();
            } catch (IOException ignored) {
                // closing anyway
            }
        }

        @Override
        public int remotePort() {
            return socket.getPort();
        }

        @Override
        public int localPort() {
            return socket.getLocalPort();
        }
    }

    /**
     * A WebSocket link (RFC 6455), ended in order with a Close each way. The server's Close is answered by the client
     * library once {@link #onClose} returns: with its status, or 1000 for 1005 or 1006
     * ({@code WebSocketImpl.processClose}). This side's {@link #close} sends 1000 for {@link Why#DONE} and 1008 for
     * {@link Why#PROTOCOL}, the client library sending no 1002 or 1003, then drops the connection once the server's
     * Close is in, or {@link #CLOSE_WAIT_MS} on; {@link Why#FAILED} drops it at once. The server sends binary messages
     * alone: a text one fails the link with 1008.
     */
    final class WebSocketPipe implements Pipe, WebSocket.Listener {
        /** How long a Close this side sent waits for the server's. */
        static final long CLOSE_WAIT_MS = 2_000;

        private static final int NORMAL_CLOSURE = 1000;
        private static final int POLICY_VIOLATION = 1008;
        /** Runs aborts off the JDK's one shared delay thread: a TLS connection's abort writes its close_notify. */
        private static final java.util.concurrent.Executor ABORTS =
                r -> Thread.ofVirtual().name("botlink-ws-abort").start(r);

        private static final HttpClient CLIENT = HttpClient.newBuilder()
                .connectTimeout(Duration.ofSeconds(15))
                .executor(java.util.concurrent.Executors.newVirtualThreadPerTaskExecutor())
                .build();

        private final Listener listener;
        private final AtomicBoolean ended = new AtomicBoolean();
        private final AtomicBoolean closing = new AtomicBoolean();
        /** Completes once the server's Close is in. */
        private final CompletableFuture<Void> closeIn = new CompletableFuture<>();

        private final int remotePort;
        private volatile WebSocket ws;

        private WebSocketPipe(Listener listener, int remotePort) {
            this.listener = listener;
            this.remotePort = remotePort;
        }

        static Pipe open(URI uri, Duration timeout, boolean trustAny, Listener listener) throws IOException {
            boolean secure = uri.getScheme().equalsIgnoreCase("wss");
            int port = uri.getPort() > 0 ? uri.getPort() : secure ? 443 : 80;
            WebSocketPipe p = new WebSocketPipe(listener, port);
            HttpClient client = trustAny
                    ? HttpClient.newBuilder()
                            .sslContext(trustingContext())
                            .connectTimeout(timeout)
                            .executor(java.util.concurrent.Executors.newVirtualThreadPerTaskExecutor())
                            .build()
                    : CLIENT;
            try {
                WebSocket ws = client.newWebSocketBuilder()
                        .subprotocols(Wire.SUBPROTOCOL)
                        .connectTimeout(timeout)
                        .buildAsync(uri, p)
                        .get(timeout.toMillis() + 1000, TimeUnit.MILLISECONDS);
                if (!Wire.SUBPROTOCOL.equals(ws.getSubprotocol())) {
                    ws.abort();
                    throw new IOException(uri + " did not take the " + Wire.SUBPROTOCOL + " subprotocol (said \""
                            + ws.getSubprotocol() + "\"): no bot transport there");
                }
                p.ws = ws;
                return p;
            } catch (ExecutionException e) {
                throw new IOException("WebSocket to " + uri + " failed: " + e.getCause(), e.getCause());
            } catch (TimeoutException e) {
                throw new IOException("WebSocket to " + uri + " timed out", e);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                throw new IOException("interrupted", e);
            }
        }

        @Override
        public void onOpen(WebSocket webSocket) {
            webSocket.request(1);
        }

        @Override
        public CompletionStage<?> onBinary(WebSocket webSocket, ByteBuffer data, boolean last) {
            if (closing.get()) {
                webSocket.request(1);
                return null;
            }
            byte[] b = new byte[data.remaining()];
            data.get(b);
            try {
                listener.bytes(b, 0, b.length);
            } finally {
                webSocket.request(1);
            }
            return null;
        }

        @Override
        public CompletionStage<?> onText(WebSocket webSocket, CharSequence data, boolean last) {
            if (closing.compareAndSet(false, true)) {
                closeWith(webSocket, POLICY_VIOLATION);
            }
            ended(new IOException("a text message from the server, which sends binary alone"));
            // The server's Close, which answers ours, is read only on demand.
            webSocket.request(1);
            return null;
        }

        @Override
        public CompletionStage<?> onClose(WebSocket webSocket, int statusCode, String reason) {
            closing.set(true);
            closeIn.complete(null);
            CompletableFuture.delayedExecutor(CLOSE_WAIT_MS, TimeUnit.MILLISECONDS, ABORTS)
                    .execute(webSocket::abort);
            ended(new IOException("WebSocket closed: " + statusCode + " " + reason));
            return null;
        }

        @Override
        public void onError(WebSocket webSocket, Throwable error) {
            closing.set(true);
            webSocket.abort();
            ended(error);
        }

        private void ended(Throwable cause) {
            if (ended.compareAndSet(false, true)) {
                listener.ended(cause);
            }
        }

        /**
         * Sends a Close of {@code status}, then drops the connection once the server's Close answers it, or
         * {@link #CLOSE_WAIT_MS} on.
         */
        private void closeWith(WebSocket w, int status) {
            var _ = w.sendClose(status, "")
                    .whenCompleteAsync(
                            (r, e) -> {
                                if (e != null) {
                                    w.abort();
                                }
                            },
                            ABORTS);
            var _ = closeIn.completeOnTimeout(null, CLOSE_WAIT_MS, TimeUnit.MILLISECONDS)
                    .thenRunAsync(w::abort, ABORTS);
        }

        @Override
        public void send(byte[] bytes) throws IOException {
            WebSocket w = ws;
            if (w == null || ended.get() || closing.get()) {
                throw new IOException("WebSocket closed");
            }
            for (int at = 0; at < bytes.length; at += Wire.MAX_WS_MESSAGE) {
                int n = Math.min(Wire.MAX_WS_MESSAGE, bytes.length - at);
                try {
                    w.sendBinary(ByteBuffer.wrap(bytes, at, n), true).get();
                } catch (ExecutionException e) {
                    // A Close went one way or the other: what closes the connection is the close handshake's.
                    if (!closing.compareAndSet(false, true)) {
                        throw new IOException("WebSocket closed", e.getCause());
                    }
                    w.abort();
                    ended(e.getCause());
                    throw new IOException("WebSocket send failed: " + e.getCause(), e.getCause());
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                    throw new IOException("interrupted", e);
                }
            }
        }

        @Override
        public void close(Why why) {
            WebSocket w = ws;
            if (w == null || !closing.compareAndSet(false, true)) {
                return;
            }
            switch (why) {
                case DONE -> closeWith(w, NORMAL_CLOSURE);
                case PROTOCOL -> closeWith(w, POLICY_VIOLATION);
                case FAILED -> w.abort();
            }
        }

        @Override
        public int remotePort() {
            return remotePort;
        }

        @Override
        public int localPort() {
            return -1;
        }
    }
}
