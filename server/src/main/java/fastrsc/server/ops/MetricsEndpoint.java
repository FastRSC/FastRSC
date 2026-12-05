package fastrsc.server.ops;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;
import java.io.IOException;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.Executors;

/**
 * This JVM's metrics over HTTP: {@code GET /metrics} answers {@link Metrics#scrape()} in Prometheus's text format, on
 * one thread of its own. It listens where {@code listen} says, {@code host:port}, by default on the loopback address
 * only: nothing in it is for players.
 */
public final class MetricsEndpoint implements AutoCloseable {

    /** {@code 127.0.0.1:9460}, the default, or {@code off}. */
    public static final String DEFAULT = "127.0.0.1:9460";

    private final HttpServer server;

    private MetricsEndpoint(HttpServer server) {
        this.server = server;
    }

    /**
     * Listens at {@code listen} ({@code host:port}, {@code port} alone for the loopback address, or {@code off}); null for
     * off.
     */
    public static MetricsEndpoint start(String listen) throws IOException {
        InetSocketAddress at = address(listen);
        if (at == null) {
            return null;
        }
        HttpServer s = HttpServer.create(at, 16);
        s.createContext("/metrics", MetricsEndpoint::answer);
        s.setExecutor(Executors.newSingleThreadExecutor(r -> Thread.ofPlatform().name("metrics").daemon().unstarted(r)));
        s.start();
        return new MetricsEndpoint(s);
    }

    /** {@code host:port}, a port alone on the loopback address, or null for {@code off}. */
    public static InetSocketAddress address(String listen) {
        String v = listen.trim();
        if (v.equalsIgnoreCase("off")) {
            return null;
        }
        int colon = v.lastIndexOf(':');
        try {
            if (colon < 0) {
                return new InetSocketAddress("127.0.0.1", Integer.parseInt(v));
            }
            String host = v.substring(0, colon);
            if (host.startsWith("[") && host.endsWith("]")) {
                host = host.substring(1, host.length() - 1);
            }
            return new InetSocketAddress(host, Integer.parseInt(v.substring(colon + 1)));
        } catch (NumberFormatException e) {
            throw new IllegalArgumentException("the metrics endpoint listens at host:port, a port, or off; not " + listen);
        }
    }

    public int port() {
        return server.getAddress().getPort();
    }

    private static void answer(HttpExchange x) throws IOException {
        try (x) {
            if (!x.getRequestMethod().equals("GET") && !x.getRequestMethod().equals("HEAD")) {
                x.sendResponseHeaders(405, -1);
                return;
            }
            byte[] body = Metrics.scrape().getBytes(StandardCharsets.UTF_8);
            x.getResponseHeaders().set("Content-Type", "text/plain; version=0.0.4; charset=utf-8");
            if (x.getRequestMethod().equals("HEAD")) {
                x.sendResponseHeaders(200, -1);
                return;
            }
            x.sendResponseHeaders(200, body.length);
            try (OutputStream out = x.getResponseBody()) {
                out.write(body);
            }
        }
    }

    @Override
    public void close() {
        server.stop(0);
    }
}
