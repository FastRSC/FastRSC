package fastrsc.launcher;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.URLDecoder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * The HTTP API on a realm's port (docs/launcher-tunnel.md §7), one request a connection: {@code GET /worlds}, {@code GET
 * /characters}, {@code POST /characters/<name>/world}, and {@code POST /play}, which upgrades the connection to the game
 * ({@code Upgrade: fastrsc-game}), its login to go to the world it names. Every request names the machine token
 * ({@code Authorization: Bearer} or {@code X-Api-Key}, compared in constant time) and the port by {@code Host}
 * ({@code 127.0.0.1:<port>} or {@code localhost:<port>}, against DNS rebinding); one with an {@code Origin}, which a
 * browser's page sends and no client does, is refused, a preflight with it, and no CORS header is ever sent.
 */
final class HttpApi {

    static final int MAX_HEAD = 16 * 1024;
    static final int MAX_BODY = 4096;

    /** What the API reads and writes: the tunnel's, or a test's. */
    interface Backend {
        boolean tokenMatches(String offered);

        Directory directory();

        Characters characters();
    }

    private final Backend backend;
    private final String realm;
    private final int port;

    HttpApi(Backend backend, String realm, int port) {
        this.backend = backend;
        this.realm = realm;
        this.port = port;
    }

    record Request(String method, String target, Map<String, String> headers, byte[] body) {}

    /** An answer; {@code world} the world a {@code 101} upgrade's login goes to: a number, or {@code default}. */
    record Response(int status, String json, String world) {
        Response(int status, String json) {
            this(status, json, null);
        }
    }

    static final String UPGRADE = "fastrsc-game";

    /**
     * One request from {@code in}, answered on {@code out}: the answer, which the caller closes the connection after
     * unless it is a {@code 101}, after which the connection is the game's.
     */
    Response serve(InputStream in, OutputStream out) throws IOException {
        Response r;
        try {
            Request q = read(in);
            r = q == null ? new Response(400, error("bad_request", "not an HTTP request")) : answer(q);
        } catch (TooLarge e) {
            r = new Response(413, error("too_large", e.getMessage()));
        }
        write(out, r);
        return r;
    }

    private static final class TooLarge extends IOException {
        TooLarge(String m) {
            super(m);
        }
    }

    static Request read(InputStream in) throws IOException {
        ByteArrayOutputStream head = new ByteArrayOutputStream();
        int state = 0;
        while (state < 4) {
            int c = in.read();
            if (c < 0) {
                return null;
            }
            head.write(c);
            if (head.size() > MAX_HEAD) {
                throw new TooLarge("the request's head is over " + MAX_HEAD + " bytes");
            }
            state = c == '\r' && (state == 0 || state == 2) ? state + 1 : c == '\n' && (state == 1 || state == 3) ? state + 1
                    : c == '\r' ? 1 : 0;
        }
        String[] lines = head.toString(StandardCharsets.ISO_8859_1).split("\r\n");
        String[] start = lines[0].split(" ");
        if (start.length != 3 || !start[2].startsWith("HTTP/1.")) {
            return null;
        }
        Map<String, String> headers = new LinkedHashMap<>();
        for (int i = 1; i < lines.length; i++) {
            int colon = lines[i].indexOf(':');
            if (colon <= 0) {
                continue;
            }
            String name = lines[i].substring(0, colon).strip().toLowerCase(Locale.ROOT);
            String value = lines[i].substring(colon + 1).strip();
            if (headers.containsKey(name)) {
                // a header twice: no answer can say which counts
                return null;
            }
            headers.put(name, value);
        }
        byte[] body = new byte[0];
        if (headers.containsKey("transfer-encoding")) {
            return null;
        }
        String length = headers.get("content-length");
        if (length != null) {
            int n;
            try {
                n = Integer.parseInt(length);
            } catch (NumberFormatException e) {
                return null;
            }
            if (n < 0) {
                return null;
            }
            if (n > MAX_BODY) {
                throw new TooLarge("the body is over " + MAX_BODY + " bytes");
            }
            body = in.readNBytes(n);
            if (body.length != n) {
                return null;
            }
        }
        return new Request(start[0], start[1], headers, body);
    }

    private static final java.util.regex.Pattern LOOPBACK_HOST =
            java.util.regex.Pattern.compile("(?i)(127\\.0\\.0\\.1|\\[::1]|localhost):[1-9][0-9]{0,4}");

