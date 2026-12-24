import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.AdminApi;
import fastrsc.backbone.admin.Order;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.PgBus;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.atomic.AtomicLong;

/**
 * The Java admin API's side of rust/admin/tests/admin_api.rs, run on the server's jars against the Postgres the test
 * started:
 *
 * <ul>
 *   <li>{@code run <host:port> <script> <out>}: each scenario of the script (rust/admin/tests/vectors/admin_api.script)
 *       on a scratch database of its own, migrated, both realms declared, its accounts on a clock the script sets, and
 *       Java's {@code AdminApi} serving them on loopback; each request sent as the script gives it, on a connection of its
 *       own, and written to {@code <out>} with the status, the {@code Content-Type} and the body Java answered (the frozen
 *       rust/admin/tests/vectors/admin_api.pairs is this file);
 *   <li>{@code json <out>}: {@code Json.read} and {@code Json.write} of the inputs in rust/admin/tests/vectors/json.txt,
 *       as {@code write(read(text))} or the refusal's message, a line each;
 *   <li>{@code order <out>}: the SQL and the cursors {@code Order} makes for a list of the staff pages' columns, each
 *       column each way.
 * </ul>
 *
 * The scratch databases are {@code adm_<n>}, the scenario's number; each request's connection says
 * {@code Connection: close}.
 */
public final class AdminApiProof {

    static final String SECRET = "0123456789abcdef0123456789abcdef-test";
    static final long NOW = 1_794_618_000_000L;

    public static void main(String[] args) {
        try {
            switch (args[0]) {
                case "run" -> new AdminApiProof(args[1]).run(Path.of(args[2]), Path.of(args[3]));
                case "json" -> json(Path.of(args[1]), Path.of(args[2]));
                case "order" -> order(Path.of(args[1]));
                default -> throw new IllegalArgumentException(args[0]);
            }
        } catch (Throwable t) {
            t.printStackTrace();
            System.exit(1);
        }
        // The deployment's and the servers' threads are not all daemons.
        System.exit(0);
    }

    private final String host;
    private Deployment deployment;
    private AdminApi api;
    private Path scratch;
    private String url;
    private final AtomicLong clock = new AtomicLong(NOW);
    /** The API's policy: every user's logins or staff's alone, and operator sessions on or off (the script's words). */
    private boolean players;
    private boolean operatorSessions;

    AdminApiProof(String host) {
        this.host = host;
    }

    private void run(Path script, Path out) throws Exception {
        List<String> lines = Files.readAllLines(script, StandardCharsets.UTF_8);
        StringBuilder w = new StringBuilder();
        int scenario = 0;
        Request pending = null;
        int at = 0;
        try {
        for (String line : lines) {
            at++;
            if (pending != null) {
                String rest = line.length() > 2 ? line.substring(2) : "";
                if (line.startsWith("H ")) {
                    pending.headers.add(rest);
                } else if (line.startsWith("B ")) {
                    pending.body = bytes(rest);
                } else if (line.startsWith("Z ")) {
                    pending.body = new byte[Integer.parseInt(rest)];
                } else if (line.startsWith("A ")) {
                    pending.auth = rest.equals("-") ? null : unescape(rest);
                } else {
                    answer(pending, w);
                    pending = null;
                }
                if (pending != null) {
                    w.append(line).append('\n');
                    continue;
                }
            }
            if (line.startsWith("= ") || line.startsWith("< ")) {
                continue;
            }
            w.append(line).append('\n');
            if (line.isEmpty() || line.startsWith("#")) {
                continue;
            }
            String word = line.contains(" ") ? line.substring(0, line.indexOf(' ')) : line;
            String rest = line.contains(" ") ? line.substring(line.indexOf(' ') + 1) : "";
            switch (word) {
                case "scenario" -> {
                    close();
                    scenario++;
                    open(scenario);
                }
                case "players" -> {
                    players = Boolean.parseBoolean(rest);
                    restart();
                }
                case "operator-sessions" -> {
                    operatorSessions = Boolean.parseBoolean(rest);
                    restart();
                }
                case "clock" -> clock.set(Long.parseLong(rest));
                case "sql" -> sql(rest);
                case ">" -> pending = new Request(rest.substring(0, rest.indexOf(' ')), rest.substring(rest.indexOf(' ') + 1));
                case "R" -> {
                    byte[] got = raw(bytes(rest));
                    answer(got, w);
                }
                case "H", "B", "Z", "A" -> throw new IllegalStateException("no request for " + line);
                default -> throw new IllegalArgumentException("not a script line: " + line);
            }
        }
        if (pending != null) {
            answer(pending, w);
        }
        } catch (Exception e) {
            throw new IllegalStateException("script line " + at + ": " + lines.get(at - 1), e);
        } finally {
            close();
        }
        Files.writeString(out, w.toString(), StandardCharsets.UTF_8);
    }

