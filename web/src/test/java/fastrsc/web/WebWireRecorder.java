package fastrsc.web;

import com.fasterxml.jackson.annotation.JsonInclude;
import jakarta.servlet.http.Cookie;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Socket;
import java.net.SocketException;
import java.net.SocketTimeoutException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.FileTime;
import java.time.Instant;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import org.jspecify.annotations.Nullable;
import org.springframework.http.CacheControl;
import org.springframework.http.HttpHeaders;
import org.springframework.http.MediaType;
import org.springframework.http.ResponseCookie;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.DeleteMapping;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.PutMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;
import tools.jackson.databind.JsonNode;

/**
 * The website's HTTP as it answers on the wire, for rust/web/tests/http_wire.rs: the website started as its tests start
 * it ({@link WebFixture}, a scratch database, a stand-in bake), with {@link WireProbe}'s routes beside its own, its
 * static files ({@link #files}) and the browser client's, each written with the modification time {@link #MTIME}; each
 * case of the script (rust/web/tests/vectors/web_http.script) sent on a connection of its own, byte for byte, and
 * every response read whole by its framing and written to the pairs file (rust/web/tests/vectors/web_http.pairs) as the
 * bytes came, nothing masked.
 *
 * <pre>
 * java --enable-native-access=ALL-UNNAMED -cp &lt;dir&gt;/cp:web/src/main/resources:"$(cat web/build/e2e/classpath.txt)"
 *     fastrsc.web.WebWireRecorder &lt;dir&gt; &lt;script&gt; &lt;pairs&gt;
 * </pre>
 *
 * {@code <dir>/cp} comes first on the classpath and holds the pages' and the icons' files the recorder writes, so the
 * website serves them from the classpath as it serves its jar's; the classpath holds no built pages (a dev build). The
 * script asks for a page's {@code index.html} only where {@link SiteBoot} leaves it as it is: by {@code HEAD}, as
 * {@code /index.html}, or below the lab's page.
 *
 * <p>The script, a line each: {@code case <name>} opens a connection; {@code send <bytes>} sends bytes, {@code sendx
 * <n> <bytes>} them {@code n} times; {@code read} reads a response, {@code read head} one to a {@code HEAD} (no body
 * however it is framed), {@code readn <n>} {@code n} responses; {@code pause <ms>} waits; {@code shut} ends the
 * sending side; {@code end} says whether the server closed the connection ({@code = closed}) or kept it ({@code =
 * open}). Bytes are text in UTF-8 with {@code \r}, {@code \n}, {@code \t}, {@code \\} and {@code \xHH} escapes. A
 * response is written as {@code < <bytes>}, escaped alike; {@code = eof} where the connection closed before one.
 */
final class WebWireRecorder {

    /** Every file the recorder writes is last modified then. */
    static final Instant MTIME = Instant.parse("2026-01-02T03:04:05.678Z");

    /** RateLimit's clock: fixed, so its minute never turns. */
    static final long LIMIT_CLOCK = 1_798_106_400_000L;

    private WebWireRecorder() {}

    public static void main(String[] args) throws Exception {
        Path dir = Path.of(args[0]).toAbsolutePath();
        Path script = Path.of(args[1]);
        Path pairs = Path.of(args[2]);
        files(dir.resolve("cp"), dir.resolve("client"));
        Path fixture = Files.createDirectories(dir.resolve("fixture"));
        int status = 0;
        try (WebFixture f = new WebFixture(fixture,
                "map.play_client = " + dir.resolve("client"),
                "site.rate_limit_reads = 3",
                "site.rate_limit_writes = 2")) {
            f.limitClock = () -> LIMIT_CLOCK;
            WebFixture.Site web = f.start(WireProbe.class, WireProbePage.class);
            String out = run(Files.readString(script, StandardCharsets.UTF_8), web.port());
            Files.writeString(pairs, out, StandardCharsets.UTF_8);
        } catch (Throwable t) {
            t.printStackTrace();
            status = 1;
        }
        System.exit(status);
    }