    Response answer(Request q) {
        if (q.headers().containsKey("origin")) {
            return new Response(403, error("origin", "a request from a web page is refused"));
        }
        // A page's DNS rebinding names its own host; a loopback name on any port is a client of this machine's, or of a
        // container's port published under another number.
        String host = q.headers().get("host");
        if (host == null || !LOOPBACK_HOST.matcher(host).matches()) {
            return new Response(421, error("host", "Host must be 127.0.0.1, [::1] or localhost, with a port"));
        }
        if (q.method().equals("OPTIONS")) {
            return new Response(405, error("method", "no preflight is answered"));
        }
        if (!authorized(q)) {
            return new Response(401, error("unauthorized", "the machine token is the key: Authorization: Bearer <token>"
                    + " or X-Api-Key: <token>"));
        }
        if (q.body().length > 0) {
            String type = q.headers().getOrDefault("content-type", "");
            if (!type.toLowerCase(Locale.ROOT).replace(" ", "").matches("application/json(;charset=utf-8)?")) {
                return new Response(415, error("content_type", "a body is application/json"));
            }
        }
        String path = q.target();
        String character = null;
        if (path.startsWith("/worlds?character=")) {
            character = path.substring("/worlds?character=".length());
            path = "/worlds";
            if (character.isEmpty() || character.contains("&") || character.contains("=")) {
                return new Response(400, error("bad_request", "/worlds takes one query, character=<name>"));
            }
        }
        if (path.contains("?") || path.contains("#")) {
            return new Response(404, error("not_found", "no such route"));
        }
        try {
            if (path.equals("/play")) {
                return q.method().equals("POST") ? play(q) : notAllowed();
            }
            if (path.equals("/worlds")) {
                return q.method().equals("GET")
                        ? worlds(character == null ? null : URLDecoder.decode(character, StandardCharsets.UTF_8))
                        : notAllowed();
            }
            if (path.equals("/characters")) {
                return q.method().equals("GET") ? characters() : notAllowed();
            }
            if (path.startsWith("/characters/") && path.endsWith("/world")) {
                String raw = path.substring("/characters/".length(), path.length() - "/world".length());
                if (raw.isEmpty() || raw.contains("/")) {
                    return new Response(404, error("not_found", "no such route"));
                }
                String name = URLDecoder.decode(raw.replace("+", "%2B"), StandardCharsets.UTF_8);
                return q.method().equals("POST") ? setWorld(name, q.body()) : notAllowed();
            }
        } catch (IOException e) {
            return new Response(500, error("io", e.getMessage()));
        } catch (IllegalArgumentException e) {
            return new Response(400, error("bad_request", e.getMessage()));
        }
        return new Response(404, error("not_found", "no such route"));
    }

    private boolean authorized(Request q) {
        String auth = q.headers().get("authorization");
        if (auth != null && auth.regionMatches(true, 0, "Bearer ", 0, 7)) {
            return backend.tokenMatches(auth.substring(7).strip());
        }
        String key = q.headers().get("x-api-key");
        return key != null && backend.tokenMatches(key.strip());
    }

    /**
     * {@code GET /worlds}, and with {@code ?character=<name>} that character's world in the port's realm by its file,
     * {@code current} (a number or {@code default}; null for no character of the user's there): what a client starts its
     * Worlds choice from.
     */
    private Response worlds(String character) throws IOException {
        Directory d = backend.directory();
        List<Object> list = new ArrayList<>();
        for (Directory.World w : d.worlds(realm)) {
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("world", (long) w.world());
            o.put("population", (long) w.players());
            o.put("full", w.full());
            o.put("live", w.live());
            list.add(o);
        }
        Directory.World def = d.defaultWorld(realm);
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("realm", realm);
        o.put("default", def == null ? null : (Object) (long) def.world());
        o.put("worlds", list);
        if (character != null) {
            String name = d.character(fastrsc.server.login.Usernames.sanitize(character), realm);
            o.put("current", name == null ? null : value(backend.characters().world(name, realm)));
        }
        return new Response(200, Json.write(o));
    }

    /** {@code GET /characters}: the user's characters in the port's realm, each one's world there and in each realm it is in. */
    private Response characters() throws IOException {
        Directory d = backend.directory();
        List<Object> list = new ArrayList<>();
        for (String name : d.characterNames(realm)) {
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("name", name);
            o.put("world", value(backend.characters().world(name, realm)));
            Map<String, Object> all = new LinkedHashMap<>();
            for (String r : d.realmKeys()) {
                String v = d.character(name, r) == null ? null : backend.characters().read(name, r);
                if (v != null) {
                    all.put(r.toLowerCase(Locale.ROOT), value(v));
                }
            }
            o.put("worlds", all);
            Integer online = d.online(name, realm);
            o.put("online", online == null ? null : (Object) (long) online);
            list.add(o);
        }
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("realm", realm);
        o.put("characters", list);
        return new Response(200, Json.write(o));
    }