    // The request's parts after its "> METHOD target" line.
    private final class Request {
        final String method;
        final String target;
        final List<String> headers = new ArrayList<>();
        String auth = "Bearer " + SECRET;
        byte[] body;

        Request(String method, String target) {
            this.method = method;
            this.target = target;
        }
    }

    private void open(int n) throws Exception {
        String name = "adm_" + n;
        try (Connection c = DriverManager.getConnection("jdbc:postgresql://" + host + "/postgres", "postgres", null);
                Statement s = c.createStatement()) {
            s.execute("DROP DATABASE IF EXISTS " + name + " WITH (FORCE)");
            s.execute("CREATE DATABASE " + name);
        }
        url = "jdbc:postgresql://" + host + "/" + name;
        Database db = Database.open(Database.Config.of(url, "postgres", null, "admin api proof")
                .withPool(4).withTimeouts(Duration.ofSeconds(2), Duration.ofSeconds(10)));
        deployment = new Deployment(db, new PgBus(db, Endpoint.Mode.STEPPED, Duration.ofMillis(200)), Duration.ofSeconds(30),
                Duration.ofMinutes(10));
        deployment.defineRealm("radium");
        deployment.defineRealm("kimchi");
        scratch = Files.createTempDirectory("admin-api-proof");
        clock.set(NOW);
        players = false;
        operatorSessions = false;
        start();
    }

    private void start() throws Exception {
        Accounts accounts = new Accounts(deployment, Map.of("radium", Accounts.RealmRules.DEFAULT, "kimchi", Accounts.RealmRules.DEFAULT),
                () -> {
                    throw new IllegalStateException("no importer in this proof");
                }, id -> null, scratch, clock::get);
        api = AdminApi.start(accounts, new AdminApi.Settings(new InetSocketAddress("127.0.0.1", 0), SECRET.getBytes(StandardCharsets.UTF_8),
                1 << 20, scratch, Accounts.MapPolicy.of(players).withOperatorSessions(operatorSessions)),
                line -> System.err.println("api: " + line));
    }

    private void restart() throws Exception {
        api.close();
        start();
    }

    private void close() {
        if (api != null) {
            api.close();
            api = null;
        }
        if (deployment != null) {
            deployment.close();
            deployment = null;
        }
    }

    private void sql(String statement) throws Exception {
        try (Connection c = DriverManager.getConnection(url, "postgres", null); Statement s = c.createStatement()) {
            s.execute(statement);
        }
    }

    private void answer(Request r, StringBuilder w) throws Exception {
        ByteArrayOutputStream head = new ByteArrayOutputStream();
        StringBuilder h = new StringBuilder();
        h.append(r.method).append(' ').append(r.target).append(" HTTP/1.1\r\n");
        h.append("Host: 127.0.0.1:").append(api.address().getPort()).append("\r\n");
        if (r.auth != null) {
            h.append("Authorization: ").append(r.auth).append("\r\n");
        }
        for (String x : r.headers) {
            h.append(x).append("\r\n");
        }
        if (r.body != null) {
            h.append("Content-Length: ").append(r.body.length).append("\r\n");
        }
        h.append("Connection: close\r\n\r\n");
        head.write(h.toString().getBytes(StandardCharsets.UTF_8));
        if (r.body != null) {
            head.write(r.body);
        }
        answer(raw(head.toByteArray()), w);
    }

    /** The request's bytes sent, the reply read to the connection's end; written while it is read, the server may answer early. */
    private byte[] raw(byte[] request) throws Exception {
        try (Socket s = new Socket("127.0.0.1", api.address().getPort())) {
            s.setSoTimeout(20_000);
            OutputStream o = s.getOutputStream();
            Thread writer = Thread.ofVirtual().start(() -> {
                try {
                    o.write(request);
                    o.flush();
                } catch (Exception e) {
                    // the server answered and closed first
                }
            });
            ByteArrayOutputStream got = new ByteArrayOutputStream();
            InputStream in = s.getInputStream();
            byte[] buf = new byte[8192];
            try {
                for (int n; (n = in.read(buf)) >= 0; ) {
                    got.write(buf, 0, n);
                }
            } catch (java.net.SocketException e) {
                // a reset after the answer
            }
            writer.join();
            return got.toByteArray();
        }
    }

