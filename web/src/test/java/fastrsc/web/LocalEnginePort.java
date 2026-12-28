package fastrsc.web;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.function.Consumer;
import org.jspecify.annotations.Nullable;

/**
 * A stand-in of the bot engine's control port as the local page reads it (bot-lang-rs/engine/src/selfhosted/page.rs):
 * the page's files from {@code page}, every other path its {@code index.html}; each call answered from {@link #answers}
 * by method and path, and refused 401 without the secret as its bearer; the events at {@code /api/live}, a WebSocket
 * whose subprotocols carry the secret, each message the page sends there handed to {@link #heard}. Each call's method,
 * path and body go to {@link #calls}.
 */
final class LocalEnginePort implements AutoCloseable {

    private static final String WS_GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
    private static final Map<String, String> TYPES = Map.of(
            "html", "text/html; charset=utf-8", "js", "text/javascript", "css", "text/css", "wasm", "application/wasm",
            "json", "application/json", "png", "image/png", "svg", "image/svg+xml", "woff2", "font/woff2");

    private final ServerSocket server;
    private final Path page;
    private final String secret;
    /** The answers by {@code "<method> <path>"}: their JSON. */
    final Map<String, String> answers = new ConcurrentHashMap<>();
    /** The status of an answer of {@link #answers} other than 200, by its key. */
    final Map<String, Integer> statuses = new ConcurrentHashMap<>();
    /** Each call: {@code "<method> <path> <body>"}. */
    final List<String> calls = new CopyOnWriteArrayList<>();
    /** Each call refused for want of the secret: {@code "<method> <path>"}. */
    final List<String> refused = new CopyOnWriteArrayList<>();
    /** Each message a page sent on its WebSocket, with the link's sender. */
    volatile Consumer<Live> heard = l -> {};
    /** The open links: each sent each event {@link #send} is given. */
    private final List<Live> links = new CopyOnWriteArrayList<>();
    /** What each link is sent as it opens. */
    volatile List<String> opening = List.of();

    LocalEnginePort(Path page, String secret) throws IOException {
        this.page = page;
        this.secret = secret;
        server = new ServerSocket(0, 50, InetAddress.getLoopbackAddress());
        Thread.ofVirtual().start(() -> {
            while (!server.isClosed()) {
                try {
                    Socket s = server.accept();
                    Thread.ofVirtual().start(() -> serve(s));
                } catch (IOException e) {
                    return;
                }
            }
        });
    }

    String origin() {
        return "http://127.0.0.1:" + server.getLocalPort();
    }

    /** A link to a page, its message and a way to send it events. */
    record Live(String message, Consumer<String> send) {}

    /** {@code json} sent to every open link. */
    void send(String json) {
        for (Live l : links) {
            l.send().accept(json);
        }
    }

    private void serve(Socket s) {
        try (s) {
            InputStream in = s.getInputStream();
            OutputStream out = s.getOutputStream();
            while (true) {
                String head = head(in);
                if (head == null) {
                    return;
                }
                String[] lines = head.split("\r\n");
                String[] line = lines[0].split(" ");
                Map<String, String> h = new LinkedHashMap<>();
                for (int i = 1; i < lines.length; i++) {
                    int c = lines[i].indexOf(':');
                    if (c > 0) {
                        h.put(lines[i].substring(0, c).trim().toLowerCase(Locale.ROOT), lines[i].substring(c + 1).trim());
                    }
                }
                String method = line[0];
                String path = line[1].split("\\?")[0];
                byte[] body = in.readNBytes(Integer.parseInt(h.getOrDefault("content-length", "0")));
                if (path.equals("/api/live")) {
                    live(h, in, out);
                    return;
                }
                if (!call(path)) {
                    file(path, out);
                    continue;
                }
                calls.add(method + " " + path + " " + new String(body, StandardCharsets.UTF_8));
                if (!("Bearer " + secret).equals(h.get("authorization"))) {
                    refused.add(method + " " + path);
                    answer(out, 401, "application/json", "{\"error\":\"unauthorized\",\"message\":\"no secret\"}".getBytes(StandardCharsets.UTF_8));
                    continue;
                }
                if (path.equals("/api/folder/events")) {
                    out.write(("HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncache-control: no-store\r\n\r\n")
                            .getBytes(StandardCharsets.US_ASCII));
                    out.flush();
                    in.read();
                    return;
                }
                String json = answers.get(method + " " + path);
                if (json == null) {
                    answer(out, 404, "application/json", "{\"error\":\"not_found\",\"message\":\"no such route\"}".getBytes(StandardCharsets.UTF_8));
                } else if (path.startsWith("/api/folder/files/")) {
                    out.write(("HTTP/1.1 200 OK\r\ncontent-type: text/plain; charset=utf-8\r\netag: \"1\"\r\ncontent-length: "
                            + json.getBytes(StandardCharsets.UTF_8).length + "\r\n\r\n").getBytes(StandardCharsets.US_ASCII));
                    out.write(json.getBytes(StandardCharsets.UTF_8));
                    out.flush();
                } else {
                    answer(out, statuses.getOrDefault(method + " " + path, 200), "application/json",
                            json.getBytes(StandardCharsets.UTF_8));
                }
            }
        } catch (IOException e) {
            // The page went.
        }
    }