    /** The files the website serves in the recording, as rust/web/tests/http_wire.rs writes them too. */
    static Map<String, byte[]> files() {
        Map<String, byte[]> f = new LinkedHashMap<>();
        String pages = "cp/fastrsc/web/pages/";
        f.put(pages + "home/assets/index-probe1.js", utf8("console.log(\"probe\");\n"));
        f.put(pages + "home/assets/probe.css", utf8("body { color: #123; }\n"));
        f.put(pages + "home/assets/probe.svg", utf8("<svg xmlns=\"http://www.w3.org/2000/svg\"/>\n"));
        f.put(pages + "home/assets/probe.wasm", new byte[] {0, 'a', 's', 'm', 1, 0, 0, 0});
        f.put(pages + "home/assets/probe.json", utf8("{\"a\":1}\n"));
        f.put(pages + "home/assets/probe.txt", utf8("h\u00e9llo, w\u00f6rld\n"));
        f.put(pages + "home/assets/probe.html", utf8("<p>probe</p>\n"));
        f.put(pages + "home/assets/probe.mjs", utf8("export {};\n"));
        f.put(pages + "home/assets/probe.woff2", new byte[] {'w', 'O', 'F', '2', 0, 1});
        f.put(pages + "home/assets/probe.png", new byte[] {(byte) 0x89, 'P', 'N', 'G', '\r', '\n', 0x1a, '\n'});
        f.put(pages + "home/assets/probe.map", utf8("{\"version\":3}\n"));
        f.put(pages + "home/assets/probe.unknownext", utf8("what am I\n"));
        f.put(pages + "home/assets/LICENSE", utf8("no extension\n"));
        f.put(pages + "home/assets/sub/deep.js", utf8("deep;\n"));
        f.put(pages + "home/assets/with space.js", utf8("spaced;\n"));
        f.put(pages + "home/assets/caf\u00e9.js", utf8("accented;\n"));
        f.put(pages + "home/assets/empty.js", new byte[0]);
        f.put(pages + "home/assets/digits.txt", utf8("0123456789abcdefghij"));
        f.put(pages + "home/index.html", utf8("<!doctype html><p>home</p>\n"));
        f.put(pages + "lab/index.html", utf8("<!doctype html><p>lab</p>\n"));
        f.put(pages + "lab/probe.txt", utf8("lab file\n"));
        f.put(pages + "lab/assets/lab-1.js", utf8("lab;\n"));
        f.put(pages + "lab/sub/deeper.txt", utf8("deeper\n"));
        f.put("cp/fastrsc/web/icons/favicon.ico", new byte[] {0, 0, 1, 0, 1, 0});
        f.put("cp/fastrsc/web/icons/manifest.webmanifest", utf8("{\"name\":\"probe\"}\n"));
        f.put("cp/fastrsc/web/icons/icon-192.png", new byte[] {(byte) 0x89, 'P', 'N', 'G', 1, 9, 2});
        f.put("cp/fastrsc/web/map/play/frame.html", utf8("<!doctype html><title>frame</title>\n"));
        f.put("client/teavm/classes.js", utf8("teavm();\n"));
        f.put("client/cache/data.bin", new byte[] {1, 2, 3, 4, 5});
        f.put("client/pack/p.zip", new byte[] {'P', 'K', 3, 4});
        f.put("client/index.html", utf8("<p>never served</p>\n"));
        return f;
    }

    private static void files(Path cp, Path client) throws IOException {
        Path root = cp.getParent();
        for (Map.Entry<String, byte[]> e : files().entrySet()) {
            Path p = root.resolve(e.getKey());
            Files.createDirectories(p.getParent());
            Files.write(p, e.getValue());
            Files.setLastModifiedTime(p, FileTime.from(MTIME));
        }
    }

    private static byte[] utf8(String s) {
        return s.getBytes(StandardCharsets.UTF_8);
    }

