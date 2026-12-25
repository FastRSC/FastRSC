package fastrsc.web;

import java.io.ByteArrayOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.LinkedBlockingQueue;
import org.jspecify.annotations.Nullable;

/**
 * The website's requests and answers as the tests make them, written down for comparing one site with another (Java's
 * WebMain and rust/web's fastrsc-web, {@link RustSite}): with {@code -Dfastrsc.web.pairs=<dir>} each {@link WebFixture}
 * puts a {@link Proxy} in front of the site it starts, which every request of the test reaches it through ({@link
 * WebFixture.Site#port}), and appends each exchange, as its bytes passed, to {@code <dir>/<test class>.pairs}:
 *
 * <pre>
 * ### &lt;test class&gt;.&lt;method&gt; #&lt;n&gt;
 * &gt; &lt;the request's bytes&gt;
 * &lt; &lt;the response's bytes&gt;
 * </pre>
 *
 * each escaped onto one line as {@link WebWireRecorder#escape} does; {@code n} counts the test class's exchanges in the
 * order their answers ended; a test skipped on the site is named ({@link #skipped}). rust/web/tests/web_pairs_compare.py compares two such folders.
 */
final class WirePairs {

    /** The folder the pairs go to; none, nothing is written. */
    static final String DIR = "fastrsc.web.pairs";

    /** Files this JVM has written to: each emptied at its first. */
    private static final Set<Path> BEGUN = ConcurrentHashMap.newKeySet();

    private final Path file;
    private int count;
    private volatile String label;

    private WirePairs(Path file, String label) {
        this.file = file;
        this.label = label;
    }

    /** The pairs of the test calling, by its class; null when none are written or no test is calling. */
    static @Nullable WirePairs forCaller() throws IOException {
        String dir = System.getProperty(DIR);
        String[] test = caller();
        if (dir == null || dir.isBlank() || test == null) {
            return null;
        }
        Path file = Files.createDirectories(Path.of(dir)).resolve(test[0] + ".pairs");
        if (BEGUN.add(file)) {
            Files.write(file, new byte[0]);
        }
        return new WirePairs(file, test[1]);
    }

    /**
     * The test calling: its class (the outermost's simple name) and its label, that name with any nested class's and the
     * method's: the outermost frame of a class named for a test, the method JUnit called rather than a helper of it.
     */
    static String @Nullable [] caller() {
        return StackWalker.getInstance().walk(frames -> frames
                .filter(f -> f.getClassName().split("\\$")[0].endsWith("Test"))
                .reduce((inner, outer) -> outer)
                .map(f -> {
                    String name = f.getClassName();
                    String outer = name.split("\\$")[0];
                    String simple = outer.substring(outer.lastIndexOf('.') + 1);
                    return new String[] {simple, simple + name.substring(outer.length()).replace('$', '.') + "." + f.getMethodName()};
                })
                .orElse(null));
    }

    /** Each exchange from here is labelled with the test method now calling, where one is. */
    void relabel() {
        String[] test = caller();
        if (test != null) {
            label = test[1];
        }
    }

    private synchronized void write(String at, byte[] request, byte[] response) {
        count++;
        String text = "### " + at + " #" + count + "\n> " + WebWireRecorder.escape(request) + "\n< "
                + WebWireRecorder.escape(response) + "\n";
        try {
            Files.writeString(file, text, StandardCharsets.UTF_8, StandardOpenOption.APPEND);
        } catch (IOException e) {
            throw new java.io.UncheckedIOException(e);
        }
    }

    /** The test calling is skipped on this site: written as {@code ## skipped <test>}, which the comparison leaves out. */
    synchronized void skipped() {
        relabel();
        try {
            Files.writeString(file, "## skipped " + label + "\n", StandardCharsets.UTF_8, StandardOpenOption.APPEND);
        } catch (IOException e) {
            throw new java.io.UncheckedIOException(e);
        }
    }

    /** A proxy in front of the site on {@code upstream}, closed with the site. */
    Proxy proxy(int upstream) throws IOException {
        return new Proxy(upstream);
    }