    private static boolean call(String path) {
        return path.equals("/api") || path.startsWith("/api/") || List.of("/bots", "/bots/run", "/bots/stop", "/engine/stop").contains(path);
    }

    private void file(String path, OutputStream out) throws IOException {
        Path f = page.resolve(path.substring(1)).normalize();
        if (!f.startsWith(page) || !Files.isRegularFile(f)) {
            f = page.resolve("index.html");
        }
        String name = f.getFileName().toString();
        String type = TYPES.getOrDefault(name.substring(name.lastIndexOf('.') + 1), "application/octet-stream");
        answer(out, 200, type, Files.readAllBytes(f));
    }

    private static void answer(OutputStream out, int status, String type, byte[] body) throws IOException {
        out.write(("HTTP/1.1 " + status + " X\r\ncontent-type: " + type + "\r\ncontent-length: " + body.length + "\r\n\r\n")
                .getBytes(StandardCharsets.US_ASCII));
        out.write(body);
        out.flush();
    }

    private static @Nullable String head(InputStream in) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        int c;
        while ((c = in.read()) >= 0) {
            b.write(c);
            byte[] a = b.toByteArray();
            int n = a.length;
            if (n >= 4 && a[n - 4] == '\r' && a[n - 3] == '\n' && a[n - 2] == '\r' && a[n - 1] == '\n') {
                return new String(a, 0, n - 4, StandardCharsets.ISO_8859_1);
            }
        }
        return null;
    }

    private void live(Map<String, String> h, InputStream in, OutputStream out) throws IOException {
        List<String> offered = List.of(h.getOrDefault("sec-websocket-protocol", "").split("\\s*,\\s*"));
        if (!offered.contains("fastrsc") || !offered.contains(secret)) {
            refused.add("GET /api/live");
            answer(out, 401, "text/plain", new byte[0]);
            return;
        }
        String accept;
        try {
            accept = Base64.getEncoder().encodeToString(MessageDigest.getInstance("SHA-1")
                    .digest((h.get("sec-websocket-key") + WS_GUID).getBytes(StandardCharsets.US_ASCII)));
        } catch (Exception e) {
            throw new IOException(e);
        }
        out.write(("HTTP/1.1 101 Switching Protocols\r\nupgrade: websocket\r\nconnection: Upgrade\r\nsec-websocket-accept: "
                + accept + "\r\nsec-websocket-protocol: fastrsc\r\n\r\n").getBytes(StandardCharsets.US_ASCII));
        out.flush();
        Consumer<String> send = json -> {
            synchronized (out) {
                try {
                    byte[] p = json.getBytes(StandardCharsets.UTF_8);
                    out.write(0x81);
                    if (p.length < 126) {
                        out.write(p.length);
                    } else {
                        out.write(126);
                        out.write(p.length >> 8);
                        out.write(p.length & 0xFF);
                    }
                    out.write(p);
                    out.flush();
                } catch (IOException e) {
                    // The page went: its link closes on its next read.
                }
            }
        };
        Live mine = new Live("", send);
        links.add(mine);
        try {
            for (String e : opening) {
                send.accept(e);
            }
            while (true) {
                int b0 = in.read();
                int b1 = in.read();
                if (b0 < 0 || b1 < 0 || (b0 & 0x0F) == 8) {
                    return;
                }
                long n = b1 & 0x7F;
                if (n == 126) {
                    n = (in.read() << 8) | in.read();
                } else if (n == 127) {
                    n = 0;
                    for (int i = 0; i < 8; i++) {
                        n = (n << 8) | in.read();
                    }
                }
                byte[] mask = in.readNBytes(4);
                byte[] p = in.readNBytes((int) n);
                for (int i = 0; i < p.length; i++) {
                    p[i] ^= mask[i % 4];
                }
                if ((b0 & 0x0F) == 1) {
                    heard.accept(new Live(new String(p, StandardCharsets.UTF_8), send));
                }
            }
        } finally {
            links.remove(mine);
        }
    }

    /** The calls so far of {@code method} on {@code path}: their bodies. */
    List<String> bodies(String method, String path) {
        List<String> out = new ArrayList<>();
        String prefix = method + " " + path + " ";
        for (String c : calls) {
            if (c.startsWith(prefix)) {
                out.add(c.substring(prefix.length()));
            }
        }
        return out;
    }

    @Override
    public void close() throws IOException {
        server.close();
    }
}