    /** Each reply's status, its Content-Type and its body by its length, the interim 100s passed over. */
    static void answer(byte[] reply, StringBuilder w) {
        String text = new String(reply, StandardCharsets.ISO_8859_1);
        if (text.isEmpty()) {
            w.append("= none\n");
        }
        while (!text.isEmpty()) {
            int end = text.indexOf("\r\n\r\n");
            if (end < 0) {
                w.append("= cut ").append(escape(text)).append('\n');
                return;
            }
            String[] head = text.substring(0, end).split("\r\n");
            String status = head[0].split(" ")[1];
            String type = "-";
            int length = 0;
            for (int i = 1; i < head.length; i++) {
                int colon = head[i].indexOf(':');
                String name = head[i].substring(0, colon);
                String value = head[i].substring(colon + 1).strip();
                if (name.equalsIgnoreCase("Content-Type")) {
                    type = value;
                } else if (name.equalsIgnoreCase("Content-Length")) {
                    length = Integer.parseInt(value);
                }
            }
            text = text.substring(end + 4);
            if (status.equals("100")) {
                continue;
            }
            byte[] body = text.substring(0, Math.min(length, text.length())).getBytes(StandardCharsets.ISO_8859_1);
            text = text.substring(Math.min(length, text.length()));
            w.append("= ").append(status).append(' ').append(type).append('\n');
            w.append("< ").append(escape(new String(body, StandardCharsets.UTF_8))).append('\n');
        }
    }