    /** Runs {@code script} against the website on {@code port}: the pairs file's text. */
    static String run(String script, int port) throws Exception {
        StringBuilder w = new StringBuilder();
        Socket s = null;
        InputStream in = null;
        OutputStream out = null;
        for (String line : script.split("\n", -1)) {
            w.append(line).append('\n');
            if (line.isEmpty() || line.startsWith("#")) {
                continue;
            }
            String[] parts = line.split(" ", 2);
            String rest = parts.length > 1 ? parts[1] : "";
            switch (parts[0]) {
                case "case" -> {
                    close(s);
                    s = new Socket("127.0.0.1", port);
                    s.setSoTimeout(10_000);
                    in = s.getInputStream();
                    out = s.getOutputStream();
                }
                case "send" -> send(out, bytes(rest));
                case "sendx" -> {
                    String[] nb = rest.split(" ", 2);
                    byte[] one = bytes(nb[1]);
                    ByteArrayOutputStream all = new ByteArrayOutputStream();
                    for (int i = Integer.parseInt(nb[0]); i > 0; i--) {
                        all.write(one);
                    }
                    send(out, all.toByteArray());
                }
                case "read" -> w.append(response(in, rest.equals("head"))).append('\n');
                case "readn" -> {
                    for (int i = Integer.parseInt(rest); i > 0; i--) {
                        w.append(response(in, false)).append('\n');
                    }
                }
                case "pause" -> Thread.sleep(Long.parseLong(rest));
                case "shut" -> s.shutdownOutput();
                case "end" -> w.append(closed(s, in)).append('\n');
                default -> throw new IllegalArgumentException("not a script line: " + line);
            }
        }
        close(s);
        String text = w.toString();
        // The split's last, empty element after the script's final newline.
        return text.endsWith("\n\n") ? text.substring(0, text.length() - 1) : text;
    }

    private static void send(@Nullable OutputStream out, byte[] b) throws IOException {
        try {
            out.write(b);
            out.flush();
        } catch (SocketException e) {
            // The server may have answered and closed already; what it answered is read next.
        }
    }

    private static void close(@Nullable Socket s) throws IOException {
        if (s != null) {
            s.close();
        }
    }

    /** {@code = closed} when the server ended the connection, {@code = open} when it is still open half a second on. */
    private static String closed(Socket s, InputStream in) throws IOException {
        s.setSoTimeout(500);
        try {
            int b = in.read();
            return b < 0 ? "= closed" : "= more " + escape(new byte[] {(byte) b});
        } catch (SocketTimeoutException e) {
            return "= open";
        } catch (SocketException e) {
            return "= closed";
        } finally {
            s.setSoTimeout(10_000);
        }
    }

    /**
     * One response, by its framing: its head, then for a 1xx, a 204, a 304 or {@code head} nothing; a chunked body to its
     * last chunk and trailer; else its {@code Content-Length}, or to the connection's end without one.
     */
    static String response(InputStream in, boolean head) throws IOException {
        ByteArrayOutputStream got = new ByteArrayOutputStream();
        try {
            String headText = readHead(in, got);
            if (headText == null) {
                return got.size() == 0 ? "= eof" : "< " + escape(got.toByteArray()) + "\n= cut";
            }
            String[] lines = headText.split("\r\n");
            int status = Integer.parseInt(lines[0].split(" ")[1]);
            boolean chunked = false;
            long length = -1;
            for (int i = 1; i < lines.length; i++) {
                int colon = lines[i].indexOf(':');
                String name = lines[i].substring(0, colon).trim().toLowerCase(Locale.ROOT);
                String value = lines[i].substring(colon + 1).trim();
                if (name.equals("transfer-encoding") && value.equalsIgnoreCase("chunked")) {
                    chunked = true;
                } else if (name.equals("content-length")) {
                    length = Long.parseLong(value);
                }
            }
            if (status < 200 || status == 204 || status == 304 || head) {
                return "< " + escape(got.toByteArray());
            }
            if (chunked) {
                while (true) {
                    String size = readLine(in, got);
                    long n = Long.parseLong(size.split(";")[0].trim(), 16);
                    if (n == 0) {
                        while (!readLine(in, got).isEmpty()) {
                            // a trailer field
                        }
                        break;
                    }
                    copy(in, got, n + 2);
                }
            } else if (length >= 0) {
                copy(in, got, length);
            } else {
                in.transferTo(got);
            }
            return "< " + escape(got.toByteArray());
        } catch (SocketException | java.io.EOFException e) {
            return "< " + escape(got.toByteArray()) + "\n= cut";
        }
    }