    /**
     * Passes each connection to the site on a connection of its own, an exchange at a time: the request read whole (its
     * {@code Content-Length} or chunks) and sent on, the answer passed back as it comes and read to its end by its
     * framing, both written down. After a {@code 101} the bytes pass both ways unread; a close by either end closes
     * the other's.
     */
    final class Proxy implements AutoCloseable {

        private final int upstream;
        private final ServerSocket server;
        private final Set<Socket> open = ConcurrentHashMap.newKeySet();

        private Proxy(int upstream) throws IOException {
            this.upstream = upstream;
            server = new ServerSocket();
            server.bind(new InetSocketAddress("127.0.0.1", 0));
            Thread.ofVirtual().start(this::accept);
        }

        int port() {
            return server.getLocalPort();
        }

        private void accept() {
            while (!server.isClosed()) {
                try {
                    Socket in = server.accept();
                    open.add(in);
                    Thread.ofVirtual().start(() -> serve(in));
                } catch (IOException e) {
                    // the proxy closed
                }
            }
        }

        /** A request sent on: the test it is of, its method, its bytes, and its answer's status once read. */
        private record Sent(String at, String method, byte[] request, CompletableFuture<Integer> status) {}

        /**
         * The requests of one connection, each read whole and sent on; the answers are read on a thread of their own
         * ({@link #answers}), which also sees the site close the connection between exchanges and closes the client's.
         */
        private void serve(Socket client) {
            Socket site;
            try {
                site = new Socket("127.0.0.1", upstream);
            } catch (IOException e) {
                close(client);
                return;
            }
            open.add(site);
            BlockingQueue<Sent> sent = new LinkedBlockingQueue<>();
            Thread.ofVirtual().start(() -> answers(site, client, sent));
            try {
                InputStream cin = client.getInputStream();
                OutputStream sout = site.getOutputStream();
                while (true) {
                    ByteArrayOutputStream request = new ByteArrayOutputStream();
                    String head = head(cin, request);
                    if (head == null) {
                        break;
                    }
                    body(cin, request, head, false, null);
                    Sent s = new Sent(label, head.substring(0, Math.max(0, head.indexOf(' '))), request.toByteArray(),
                            new CompletableFuture<>());
                    sent.add(s);
                    sout.write(s.request());
                    sout.flush();
                    if (header(head, "upgrade") != null && s.status().get() == 101) {
                        pipe(client, site);
                        return;
                    }
                }
            } catch (IOException | InterruptedException | ExecutionException e) {
                // either end closed
            }
            close(client);
            close(site);
        }

        /** The answers of one connection, each passed back as it comes and written down with its request. */
        private void answers(Socket site, Socket client, BlockingQueue<Sent> sent) {
            Sent s = null;
            ByteArrayOutputStream response = new ByteArrayOutputStream();
            try {
                InputStream sin = site.getInputStream();
                OutputStream cout = client.getOutputStream();
                while (true) {
                    s = null;
                    response = new ByteArrayOutputStream();
                    String answer = head(sin, response);
                    if (answer == null) {
                        return;
                    }
                    s = sent.take();
                    cout.write(response.toByteArray());
                    cout.flush();
                    int status = Integer.parseInt(answer.split(" ")[1]);
                    while (status >= 100 && status < 200 && status != 101) {
                        int from = response.size();
                        answer = head(sin, response);
                        if (answer == null) {
                            throw new EOFException();
                        }
                        cout.write(response.toByteArray(), from, response.size() - from);
                        cout.flush();
                        status = Integer.parseInt(answer.split(" ")[1]);
                    }
                    boolean none = s.method().equals("HEAD") || status == 101 || status == 204 || status == 304;
                    boolean ends = !none && body(sin, response, answer, true, cout);
                    String connection = header(answer, "connection");
                    ends |= connection != null && connection.equalsIgnoreCase("close");
                    write(s.at(), s.request(), response.toByteArray());
                    s.status().complete(status);
                    if (status == 101) {
                        pipe(site, client);
                        return;
                    }
                    if (ends) {
                        return;
                    }
                }
            } catch (IOException | InterruptedException e) {
                if (s != null) {
                    write(s.at(), s.request(), response.toByteArray());
                }
            } finally {
                if (s != null) {
                    s.status().complete(-1);
                }
                close(client);
                close(site);
            }
        }

