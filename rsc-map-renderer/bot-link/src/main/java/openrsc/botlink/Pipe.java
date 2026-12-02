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

    void close();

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
                close();
                listener.ended(cause);
            }
        }

        @Override
        public void send(byte[] bytes) throws IOException {
            out.write(bytes);
            out.flush();
        }

        @Override
        public void close() {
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

    final class WebSocketPipe implements Pipe, WebSocket.Listener {
        private static final HttpClient CLIENT = HttpClient.newBuilder()
                .connectTimeout(Duration.ofSeconds(15))
                .executor(java.util.concurrent.Executors.newVirtualThreadPerTaskExecutor())
                .build();

        private final Listener listener;
        private final AtomicBoolean ended = new AtomicBoolean();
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
            webSocket.request(1);
            return null;
        }

        @Override
        public CompletionStage<?> onClose(WebSocket webSocket, int statusCode, String reason) {
            end(new IOException("WebSocket closed: " + statusCode + " " + reason));
            return null;
        }

        @Override
        public void onError(WebSocket webSocket, Throwable error) {
            end(error);
        }

        private void end(Throwable cause) {
            if (ended.compareAndSet(false, true)) {
                close();
                listener.ended(cause);
            }
        }

        @Override
        public void send(byte[] bytes) throws IOException {
            WebSocket w = ws;
            if (w == null || ended.get()) {
                throw new IOException("WebSocket closed");
            }
            for (int at = 0; at < bytes.length; at += Wire.MAX_WS_MESSAGE) {
                int n = Math.min(Wire.MAX_WS_MESSAGE, bytes.length - at);
                try {
                    w.sendBinary(ByteBuffer.wrap(bytes, at, n), true).get();
                } catch (ExecutionException e) {
                    end(e.getCause());
                    throw new IOException("WebSocket send failed: " + e.getCause(), e.getCause());
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                    throw new IOException("interrupted", e);
                }
            }
        }

        @Override
        public void close() {
            WebSocket w = ws;
            if (w != null) {
                w.abort();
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