    private static @Nullable String readHead(InputStream in, ByteArrayOutputStream got) throws IOException {
        int start = got.size();
        while (true) {
            int b = in.read();
            if (b < 0) {
                return null;
            }
            got.write(b);
            byte[] all = got.toByteArray();
            int n = all.length;
            if (n - start >= 4 && all[n - 4] == '\r' && all[n - 3] == '\n' && all[n - 2] == '\r' && all[n - 1] == '\n') {
                return new String(all, start, n - start - 4, StandardCharsets.ISO_8859_1);
            }
        }
    }

    private static String readLine(InputStream in, ByteArrayOutputStream got) throws IOException {
        ByteArrayOutputStream line = new ByteArrayOutputStream();
        while (true) {
            int b = in.read();
            if (b < 0) {
                throw new java.io.EOFException();
            }
            got.write(b);
            if (b == '\n') {
                byte[] l = line.toByteArray();
                int end = l.length > 0 && l[l.length - 1] == '\r' ? l.length - 1 : l.length;
                return new String(l, 0, end, StandardCharsets.ISO_8859_1);
            }
            line.write(b);
        }
    }

    private static void copy(InputStream in, ByteArrayOutputStream got, long n) throws IOException {
        byte[] buf = new byte[8192];
        while (n > 0) {
            int r = in.read(buf, 0, (int) Math.min(buf.length, n));
            if (r < 0) {
                throw new java.io.EOFException();
            }
            got.write(buf, 0, r);
            n -= r;
        }
    }

    /** A script line's bytes: its text in UTF-8, each escape the byte it names. */
    static byte[] bytes(String s) {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        for (int i = 0; i < s.length(); ) {
            char c = s.charAt(i);
            if (c != '\\') {
                int cp = s.codePointAt(i);
                b.writeBytes(new String(Character.toChars(cp)).getBytes(StandardCharsets.UTF_8));
                i += Character.charCount(cp);
                continue;
            }
            char e = s.charAt(i + 1);
            switch (e) {
                case 'r' -> b.write('\r');
                case 'n' -> b.write('\n');
                case 't' -> b.write('\t');
                case '\\' -> b.write('\\');
                case 'x' -> {
                    b.write(Integer.parseInt(s.substring(i + 2, i + 4), 16));
                    i += 2;
                }
                default -> throw new IllegalArgumentException("escape \\" + e + " in " + s);
            }
            i += 2;
        }
        return b.toByteArray();
    }

    /** Bytes on one line: printable ASCII as itself, a backslash, CR, LF and every other byte escaped. */
    static String escape(byte[] b) {
        StringBuilder s = new StringBuilder();
        for (byte x : b) {
            int c = x & 0xff;
            if (c == '\\') {
                s.append("\\\\");
            } else if (c == '\r') {
                s.append("\\r");
            } else if (c == '\n') {
                s.append("\\n");
            } else if (c >= 0x20 && c < 0x7f) {
                s.append((char) c);
            } else {
                s.append(String.format("\\x%02x", c));
            }
        }
        return s.toString();
    }

    /**
     * The routes the recording probes the website's request handling with, written as the website's own are: path
     * variables, typed and optional parameters, JSON bodies by record and by tree, each kind of answer, a failure of
     * the website's own ({@link StaffErrors}) and one of no handler's.
     */
    @RestController
    @RequestMapping("/api/probe")
    static class WireProbe {

        record Item(String name, int count, @Nullable List<String> tags) {}

        @JsonInclude(JsonInclude.Include.NON_NULL)
        record Sparse(String kept, @Nullable String dropped) {}