    /** {@code s} on one line: backslash, CR, LF and the other controls escaped as {@code \\}, {@code \r}, {@code \n}, {@code \xHH}. */
    static String escape(String s) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '\\' -> b.append("\\\\");
                case '\r' -> b.append("\\r");
                case '\n' -> b.append("\\n");
                default -> {
                    if (c < 0x20 || c == 0x7f) {
                        b.append(String.format("\\x%02x", (int) c));
                    } else {
                        b.append(c);
                    }
                }
            }
        }
        return b.toString();
    }

    /** A script line's bytes: its text in UTF-8, each {@code \\xHH} the byte itself. */
    static byte[] bytes(String s) {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        StringBuilder run = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            if (s.charAt(i) == '\\' && i + 1 < s.length() && s.charAt(i + 1) == 'x') {
                b.writeBytes(unescape(run.toString()).getBytes(StandardCharsets.UTF_8));
                run.setLength(0);
                b.write(Integer.parseInt(s.substring(i + 2, i + 4), 16));
                i += 3;
            } else if (s.charAt(i) == '\\') {
                run.append(s, i, i + 2);
                i++;
            } else {
                run.append(s.charAt(i));
            }
        }
        b.writeBytes(unescape(run.toString()).getBytes(StandardCharsets.UTF_8));
        return b.toByteArray();
    }

    static String unescape(String s) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c != '\\') {
                b.append(c);
                continue;
            }
            char e = s.charAt(++i);
            switch (e) {
                case '\\' -> b.append('\\');
                case 'r' -> b.append('\r');
                case 'n' -> b.append('\n');
                case 't' -> b.append('\t');
                case 'x' -> {
                    b.append((char) Integer.parseInt(s.substring(i + 1, i + 3), 16));
                    i += 2;
                }
                default -> throw new IllegalArgumentException("escape \\" + e);
            }
        }
        return b.toString();
    }

    // ---- Json ----

    private static void json(Path in, Path out) throws Exception {
        Class<?> json = Class.forName("fastrsc.backbone.admin.Json");
        Method read = json.getDeclaredMethod("read", String.class);
        Method write = json.getDeclaredMethod("write", Object.class);
        read.setAccessible(true);
        write.setAccessible(true);
        StringBuilder w = new StringBuilder();
        for (String line : Files.readAllLines(in, StandardCharsets.UTF_8)) {
            if (!line.startsWith("? ")) {
                continue;
            }
            String text = unescape(line.substring(2));
            w.append(line).append('\n');
            try {
                // As the API sends it: UTF-8, an unpaired surrogate '?'.
                String written = (String) write.invoke(null, read.invoke(null, text));
                w.append("= ").append(escape(new String(written.getBytes(StandardCharsets.UTF_8), StandardCharsets.UTF_8))).append('\n');
            } catch (InvocationTargetException e) {
                w.append("! ").append(escape(e.getCause().getMessage())).append('\n');
            }
        }
        Files.writeString(out, w.toString(), StandardCharsets.UTF_8);
    }

    // ---- Order ----

    /** The login history's columns (LoginHistoryReads.USER_SESSIONS) and the handovers' (StaffReads.HANDOVERS), as written there. */
    static final Map<String, Order.Columns> LISTS = Map.of(
            "sessions", Order.Columns.of("login",
                    List.of(Order.key("s.login_ms", Order.Type.LONG), Order.key("s.instance", Order.Type.LONG), Order.key("s.seq", Order.Type.LONG)),
                    Order.column("login", true, Order.key("s.login_ms", Order.Type.LONG)),
                    Order.column("account", false, Order.key("lower(coalesce(a.username, s.username))", Order.Type.TEXT)),
                    Order.column("world", false, Order.key("s.world", Order.Type.LONG)),
                    Order.column("lasted", true, Order.key("s.logout_ms IS NULL", Order.Type.BOOL),
                            Order.key("CASE WHEN s.logout_ms IS NULL THEN -s.login_ms ELSE s.logout_ms - s.login_ms END", Order.Type.LONG)),
                    Order.column("end", false,
                            Order.orEmpty("CASE WHEN s.logout_ms IS NULL THEN 'online' ELSE s.logout_reason::text END", Order.Type.TEXT)),
                    Order.column("client", false, Order.orEmpty("lower(s.client_family)", Order.Type.TEXT),
                            Order.key("s.client_version", Order.Type.LONG)),
                    Order.column("ip", false, Order.orEmpty("s.net", Order.Type.INET))),
            "handovers", Order.Columns.of("when",
                    List.of(Order.key("x.at", Order.Type.TIME), Order.key("x.pairing", Order.Type.LONG), Order.key("x.item_id", Order.Type.LONG),
                            Order.key("x.giver", Order.Type.LONG)),
                    Order.column("when", true, Order.key("x.at", Order.Type.TIME)),
                    Order.column("gave", true, Order.key("x.gave", Order.Type.BOOL)),
                    Order.column("with", false, Order.orEmpty("lower(x.other)", Order.Type.TEXT)),
                    Order.column("item", false, Order.key("x.item_id", Order.Type.LONG)),
                    Order.column("amount", true, Order.key("x.amount", Order.Type.LONG)),
                    Order.column("cause", false, Order.key("x.cause", Order.Type.TEXT)),
                    Order.column("world", false, Order.key("x.world", Order.Type.LONG))));

    private static void order(Path out) throws Exception {
        StringBuilder w = new StringBuilder();
        for (String list : List.of("sessions", "handovers")) {
            Order.Columns cols = LISTS.get(list);
            List<String> names = new ArrayList<>(cols.names());
            names.sort(null);
            names.add(0, "-");
            names.add("nope");
            for (String name : names) {
                for (Boolean desc : new Boolean[] {null, false, true}) {
                    w.append("pick ").append(list).append(' ').append(name).append(' ').append(desc).append('\n');
                    Order.Sorted s;
                    try {
                        s = cols.pick(name.equals("-") ? null : name, desc, n -> !n.equals("ip"));
                    } catch (Accounts.Refused e) {
                        w.append("! ").append(e.kind()).append(' ').append(e.getMessage()).append('\n');
                        continue;
                    }
                    w.append("select ").append(s.select()).append('\n');
                    w.append("orderBy ").append(s.orderBy()).append('\n');
                    w.append("after ").append(s.after()).append('\n');
                    Object[] values = new Object[s.keys().size()];
                    for (int i = 0; i < values.length; i++) {
                        values[i] = switch (s.keys().get(i).type()) {
                            case LONG, TIME -> (long) (i * 1000 - 7);
                            case BOOL -> i % 2 == 0;
                            case TEXT, INET -> "v\"" + i;
                        };
                    }
                    String cursor = s.cursor(values);
                    w.append("cursor ").append(cursor).append('\n');
                    w.append("open ").append(java.util.Arrays.toString(s.open(cursor))).append('\n');
                    for (String bad : List.of("x", "{}", cursor.replace("\"desc\":" + s.desc(), "\"desc\":" + !s.desc()),
                            cursor.replace("[", "[1,"), "{\"sort\":\"" + s.column().name() + "\",\"desc\":" + s.desc() + ",\"after\":"
                                    + (values.length == 0 ? "[]" : "[null" + ",0".repeat(values.length - 1) + "]") + "}")) {
                        try {
                            s.open(bad);
                            w.append("opened ").append(bad).append('\n');
                        } catch (Accounts.Refused e) {
                            w.append("refused ").append(e.kind()).append(' ').append(e.getMessage()).append('\n');
                        }
                    }
                }
            }
        }
        Files.writeString(out, w.toString(), StandardCharsets.UTF_8);
    }
}
