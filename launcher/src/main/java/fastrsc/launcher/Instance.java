package fastrsc.launcher;

import java.io.Closeable;
import java.io.IOException;
import java.io.InputStream;
import java.io.StringReader;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.channels.FileChannel;
import java.nio.channels.FileLock;
import java.nio.channels.OverlappingFileLockException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.time.Duration;
import java.util.HexFormat;
import java.util.Locale;
import java.util.Properties;

/**
 * What runs in a data folder, one of each at a time (docs/launcher-tunnel.md §10.3, fastrsc-cli's {@code running}): the
 * tunnel and the window. Each holds {@code <name>.lock} locked while it runs and records itself in {@code
 * <name>.properties} beside it, its owner's alone: its pid, its loopback port and that port's secret. The window attaches
 * to the running tunnel through its control port; a second window asks the first to show itself ({@code POST
 * /window/show}) and ends. A record whose pid is gone, or whose port does not answer, is nothing running.
 */
final class Instance {

    /** What runs: its files' name, and the request its port answers 200 to while it runs. */
    record Kind(String name, String probe) {}

    static final Kind TUNNEL = new Kind("tunnel", "/control/state");
    static final Kind WINDOW = new Kind("window", "/window");
    /** How long a port is given to answer before what holds it is taken for gone. */
    static final Duration ANSWER = Duration.ofSeconds(2);

    /** What a running one recorded of itself. */
    record Running(long pid, int port, String secret) {

        /** The record in {@code file}; null when there is none, or it is not whole. */
        static Running read(Path file) {
            try {
                Properties p = new Properties();
                p.load(new StringReader(Files.readString(file)));
                String secret = p.getProperty("secret", "");
                if (secret.isEmpty()) {
                    return null;
                }
                return new Running(Long.parseLong(p.getProperty("pid")), Integer.parseInt(p.getProperty("port")), secret);
            } catch (IOException | RuntimeException e) {
                return null;
            }
        }

        boolean pidAlive() {
            return ProcessHandle.of(pid).map(ProcessHandle::isAlive).orElse(false);
        }

        /** Its process alive and its port answering to its secret. */
        boolean alive(Kind kind) {
            try {
                return pidAlive() && call(port, secret, "GET", kind.probe(), ANSWER).status() == 200;
            } catch (IOException e) {
                return false;
            }
        }
    }

    private Instance() {}

    static Path file(Path data, Kind kind) {
        return data.resolve(kind.name() + ".properties");
    }

    /** What of {@code kind} runs in the data folder {@code data}; null for nothing, or a stale record. */
    static Running find(Path data, Kind kind) {
        Running r = Running.read(file(data, kind));
        return r != null && r.alive(kind) ? r : null;
    }

    /** A new secret: 24 random bytes in hex. */
    static String secret() {
        byte[] b = new byte[24];
        new SecureRandom().nextBytes(b);
        return HexFormat.of().formatHex(b);
    }

    record Answer(int status, String body) {}

    /**
     * A call to a port on this machine: its answer. A plain HTTP/1.1 request on a socket of its own, which the other side
     * closes after its answer: no HTTP client, whose threads would cost the window more than the call does.
     */
    static Answer call(int port, String secret, String method, String path, Duration timeout) throws IOException {
        try (Socket s = new Socket()) {
            s.connect(new InetSocketAddress(InetAddress.getLoopbackAddress(), port), (int) timeout.toMillis());
            s.setSoTimeout((int) timeout.toMillis());
            String request = method + " " + path + " HTTP/1.1\r\nHost: 127.0.0.1:" + port + "\r\nAuthorization: Bearer " + secret
                    + "\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            s.getOutputStream().write(request.getBytes(StandardCharsets.US_ASCII));
            String answer = new String(s.getInputStream().readAllBytes(), StandardCharsets.UTF_8);
            int head = answer.indexOf("\r\n\r\n");
            if (!answer.startsWith("HTTP/1.1 ") || head < 0 || answer.length() < 12) {
                throw new IOException("fastrsc-cli gave no answer");
            }
            try {
                return new Answer(Integer.parseInt(answer.substring(9, 12)), answer.substring(head + 4));
            } catch (NumberFormatException e) {
                throw new IOException("fastrsc-cli gave no answer");
            }
        }
    }

    /** The window running in the data folder {@code data} asked to show itself: true when it did, and this start ends. */
    static boolean showWindow(Path data) {
        Running r = find(data, WINDOW);
        try {
            return r != null && call(r.port(), r.secret(), "POST", "/window/show", ANSWER).status() == 200;
        } catch (IOException e) {
            return false;
        }
    }

    /**
     * One window a data folder: the window running there shown, and true for this start to end; else this window's port
     * served ({@code show} on Swing's thread) and the folder claimed for it, now or, while another holds it, once that
     * one ends. {@code predecessor} is the pid of the launcher that started this one in its place (an update), 0 for
     * none: its window is not shown, but waited for.
     */
    static boolean holdWindow(Path data, long predecessor, Runnable show) {
        Running r = find(data, WINDOW);
        if (r != null && r.pid() != predecessor && showWindow(data)) {
            return true;
        }
        String secret = secret();
        int port;
        try {
            port = serveWindow(secret, () -> javax.swing.SwingUtilities.invokeLater(show)).getLocalPort();
            if (keep(data, port, secret)) {
                return false;
            }
        } catch (IOException e) {
            return false;
        }
        if (predecessor == 0) {
            // Another window started at the same moment, and claimed the folder first.
            for (int i = 0; i < 30; i++) {
                if (showWindow(data)) {
                    return true;
                }
                try {
                    Thread.sleep(100);
                } catch (InterruptedException e) {
                    return false;
                }
            }
        }
        Thread.ofPlatform().daemon().name("launcher-window-claim").start(() -> {
            try {
                while (!keep(data, port, secret)) {
                    Thread.sleep(250);
                }
            } catch (IOException | InterruptedException e) {
                // the window runs on unclaimed
            }
        });
        return false;
    }