        @GetMapping("/map")
        ResponseEntity<Map<String, Object>> map() {
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("zeta", 1);
            o.put("alpha", "x \u00e9 \u2603 \"q\" \\ </script>");
            o.put("list", List.of(1, 2.5, true));
            o.put("nil", null);
            o.put("long", 1L << 53);
            return ResponseEntity.ok(o);
        }

        @GetMapping("/record")
        Item record() {
            return new Item("ab\"c", 3, List.of("x", "y"));
        }

        @GetMapping("/sparse")
        Sparse sparse() {
            return new Sparse("k", null);
        }

        @GetMapping("/list")
        List<Map<String, Object>> list() {
            return List.of(Map.of("a", 1), Map.of());
        }

        @GetMapping("/text")
        String text() {
            return "plain \u00e9 text";
        }

        @GetMapping("/bytes")
        ResponseEntity<byte[]> bytes() {
            return ResponseEntity.ok().body(new byte[] {0, 1, 2, (byte) 255});
        }

        @GetMapping("/png")
        ResponseEntity<byte[]> png() {
            return ResponseEntity.ok()
                    .contentType(MediaType.IMAGE_PNG)
                    .cacheControl(CacheControl.maxAge(java.time.Duration.ofSeconds(60)))
                    .body(new byte[] {(byte) 0x89, 'P', 'N', 'G'});
        }

        @GetMapping("/html")
        ResponseEntity<byte[]> html() {
            return ResponseEntity.ok()
                    .contentType(new MediaType("text", "html", StandardCharsets.UTF_8))
                    .cacheControl(CacheControl.noCache())
                    .header("X-Frame-Options", "SAMEORIGIN")
                    .body(utf8("<p>h\u00e9</p>"));
        }

        @GetMapping("/void")
        ResponseEntity<Void> none() {
            return ResponseEntity.noContent().build();
        }

        @GetMapping("/notfound")
        ResponseEntity<Map<String, Object>> notFound() {
            return ResponseEntity.notFound().build();
        }

        @GetMapping("/status")
        ResponseEntity<Map<String, Object>> status() {
            return ResponseEntity.status(409)
                    .header(HttpHeaders.RETRY_AFTER, "5")
                    .header(HttpHeaders.CACHE_CONTROL, "no-store")
                    .body(Map.of("error", "taken"));
        }

        @GetMapping("/teapot")
        ResponseEntity<Map<String, Object>> teapot() {
            return ResponseEntity.status(418).body(Map.of("error", "teapot"));
        }

        @GetMapping("/redirect")
        ResponseEntity<Void> redirect() {
            return ResponseEntity.status(302).header(HttpHeaders.LOCATION, "/somewhere?x=1").build();
        }

        @GetMapping("/cookie")
        ResponseEntity<Map<String, Object>> cookie() {
            return ResponseEntity.ok()
                    .header(HttpHeaders.SET_COOKIE, ResponseCookie.from("fastrsc_session", "tok")
                            .httpOnly(true).sameSite("Lax").path("/").build().toString())
                    .header(HttpHeaders.SET_COOKIE, ResponseCookie.from("old", "")
                            .path("/").maxAge(0).build().toString())
                    .body(Map.of("ok", true));
        }

        @GetMapping("/items/{id}")
        Map<String, Object> item(
                @PathVariable long id,
                @RequestParam(defaultValue = "10") int limit,
                @RequestParam(required = false) @Nullable String q) {
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("id", id);
            o.put("limit", limit);
            o.put("q", q);
            return o;
        }

        @GetMapping("/names/{name}")
        Map<String, Object> name(@PathVariable String name) {
            return Collections.singletonMap("name", name);
        }

        @GetMapping("/names/{name}/{realm}")
        Map<String, Object> names(@PathVariable String name, @PathVariable String realm) {
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("name", name);
            o.put("realm", realm);
            return o;
        }

        @GetMapping("/digits/{n:[0-9]+}")
        Map<String, Object> digits(@PathVariable String n) {
            return Collections.singletonMap("n", n);
        }

