package fastrsc.server.net;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/**
 * One origin in front of several JVMs' endpoints, as the deployment's proxy routes {@code /ws/<name>} to the JVM that
 * serves it: each connection on loopback handed whole to the endpoint its upgrade's path names, its bytes passed both
 * ways untouched. A path no endpoint has is closed.
 */
public final class LinkRouter implements AutoCloseable {

    private final ServerSocket server;
    private final Map<String, Integer> ports = new ConcurrentHashMap<>();

    public LinkRouter() throws IOException {
        server = new ServerSocket(0, 50, InetAddress.getLoopbackAddress());
        Thread.ofVirtual().name("link router").start(this::accept);
    }

    /** {@code /ws/<name>} from now on routed to the endpoint on {@code port}. */
    public void route(String name, int port) {
        ports.put("/ws/" + name, port);
    }

    public int port() {
        return server.getLocalPort();
    }

    private void accept() {
        while (!server.isClosed()) {
            try {
                Socket in = server.accept();
                Thread.ofVirtual().start(() -> pass(in));
            } catch (IOException e) {
                return;
            }
        }
    }

    private void pass(Socket in) {
        try (in) {
            InputStream from = in.getInputStream();
            ByteArrayOutputStream head = new ByteArrayOutputStream();
            int b;
            while ((b = from.read()) >= 0) {
                head.write(b);
                if (b == '\n') {
                    break;
                }
            }
            String[] line = head.toString(StandardCharsets.US_ASCII).trim().split(" ");
            String path = line.length > 1 ? line[1].replaceFirst("\\?.*", "") : "";
            Integer port = ports.get(path);
            if (port == null) {
                return;
            }
            try (Socket out = new Socket(InetAddress.getLoopbackAddress(), port)) {
                OutputStream to = out.getOutputStream();
                to.write(head.toByteArray());
                to.flush();
                Thread back = Thread.ofVirtual().start(() -> copy(out, in));
                copy(in, out);
                back.join();
            }
        } catch (IOException | InterruptedException e) {
            // the connection ended
        }
    }

    private static void copy(Socket from, Socket to) {
        try {
            InputStream in = from.getInputStream();
            OutputStream out = to.getOutputStream();
            byte[] buf = new byte[16 << 10];
            for (int n; (n = in.read(buf)) >= 0; ) {
                out.write(buf, 0, n);
                out.flush();
            }
            to.shutdownOutput();
        } catch (IOException e) {
            try {
                from.close();
                to.close();
            } catch (IOException ignored) {
                // closing anyway
            }
        }
    }

    @Override
    public void close() throws IOException {
        server.close();
    }
}