    /** The folder claimed for this window, the record removed at its end: false while another holds it. */
    private static boolean keep(Path data, int port, String secret) throws IOException {
        Claim c = claim(data, WINDOW, port, secret);
        if (c == null) {
            return false;
        }
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            try {
                c.close();
            } catch (IOException e) {
                // the record is stale once this process is gone
            }
        }, "launcher-window-record"));
        return true;
    }

    /** This process's claim on its data folder: the lock held and the record written; closed, the record removed. */
    static final class Claim implements Closeable {
        private final FileChannel lock;
        private final Path file;

        private Claim(FileChannel lock, Path file) {
            this.lock = lock;
            this.file = file;
        }

        @Override
        public void close() throws IOException {
            Running r = Running.read(file);
            if (r != null && r.pid() == ProcessHandle.current().pid()) {
                Files.deleteIfExists(file);
            }
            lock.close();
        }
    }

    /**
     * The data folder claimed for {@code kind}, its port {@code port} and secret {@code secret} recorded; null while
     * another process holds it.
     */
    static Claim claim(Path data, Kind kind, int port, String secret) throws IOException {
        Files.createDirectories(data);
        FileChannel ch = FileChannel.open(data.resolve(kind.name() + ".lock"), StandardOpenOption.CREATE, StandardOpenOption.WRITE);
        FileLock l;
        try {
            l = ch.tryLock();
        } catch (OverlappingFileLockException e) {
            l = null;
        }
        if (l == null) {
            ch.close();
            return null;
        }
        Path f = file(data, kind);
        Path tmp = Files.createTempFile(data, "." + kind.name(), ".tmp");
        try {
            MachineStore.ownerOnly(tmp, false);
            Files.writeString(tmp, "pid=" + ProcessHandle.current().pid() + "\nport=" + port + "\nsecret=" + secret + "\n");
            Files.move(tmp, f, java.nio.file.StandardCopyOption.REPLACE_EXISTING);
        } catch (IOException e) {
            ch.close();
            throw e;
        } finally {
            Files.deleteIfExists(tmp);
        }
        return new Claim(ch, f);
    }

    /**
     * A window's port on loopback, answered on a thread of its own: {@code GET /window} 200 while it runs, {@code POST
     * /window/show} runs {@code show} (the window shown, raised and focused, from a tray too). The control port's rules:
     * {@code Authorization: Bearer <secret>}, a loopback {@code Host} with a port, no {@code Origin}.
     */
    static ServerSocket serveWindow(String secret, Runnable show) throws IOException {
        ServerSocket server = new ServerSocket(0, 8, InetAddress.getLoopbackAddress());
        Thread.ofPlatform().daemon().name("launcher-window-port").start(() -> {
            while (!server.isClosed()) {
                try (Socket s = server.accept()) {
                    s.setSoTimeout(5000);
                    s.getOutputStream().write(answer(s.getInputStream(), secret, show).getBytes(StandardCharsets.UTF_8));
                } catch (IOException | RuntimeException e) {
                    // the next call
                }
            }
        });
        return server;
    }

    private static String answer(InputStream in, String secret, Runnable show) throws IOException {
        StringBuilder head = new StringBuilder();
        while (!head.toString().endsWith("\r\n\r\n")) {
            int c = in.read();
            if (c < 0 || head.length() > 8192) {
                throw new IOException("no request");
            }
            head.append((char) c);
        }
        String[] lines = head.toString().split("\r\n");
        String origin = null;
        String host = null;
        String authorization = "";
        for (int i = 1; i < lines.length; i++) {
            int colon = lines[i].indexOf(':');
            if (colon < 0) {
                continue;
            }
            String v = lines[i].substring(colon + 1).strip();
            switch (lines[i].substring(0, colon).strip().toLowerCase(Locale.ROOT)) {
                case "origin" -> origin = v;
                case "host" -> host = v;
                case "authorization" -> authorization = v;
                default -> {}
            }
        }
        if (origin != null) {
            return reply(403, "origin", "a request from a web page is refused");
        }
        if (host == null || !host.toLowerCase(Locale.ROOT).matches("(127\\.0\\.0\\.1|\\[::1]|localhost):[1-9][0-9]{0,4}")) {
            return reply(421, "host", "Host must be 127.0.0.1, [::1] or localhost, with a port");
        }
        if (!MessageDigest.isEqual(authorization.getBytes(StandardCharsets.UTF_8),
                ("Bearer " + secret).getBytes(StandardCharsets.UTF_8))) {
            return reply(401, "token", "the window's secret is wanted");
        }
        String[] request = lines[0].split(" ");
        String method = request[0];
        String path = request.length > 1 ? request[1] : "";
        if (!path.equals("/window") && !path.equals("/window/show")) {
            return reply(404, "not_found", "no such route");
        }
        if (!method.equals(path.equals("/window") ? "GET" : "POST")) {
            return reply(405, "method", "not a method of this route");
        }
        if (path.equals("/window/show")) {
            show.run();
        }
        return reply(200, null, null);
    }

    private static String reply(int status, String error, String message) {
        String body = (error == null ? "{}" : "{\"error\":\"" + error + "\",\"message\":\"" + message + "\"}") + "\n";
        return "HTTP/1.1 " + status + " " + (status == 200 ? "OK" : "Refused") + "\r\nContent-Type: application/json\r\nContent-Length: "
                + body.length() + "\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n" + body;
    }
}