    private static Object value(String world) {
        return Characters.number(world) ? (Object) Long.parseLong(world) : world;
    }

    /**
     * {@code POST /play}: the world the login on this connection goes to, checked now (one of the realm's, not full) and
     * at the login again; the answer a {@code 101}, else a 4xx and the connection closed.
     */
    private Response play(Request q) {
        String upgrade = q.headers().getOrDefault("upgrade", "");
        boolean connection = false;
        for (String t : q.headers().getOrDefault("connection", "").split(",")) {
            connection |= t.strip().equalsIgnoreCase("upgrade");
        }
        if (!connection || !upgrade.equalsIgnoreCase(UPGRADE)) {
            return new Response(426, error("upgrade", "POST /play upgrades the connection: Connection: Upgrade, Upgrade: "
                    + UPGRADE));
        }
        Object w = world(q.body());
        Directory d = backend.directory();
        if (Characters.DEFAULT.equals(w)) {
            return new Response(101, "", Characters.DEFAULT);
        }
        if (!(w instanceof Long n)) {
            return new Response(400, error("bad_request", "the body is {\"world\": <number> or \"default\"}"));
        }
        Directory.World world = d.world(realm, n.intValue());
        if (world == null) {
            return new Response(404, error("unknown_world", "world " + n + " is not one of " + realm + "'s"));
        }
        if (world.full()) {
            return new Response(409, error("full", "world " + n + " is full"));
        }
        return new Response(101, "", String.valueOf(n));
    }

    /** The body's {@code world}; null where it has none. */
    private static Object world(byte[] body) {
        try {
            return Json.object(new String(body, StandardCharsets.UTF_8)).get("world");
        } catch (IllegalArgumentException e) {
            return null;
        }
    }

    private Response setWorld(String name, byte[] body) throws IOException {
        Directory d = backend.directory();
        String character = d.character(name, realm);
        if (character == null) {
            return new Response(404, error("not_found", "no character of yours in " + realm + " is called " + name));
        }
        Map<String, Object> o;
        try {
            o = Json.object(new String(body, StandardCharsets.UTF_8));
        } catch (IllegalArgumentException e) {
            return new Response(400, error("bad_request", "the body is {\"world\": <number> or \"default\"}"));
        }
        Object w = o.get("world");
        String world;
        if (Characters.DEFAULT.equals(w)) {
            world = Characters.DEFAULT;
        } else if (w instanceof Long n && d.world(realm, n.intValue()) != null) {
            world = String.valueOf(n);
        } else {
            return new Response(400, error("bad_request", "the world is \"default\" or one of " + realm + "'s worlds"));
        }
        backend.characters().write(character, realm, world);
        Map<String, Object> a = new LinkedHashMap<>();
        a.put("name", character);
        a.put("world", value(world));
        return new Response(200, Json.write(a));
    }

    private static Response notAllowed() {
        return new Response(405, error("method", "not a method of this route"));
    }

    static String error(String code, String message) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("error", code);
        o.put("message", message);
        return Json.write(o);
    }

    static void write(OutputStream out, Response r) throws IOException {
        if (r.status() == 101) {
            out.write(("HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: " + UPGRADE + "\r\n\r\n")
                    .getBytes(StandardCharsets.ISO_8859_1));
            out.flush();
            return;
        }
        byte[] body = (r.json() + "\n").getBytes(StandardCharsets.UTF_8);
        String head = "HTTP/1.1 " + r.status() + " " + reason(r.status()) + "\r\n"
                + "Content-Type: application/json\r\n"
                + "Content-Length: " + body.length + "\r\n"
                + "Cache-Control: no-store\r\n"
                + "X-Content-Type-Options: nosniff\r\n"
                + "Connection: close\r\n\r\n";
        out.write(head.getBytes(StandardCharsets.ISO_8859_1));
        out.write(body);
        out.flush();
    }

    private static String reason(int status) {
        return switch (status) {
            case 200 -> "OK";
            case 400 -> "Bad Request";
            case 401 -> "Unauthorized";
            case 403 -> "Forbidden";
            case 404 -> "Not Found";
            case 405 -> "Method Not Allowed";
            case 413 -> "Content Too Large";
            case 415 -> "Unsupported Media Type";
            case 409 -> "Conflict";
            case 421 -> "Misdirected Request";
            case 426 -> "Upgrade Required";
            default -> "Error";
        };
    }
}