        @GetMapping("/need")
        Map<String, Object> need(@RequestParam String q, @RequestParam(defaultValue = "1") long page) {
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("q", q);
            o.put("page", page);
            return o;
        }

        @GetMapping("/request")
        Map<String, Object> request(HttpServletRequest r) {
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("method", r.getMethod());
            o.put("uri", r.getRequestURI());
            o.put("query", r.getQueryString());
            o.put("servletPath", r.getServletPath());
            o.put("protocol", r.getProtocol());
            o.put("remote", r.getRemoteAddr());
            Map<String, List<String>> params = new LinkedHashMap<>();
            r.getParameterMap().forEach((k, v) -> params.put(k, List.of(v)));
            o.put("params", params);
            Map<String, List<String>> headers = new LinkedHashMap<>();
            for (String name : Collections.list(r.getHeaderNames())) {
                headers.put(name, Collections.list(r.getHeaders(name)));
            }
            o.put("headers", headers);
            List<String> cookies = new ArrayList<>();
            Cookie[] all = r.getCookies();
            if (all != null) {
                for (Cookie c : all) {
                    cookies.add(c.getName() + "=" + c.getValue());
                }
            }
            o.put("cookies", cookies);
            return o;
        }

        @PostMapping("/echo")
        Item echo(@RequestBody Item body) {
            return body;
        }

        @PostMapping("/tree")
        ResponseEntity<JsonNode> tree(@RequestBody(required = false) @Nullable JsonNode body) {
            return body == null
                    ? ResponseEntity.ok(tools.jackson.databind.node.JsonNodeFactory.instance.objectNode().put("none", true))
                    : ResponseEntity.ok(body);
        }

        @PutMapping("/both")
        Map<String, Object> put() {
            return Map.of("did", "put");
        }

        @GetMapping("/throw")
        Map<String, Object> fail() {
            throw new IllegalStateException("probe failure");
        }

        @GetMapping("/unavailable")
        Map<String, Object> unavailable() {
            throw new Backend.Unavailable("probe", null);
        }

        @GetMapping("/big")
        List<String> big() {
            List<String> out = new ArrayList<>();
            for (int i = 0; i < 1500; i++) {
                out.add("item " + i);
            }
            return out;
        }

        @GetMapping("/bigbytes")
        ResponseEntity<byte[]> bigBytes() {
            byte[] b = new byte[20_000];
            for (int i = 0; i < b.length; i++) {
                b[i] = (byte) ('a' + i % 26);
            }
            return ResponseEntity.ok().contentType(MediaType.TEXT_PLAIN).body(b);
        }

        @GetMapping("/written")
        void written(HttpServletResponse r) throws IOException {
            r.setContentType("text/plain");
            r.getOutputStream().write(utf8("written by hand\n"));
        }

        @GetMapping("/flushed")
        void flushed(HttpServletResponse r) throws IOException {
            r.setContentType("application/json");
            r.getOutputStream().write(utf8("[1,"));
            r.flushBuffer();
            r.getOutputStream().write(utf8("2]"));
        }

        @RequestMapping("/any")
        Map<String, Object> any(HttpServletRequest r) {
            return Collections.singletonMap("method", r.getMethod());
        }
    }

    /**
     * A page of the probe's own outside {@code /api}, whose answers the cache policy keeps for revalidation, and the
     * second method of a path of {@link WireProbe}'s.
     */
    @RestController
    static class WireProbePage {

        @GetMapping("/probe-page")
        Map<String, Object> page() {
            return Map.of("page", true);
        }

        @GetMapping("/probe-page/failing")
        Map<String, Object> failing() {
            throw new IllegalArgumentException("probe page failure");
        }

        /**
         * {@code /api/probe/both}'s other method. Spring lists a path's methods (a 405's {@code Allow}) in the order its
         * handlers were registered, which for two methods of one class is the order reflection gives them, not stable
         * from one JVM to the next: a class of its own, registered after {@link WireProbe}, puts it second.
         */
        @DeleteMapping("/api/probe/both")
        Map<String, Object> delete() {
            return Map.of("did", "delete");
        }
    }
}
