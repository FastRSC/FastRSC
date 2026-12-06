package fastrsc.web;

import com.sun.net.httpserver.HttpServer;
import java.io.IOException;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;

/**
 * A world's feed the website reads as it reads a game server's ({@code /v1/feed}, JSON lines): one connection at a time,
 * sent each line given to {@link #send}, held open until the feed is closed.
 */
final class TestFeed implements AutoCloseable {

    private final HttpServer server;
    private final BlockingQueue<String> lines = new LinkedBlockingQueue<>();

    TestFeed() throws IOException {
        server = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 4);
        server.createContext("/v1/feed", x -> {
            if (!x.getRequestURI().getPath().equals("/v1/feed")) {
                x.sendResponseHeaders(404, -1);
                x.close();
                return;
            }
            x.getResponseHeaders().set("Content-Type", "application/x-ndjson");
            x.sendResponseHeaders(200, 0);
            try (OutputStream out = x.getResponseBody()) {
                while (true) {
                    String line = lines.take();
                    out.write((line + "\n").getBytes(StandardCharsets.UTF_8));
                    out.flush();
                }
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            } catch (IOException e) {
                // The website hung up.
            }
        });
        server.setExecutor(java.util.concurrent.Executors.newVirtualThreadPerTaskExecutor());
        server.start();
    }

    /** The address the website's settings name for the world: {@code 127.0.0.1:<port>}. */
    String address() {
        return "127.0.0.1:" + server.getAddress().getPort();
    }

    void send(String line) {
        lines.add(line);
    }

    @Override
    public void close() {
        server.stop(0);
    }
}