        private void pipe(Socket from, Socket to) {
            try {
                from.getInputStream().transferTo(to.getOutputStream());
            } catch (IOException e) {
                // either end closed
            } finally {
                close(from);
                close(to);
            }
        }

        private void close(Socket s) {
            open.remove(s);
            try {
                s.close();
            } catch (IOException e) {
                // closing anyway
            }
        }

        @Override
        public void close() {
            try {
                server.close();
            } catch (IOException e) {
                // closing anyway
            }
            for (Socket s : List.copyOf(open)) {
                close(s);
            }
        }
    }

    /** A message's head, read into {@code got} through its blank line, as text without it; null at the stream's end before one. */
    private static @Nullable String head(InputStream in, ByteArrayOutputStream got) throws IOException {
        int start = got.size();
        int last = 0;
        while (true) {
            int b = in.read();
            if (b < 0) {
                if (got.size() == start) {
                    return null;
                }
                throw new EOFException();
            }
            got.write(b);
            last = (last << 8) | b;
            if (last == 0x0d0a0d0a && got.size() - start >= 4) {
                byte[] all = got.toByteArray();
                return new String(all, start, all.length - start - 4, StandardCharsets.ISO_8859_1);
            }
        }
    }

    private static @Nullable String header(String head, String name) {
        String[] lines = head.split("\r\n");
        for (int i = 1; i < lines.length; i++) {
            int colon = lines[i].indexOf(':');
            if (colon > 0 && lines[i].substring(0, colon).trim().toLowerCase(Locale.ROOT).equals(name)) {
                return lines[i].substring(colon + 1).trim();
            }
        }
        return null;
    }

    /**
     * The body of the message whose head is {@code head}, read into {@code got} and passed to {@code out} (where given)
     * as it comes: its chunks, its {@code Content-Length}, or, for a response with neither, to the stream's end; true
     * when that end is the connection's.
     */
    private static boolean body(InputStream in, ByteArrayOutputStream got, String head, boolean response,
            @Nullable OutputStream out) throws IOException {
        String coding = header(head, "transfer-encoding");
        String length = header(head, "content-length");
        if (coding != null && coding.toLowerCase(Locale.ROOT).contains("chunked")) {
            while (true) {
                String size = line(in, got, out);
                long n = Long.parseLong(size.split(";")[0].trim(), 16);
                if (n == 0) {
                    while (!line(in, got, out).isEmpty()) {
                        // a trailer field
                    }
                    return false;
                }
                copy(in, got, n + 2, out);
            }
        }
        if (length != null) {
            copy(in, got, Long.parseLong(length), out);
            return false;
        }
        if (!response) {
            return false;
        }
        byte[] buf = new byte[8192];
        for (int r; (r = in.read(buf)) >= 0; ) {
            got.write(buf, 0, r);
            if (out != null) {
                out.write(buf, 0, r);
                out.flush();
            }
        }
        return true;
    }

    private static String line(InputStream in, ByteArrayOutputStream got, @Nullable OutputStream out) throws IOException {
        ByteArrayOutputStream line = new ByteArrayOutputStream();
        while (true) {
            int b = in.read();
            if (b < 0) {
                throw new EOFException();
            }
            got.write(b);
            if (out != null) {
                out.write(b);
            }
            if (b == '\n') {
                if (out != null) {
                    out.flush();
                }
                byte[] l = line.toByteArray();
                int end = l.length > 0 && l[l.length - 1] == '\r' ? l.length - 1 : l.length;
                return new String(l, 0, end, StandardCharsets.ISO_8859_1);
            }
            line.write(b);
        }
    }

    private static void copy(InputStream in, ByteArrayOutputStream got, long n, @Nullable OutputStream out)
            throws IOException {
        byte[] buf = new byte[8192];
        while (n > 0) {
            int r = in.read(buf, 0, (int) Math.min(buf.length, n));
            if (r < 0) {
                throw new EOFException();
            }
            got.write(buf, 0, r);
            if (out != null) {
                out.write(buf, 0, r);
                out.flush();
            }
            n -= r;
        }
    }
}
