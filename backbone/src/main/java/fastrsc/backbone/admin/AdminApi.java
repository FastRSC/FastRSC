package fastrsc.backbone.admin;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;
import fastrsc.backbone.Database;
import fastrsc.backbone.importer.ImportReport;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.URLDecoder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;

/**
 * The internal admin API the website calls (a proof of concept): the operator's account tools ({@link Accounts}, the
 * same code {@link AccountsCli} runs), a website export's import, the world map's staff logins, and the chat filter's
 * lists for a staff member's map session ({@link FilterWords}), as JSON over HTTP on the JDK's server. Its contract is
 * {@code openapi.yaml} beside this class, served at {@code /openapi.yaml}.
 *
 * <p>Every request carries the shared secret ({@code Authorization: Bearer <secret>}), compared in constant time; a
 * request without it is answered 401 before anything is read. The server binds to the loopback address unless the
 * config names another, and refuses to start without a secret. A refusal is a status and
 * {@code {"error": <kind>, "message": <why>}}: 404 no account, 409 online (a password or a rename), taken or imported
 * before, 422 against the rules (a realm named for the group, a ban or a mute among them), 403 a map login that is not a
 * staff member's, 400 a request or export that does not read, 413 a body past its limit, 503 the database out of reach.
 */
public final class AdminApi implements AutoCloseable {

    /** The config's keys, beside the deployment's (the importer's config file). */
    public record Settings(InetSocketAddress bind, byte[] secret, int maxExportBytes, Path scratch, Accounts.MapPolicy map) {

        /** Settings that take only staff members' world map logins. */
        public Settings(InetSocketAddress bind, byte[] secret, int maxExportBytes, Path scratch) {
            this(bind, secret, maxExportBytes, scratch, false);
        }

        /** Settings whose world map sessions last as long as {@link Accounts.MapPolicy#of} says. */
        public Settings(InetSocketAddress bind, byte[] secret, int maxExportBytes, Path scratch, boolean mapPlayerLogins) {
            this(bind, secret, maxExportBytes, scratch, Accounts.MapPolicy.of(mapPlayerLogins));
        }

        public boolean mapPlayerLogins() {
            return map.players();
        }

        /**
         * <pre>
         * admin.secret_file = /etc/fastrsc/admin-secret   (required: its first line, at least 32 characters)
         * admin.bind = 127.0.0.1                         (default)
         * admin.port = 43480                             (default)
         * admin.max_export_bytes = 16777216              (default)
         * admin.scratch = /var/lib/fastrsc/admin         (default: java.io.tmpdir)
         * admin.map_player_logins = true                 (default: every account logs in to the website; false: staff alone)
         * admin.map_session_days = 30                    (default: a map session's life after its last use)
         * admin.map_session_max_days = 90                (default: a map session's life after its login, at most)
         * site.operator_sessions = false                 (default: true mints operator sessions, and they hold)
         * </pre>
         */
        public static Settings of(Properties p, Path base) throws IOException {
            String file = p.getProperty("admin.secret_file", "").trim();
            if (file.isEmpty()) {
                throw new IllegalArgumentException("the admin API needs admin.secret_file: it does not start without a shared secret");
            }
            Path f = base.resolve(file);
            if (!Files.isReadable(f)) {
                throw new IllegalArgumentException("admin.secret_file " + f + " cannot be read: the admin API does not start without a shared secret");
            }
            String secret = Files.readString(f).lines().findFirst().orElse("").strip();
            if (secret.length() < MIN_SECRET) {
                throw new IllegalArgumentException("admin.secret_file " + f + " holds a secret of " + secret.length() + " characters, under "
                        + MIN_SECRET + ": the admin API does not start without a shared secret");
            }
            InetAddress host = InetAddress.getByName(p.getProperty("admin.bind", "127.0.0.1").trim());
            int port = Integer.parseInt(p.getProperty("admin.port", "43480").trim());
            int max = Integer.parseInt(p.getProperty("admin.max_export_bytes", String.valueOf(16 << 20)).trim());
            return new Settings(new InetSocketAddress(host, port), secret.getBytes(StandardCharsets.UTF_8), max, scratch(p, base),
                    mapPolicy(p));
        }

        /** {@code admin.scratch}, relative to {@code base}; the JVM's temporary folder when unset. */
        public static Path scratch(Properties p, Path base) {
            String scratch = p.getProperty("admin.scratch", "").trim();
            return scratch.isEmpty() ? Path.of(System.getProperty("java.io.tmpdir")) : base.resolve(scratch);
        }

        /**
         * The world map's logins as {@code admin.map_player_logins}, {@code .map_session_days} and {@code
         * .map_session_max_days} say, and operator sessions as {@code site.operator_sessions} does.
         */
        public static Accounts.MapPolicy mapPolicy(Properties p) {
            String players = p.getProperty("admin.map_player_logins", "true").trim();
            if (!players.equals("true") && !players.equals("false")) {
                throw new IllegalArgumentException("admin.map_player_logins is true or false, not " + players);
            }
            long idle = days(p, "admin.map_session_days", 30);
            long most = days(p, "admin.map_session_max_days", 90);
            if (idle > most) {
                throw new IllegalArgumentException("admin.map_session_days (" + idle + ") is at most admin.map_session_max_days (" + most + ")");
            }
            String operator = p.getProperty(OPERATOR_SESSIONS, "false").trim();
            if (!operator.equals("true") && !operator.equals("false")) {
                throw new IllegalArgumentException(OPERATOR_SESSIONS + " is true or false, not " + operator);
            }
            return new Accounts.MapPolicy(players.equals("true"), java.time.Duration.ofDays(idle), java.time.Duration.ofDays(most),
                    operator.equals("true"));
        }

        private static long days(Properties p, String key, long otherwise) {
            String v = p.getProperty(key, "").trim();
            if (v.isEmpty()) {
                return otherwise;
            }
            try {
                long d = Long.parseLong(v);
                if (d >= 1) {
                    return d;
                }
            } catch (NumberFormatException e) {
                // refused below
            }
            throw new IllegalArgumentException(key + " is a whole number of days, 1 or more, not " + v);
        }
    }

    static final int MIN_SECRET = 32;
    /** The setting that turns operator sessions on ({@link Accounts#operatorSession}): off unless {@code true}. */
    public static final String OPERATOR_SESSIONS = "site.operator_sessions";
    private static final int MAX_JSON = 64 << 10;
    /** The connections open at once past which a new one is closed as it is accepted. */
    static final int MAX_CONNECTIONS = 256;

    static {
        // The JDK's server reads its bound once, at its first start in the JVM: the admin API's process starts no
        // other. A deliberate deviation (design §2, D-admin-connections).
        if (System.getProperty("sun.net.httpserver.maxConnections") == null) {
            System.setProperty("sun.net.httpserver.maxConnections", Integer.toString(MAX_CONNECTIONS));
        }
    }

    private final HttpServer server;
    private final ExecutorService executor;
    private final Accounts accounts;
    private final FilterWords filterWords;
    private final byte[] secret;
    private final int maxExport;
    private final Accounts.MapPolicy map;
    private final Consumer<String> log;

    private AdminApi(Accounts accounts, Settings settings, Consumer<String> log) throws IOException {
        if (settings.secret() == null || settings.secret().length < MIN_SECRET) {
            throw new IllegalArgumentException("the admin API does not start without a shared secret of " + MIN_SECRET + " characters");
        }
        this.accounts = accounts;
        this.filterWords = new FilterWords(accounts.deployment(), accounts.staffReads());
        this.secret = settings.secret().clone();
        this.maxExport = settings.maxExportBytes();
        this.map = settings.map();
        this.log = log;
        this.server = HttpServer.create(settings.bind(), 64);
        this.executor = Executors.newVirtualThreadPerTaskExecutor();
        server.setExecutor(executor);
        server.createContext("/", this::handle);
        server.start();
    }

    /** Serves {@code accounts} at the settings' address until {@link #close}. */
    public static AdminApi start(Accounts accounts, Settings settings, Consumer<String> log) throws IOException {
        return new AdminApi(accounts, settings, log);
    }

    public InetSocketAddress address() {
        return server.getAddress();
    }

    @Override
    public void close() {
        server.stop(1);
        executor.close();
    }

    /** {@code AdminApi <config.properties>}: the deployment as the importer's config names it, with the admin keys. */
    public static void main(String[] args) throws Exception {
        if (args.length != 1) {
            System.err.println("AdminApi <config.properties>");
            System.exit(2);
        }
        Path config = Path.of(args[0]);
        Settings settings;
        try {
            settings = Settings.of(fastrsc.backbone.importer.ImportCli.properties(config), config.toAbsolutePath().getParent());
        } catch (IllegalArgumentException e) {
            System.err.println(e.getMessage());
            System.exit(2);
            return;
        }
        Files.createDirectories(settings.scratch());
        Operator op = Operator.open(config, settings.scratch());
        // The export's importer reads its realms' worlds now, so a config it cannot read stops the start.
        op.importer();
        AdminApi api = start(op.accounts(), settings, line -> System.err.println(java.time.Instant.now() + " " + line));
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            api.close();
            op.close();
        }));
        System.err.println("the admin API listens on " + api.address());
        Thread.currentThread().join();
    }

    // ---- requests ----

    /** A request that does not read: 400, or 413 for a body past its limit. */
    private static final class BadRequest extends RuntimeException {
        final int status;

        BadRequest(int status, String why) {
            super(why, null, false, false);
            this.status = status;
        }
    }

    private record Reply(int status, Object body) {}

    private void handle(HttpExchange x) throws IOException {
        int status = 500;
        try {
            Reply r;
            if (!authorized(x)) {
                x.getResponseHeaders().add("WWW-Authenticate", "Bearer");
                r = error(401, "unauthorized", "a request carries the shared secret: Authorization: Bearer <secret>");
            } else {
                r = route(x);
            }
            status = r.status();
            send(x, r);
        } catch (RuntimeException e) {
            log.accept("admin API: " + x.getRequestMethod() + " " + x.getRequestURI().getRawPath() + " failed: " + e);
            try {
                send(x, error(500, "internal", "the request failed; the server's log says why"));
            } catch (IOException | RuntimeException ignored) {
                // the exchange is closed below whatever was sent
            }
        } finally {
            x.close();
            log.accept("admin API: " + x.getRequestMethod() + " " + x.getRequestURI().getRawPath() + " " + status);
        }
    }

    private boolean authorized(HttpExchange x) {
        String h = x.getRequestHeaders().getFirst("Authorization");
        if (h == null || !h.startsWith("Bearer ")) {
            return false;
        }
        return MessageDigest.isEqual(h.substring("Bearer ".length()).strip().getBytes(StandardCharsets.UTF_8), secret);
    }

    private Reply route(HttpExchange x) {
        String method = x.getRequestMethod();
        List<String> path = segments(x.getRequestURI().getRawPath());
        Map<String, String> query = query(x.getRequestURI().getRawQuery());
        try {
            if (path.equals(List.of("openapi.yaml"))) {
                return allow(method, "GET") ? new Reply(200, new Yaml(spec())) : notAllowed();
            }
            if (path.size() < 2 || !path.get(0).equals("v1")) {
                return error(404, "not_found", "no such path");
            }
            String resource = path.get(1);
            int n = path.size();
            if (resource.equals("health") && n == 2) {
                return allow(method, "GET") ? new Reply(200, Map.of("ok", true)) : notAllowed();
            }
            if (resource.equals("names") && n == 3) {
                if (!allow(method, "GET")) {
                    return notAllowed();
                }
                Accounts.NameCheck c = accounts.nameCheck(path.get(2));
                Map<String, Object> o = new LinkedHashMap<>();
                o.put("name", c.name());
                o.put("available", c.available());
                o.put("reason", c.reason());
                return new Reply(200, o);
            }
            if (resource.equals("imports") && n == 2) {
                if (!allow(method, "POST")) {
                    return notAllowed();
                }
                byte[] zip = body(x, maxExport);
                return new Reply(201, imported(accounts.importExport(zip, query.get("name"))));
            }
            if (resource.equals("map-sessions") && n == 3 && path.get(2).equals("logout")) {
                if (!allow(method, "POST")) {
                    return notAllowed();
                }
                Map<String, Object> b = json(x);
                boolean ended = accounts.mapLogoutByToken(string(b, "token", true), or(string(b, "reason", false), "logout"));
                return ended ? new Reply(204, null) : error(404, "not_found", "no live map session has the token");
            }
            if (resource.equals("map-sessions") && n == 3 && path.get(2).equals("resolve")) {
                if (!allow(method, "POST")) {
                    return notAllowed();
                }
                Accounts.MapSession s = accounts.mapResolve(string(json(x), "token", true), map);
                return s == null ? error(404, "not_found", "no live map session has the token") : new Reply(200, mapSession(s));
            }
            if (resource.equals("map-sessions") && (n == 3 || n == 4 && path.get(3).equals("end"))) {
                String id = path.get(2);
                if (n == 4) {
                    if (!allow(method, "POST")) {
                        return notAllowed();
                    }
                    accounts.mapLogout(id, string(json(x), "reason", true));
                    return new Reply(204, null);
                }
                if (!allow(method, "GET")) {
                    return notAllowed();
                }
                Accounts.MapSessionState s = accounts.mapSession(id, map);
                Map<String, Object> o = new LinkedHashMap<>();
                o.put("session", s.id());
                o.put("username", s.username());
                o.put("group", s.group());
                o.put("groupName", s.groupName());
                o.put("staff", s.staff());
                o.put("valid", s.valid());
                return new Reply(200, o);
            }
            if (resource.equals("filter-words") && n == 2) {
                if (!allow(method, "GET")) {
                    return notAllowed();
                }
                FilterWords.Lists l = filterWords.lists(staffActor(x));
                Map<String, Object> o = new LinkedHashMap<>();
                o.put("bad", l.bad());
                o.put("good", l.good());
                o.put("alert", l.alert());
                return new Reply(200, o);
            }
            if (resource.equals("filter-words") && (n == 3 || n == 4)) {
                fastrsc.server.player.WordFilter.Kind kind;
                try {
                    kind = fastrsc.server.player.WordFilter.Kind.ofKey(path.get(2));
                } catch (IllegalArgumentException e) {
                    return error(404, "not_found", "no word list " + path.get(2) + ": bad, good or alert");
                }
                List<String> words;
                if (n == 3) {
                    if (!allow(method, "POST")) {
                        return notAllowed();
                    }
                    Map<String, Object> b = json(x);
                    words = filterWords.add(staffActor(x), kind, string(b, "word", true));
                } else {
                    if (!allow(method, "DELETE")) {
                        return notAllowed();
                    }
                    words = filterWords.remove(staffActor(x), kind, path.get(3));
                }
                Map<String, Object> o = new LinkedHashMap<>();
                o.put("list", kind.key());
                o.put("words", words);
                return new Reply(200, o);
            }
            if (resource.equals("logins") || resource.equals("login-refusals")) {
                return loginHistory(x, method, path, query);
            }
            if (resource.equals("users")) {
                return users(x, method, path);
            }
            if (resource.equals("accounts") && n == 2) {
                if (!allow(method, "POST")) {
                    return notAllowed();
                }
                Map<String, Object> b = json(x);
                Accounts.Account a = accounts.create(string(b, "name", true), string(b, "password", true),
                        creationIp(string(b, "creationIp", false)), bool(b, "adminOnly"));
                return new Reply(201, account(a));
            }
            if (resource.equals("accounts") && n >= 3) {
                String name = path.get(2);
                String part = n == 3 ? "" : path.get(3);
                if (n > 4) {
                    return error(404, "not_found", "no such path");
                }
                switch (part) {
                    case "" -> {
                        return allow(method, "GET") ? new Reply(200, account(accounts.lookup(name))) : notAllowed();
                    }
                    case "password" -> {
                        if (!allow(method, "PUT")) {
                            return notAllowed();
                        }
                        accounts.setPassword(name, string(json(x), "password", true));
                        return new Reply(204, null);
                    }
                    case "group" -> {
                        if (!allow(method, "PUT")) {
                            return notAllowed();
                        }
                        Map<String, Object> b = json(x);
                        Object g = b.get("group");
                        if (!(g instanceof String) && !(g instanceof Long)) {
                            throw new BadRequest(400, "group is a group id or name");
                        }
                        noRealm(b);
                        Accounts.GroupChange c = accounts.setGroup(name, String.valueOf(g), bool(b, "owner"));
                        Map<String, Object> o = new LinkedHashMap<>();
                        o.put("username", c.username());
                        o.put("before", c.before());
                        o.put("group", c.after());
                        return new Reply(200, o);
                    }
                    case "bans" -> {
                        if (method.equals("POST")) {
                            Map<String, Object> b = json(x);
                            long minutes = number(b, "minutes");
                            noRealm(b);
                            Accounts.Ban ban = accounts.ban(name, minutes, or(string(b, "by", false), "admin-api"));
                            return new Reply(201, Map.of("until", ban.until()));
                        }
                        if (method.equals("DELETE")) {
                            noRealm(query);
                            return new Reply(200, Map.of("lifted", accounts.unban(name)));
                        }
                        return notAllowed();
                    }
                    case "mute" -> {
                        if (!allow(method, "PUT")) {
                            return notAllowed();
                        }
                        Map<String, Object> b = json(x);
                        long minutes = number(b, "minutes");
                        boolean globalOnly = bool(b, "globalChatOnly");
                        noRealm(b);
                        Accounts.Mute m = accounts.mute(name, minutes, globalOnly);
                        Map<String, Object> o = new LinkedHashMap<>();
                        o.put("until", m.until());
                        o.put("globalChatOnly", m.globalOnly());
                        return new Reply(200, o);
                    }
                    case "rename" -> {
                        if (!allow(method, "POST")) {
                            return notAllowed();
                        }
                        Map<String, Object> b = json(x);
                        Accounts.Rename r = accounts.rename(name, string(b, "newName", true), bool(b, "inappropriate"),
                                or(string(b, "reason", false), ""), or(string(b, "by", false), "admin-api"), bool(b, "adminOnly"));
                        Map<String, Object> o = new LinkedHashMap<>();
                        o.put("from", r.from());
                        o.put("to", r.to());
                        o.put("changeType", r.changeType());
                        o.put("formerName", r.formerName());
                        o.put("atLogout", r.atLogout());
                        return new Reply(200, o);
                    }
                    default -> {
                        return error(404, "not_found", "no such path");
                    }
                }
            }
            return error(404, "not_found", "no such path");
        } catch (Accounts.Refused e) {
            return switch (e.kind()) {
                case NOT_FOUND -> error(404, "not_found", e.getMessage());
                case ONLINE -> error(409, "online", e.getMessage());
                case TAKEN -> error(409, "taken", e.getMessage());
                case REPEAT -> error(409, "imported_before", e.getMessage());
                case RULES -> error(422, "rules", e.getMessage());
                case BAD_EXPORT -> error(400, "bad_export", e.getMessage());
                case DENIED -> error(403, "denied", e.getMessage());
                case FORBIDDEN -> error(403, "forbidden", e.getMessage());
                case FIRST_CHARACTER -> error(403, "first_character", e.getMessage());
                case IN_FORCE -> error(409, "in_force", e.getMessage());
                case STEP_UP -> error(403, "step_up", e.getMessage());
            };
        } catch (BadRequest e) {
            return error(e.status, e.status == 413 ? "too_large" : "bad_request", e.getMessage());
        } catch (Json.Malformed e) {
            return error(400, "bad_request", "the body is not JSON: " + e.getMessage());
        } catch (Database.DatabaseException e) {
            if (Database.poolTimeout(e)) {
                return error(503, "database", "the database's connections are all in use");
            }
            if (Database.connectionLost(e)) {
                return error(503, "database", "the database is out of reach");
            }
            log.accept("admin API: " + method + " " + x.getRequestURI().getRawPath() + ": " + e);
            return error(500, "internal", "the change failed; the server's log says why");
        }
    }

    /**
     * The users (docs/2026-11-27-users-and-accounts.md): POST {@code /v1/users} {@code {label}} makes a test login; GET
     * {@code /v1/users/{user}} reads one; POST {@code /v1/users/{user}/accounts} {@code {name, creationIp, adminOnly}}
     * gives them a new account; POST {@code /v1/users/{user}/sessions} {@code {label, hours}} mints an operator session
     * ({@link Accounts#operatorSession}), its token in that answer alone; DELETE {@code /v1/users/{user}/sessions/{id}}
     * ends one. A user is named as {@link Users#resolve} names one ({@code #<id>}, {@code handle:}, {@code label:}, …).
     */
    private Reply users(HttpExchange x, String method, List<String> path) {
        int n = path.size();
        String part = n >= 4 ? path.get(3) : "";
        String allowed = n == 2 ? "POST" : n == 3 ? "GET" : n == 4 && (part.equals("accounts") || part.equals("sessions")) ? "POST"
                : n == 5 && part.equals("sessions") ? "DELETE" : null;
        if (allowed == null) {
            return error(404, "not_found", "no such path");
        }
        if (!allow(method, allowed)) {
            return notAllowed();
        }
        Users users = accounts.users();
        if (n == 2) {
            long id = users.create(string(json(x), "label", true), true);
            return new Reply(201, user(users.user(id)));
        }
        Long u = users.resolve(path.get(2));
        if (u == null) {
            return error(404, "not_found", "no user " + path.get(2) + " (#<id>, handle:<handle>, <provider>:<subject>, account:<name>,"
                    + " label:<label>)");
        }
        if (n == 3) {
            return new Reply(200, user(users.user(u)));
        }
        if (part.equals("accounts")) {
            Map<String, Object> b = json(x);
            Accounts.Account a = accounts.createFor(u, string(b, "name", true), creationIp(string(b, "creationIp", false)),
                    bool(b, "adminOnly"));
            return new Reply(201, account(a));
        }
        if (n == 4) {
            Map<String, Object> b = json(x);
            long hours = Math.clamp(number(b, "hours"), 0, Accounts.OPERATOR_SESSION_MAX.toHours() + 1);
            Accounts.MapSession s = accounts.operatorSession(u, java.time.Duration.ofHours(hours), string(b, "label", true), map);
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("session", s.id());
            o.put("token", s.token());
            o.put("expiresAt", s.expiresMs());
            o.put("username", s.username());
            return new Reply(201, o);
        }
        return accounts.endOperatorSession(u, path.get(4)) ? new Reply(204, null)
                : error(404, "not_found", "no operator session " + path.get(4) + " of the user's");
    }

    private static Map<String, Object> user(Users.User u) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("id", u.id());
        o.put("handle", u.handle());
        o.put("label", u.label());
        o.put("test", u.test());
        o.put("group", u.rank());
        o.put("groupName", u.groupName());
        o.put("logins", u.logins().stream().map(Users.Login::provider).toList());
        o.put("accounts", u.accounts().stream().map(Users.OwnedAccount::name).toList());
        return o;
    }

    /** The header naming the staff member a login history read is for: their world map session's id. */
    static final String ACTING_SESSION = "X-Map-Session";
    /** The header with the address the staff member's request came from, as the caller saw it; the caller's own if absent. */
    static final String ACTING_PEER = "X-Map-Peer";

    /** The header with the staff member's world map session's token, their browser's credential, for a chat filter request. */
    static final String ACTING_TOKEN = "X-Map-Token";

    /**
     * Who a chat filter request is for ({@link FilterWords}): the staff member whose live world map session's token the
     * {@link #ACTING_TOKEN} header carries, as the account stands now ({@link Accounts#staffActor}); none, a token no
     * session has and a session that no longer holds are refused alike, 403 {@code denied}. A session's id, which staff
     * rows name and anyone who reads them sees, makes no actor here.
     */
    private StaffActor staffActor(HttpExchange x) {
        String peer = x.getRequestHeaders().getFirst(ACTING_PEER);
        if (peer == null || peer.isBlank()) {
            peer = x.getRemoteAddress().getAddress().getHostAddress();
        }
        return accounts.staffActor(x.getRequestHeaders().getFirst(ACTING_TOKEN), peer.strip(), map);
    }

    /**
     * Who a login history read is for: the {@link #ACTING_SESSION} header's live world map session, as the account stands
     * now; any other is refused alike, 403 {@code denied}. The session's id is no credential (the shared secret is the
     * API's one): it names whom the caller reads for, so that the reader's group under the staff rules
     * ({@link StaffReads}), not the caller's, decides what is read and shown, and the read's staff row is theirs.
     */
    private StaffActor reader(HttpExchange x) {
        String id = x.getRequestHeaders().getFirst(ACTING_SESSION);
        String peer = x.getRequestHeaders().getFirst(ACTING_PEER);
        if (peer == null || peer.isBlank()) {
            peer = x.getRemoteAddress().getAddress().getHostAddress();
        }
        try {
            return accounts.staffActorBySession(id, peer.strip(), map);
        } catch (Accounts.Refused e) {
            throw new Accounts.Refused(Accounts.Refusal.DENIED, "the login history is read for a staff member: " + ACTING_SESSION
                    + " names their live world map session");
        }
    }

    /**
     * The login history (docs/schema.md §2.2, {@link LoginHistoryReads}): GET {@code /v1/logins} by character, account
     * or address; {@code /v1/logins/online} at a time; {@code /v1/logins/ips} of an account and {@code /v1/logins/accounts}
     * of an address; {@code /v1/login-refusals}. A read by address, or of addresses, takes the admin rank; below it the
     * rows come without the fields that name an address or a device.
     */
    private Reply loginHistory(HttpExchange x, String method, List<String> path, Map<String, String> query) {
        int n = path.size();
        String part = n == 3 ? path.get(2) : "";
        boolean refusals = path.get(1).equals("login-refusals");
        if (n > 3 || refusals && n != 2 || !List.of("", "online", "ips", "accounts").contains(part)) {
            return error(404, "not_found", "no such path");
        }
        if (!allow(method, "GET")) {
            return notAllowed();
        }
        StaffActor who = reader(x);
        StaffReads reads = accounts.staffReads();
        int limit = (int) Math.min(LoginHistoryReads.MAX_LIMIT, or(longParam(query, "limit"), (long) LoginHistoryReads.DEFAULT_LIMIT));
        if (limit < 1) {
            throw new BadRequest(400, "limit is 1 or more");
        }
        Long from = longParam(query, "from");
        Long to = longParam(query, "to");
        String before = query.get("before");
        LoginHistoryReads.Range ip = query.containsKey("ip") ? range(query.get("ip")) : null;
        try {
            if (refusals) {
                return page(reads.loginRefusals(who, query.get("name"), ip, from, to, before, limit));
            }
            switch (part) {
                case "online" -> {
                    if (ip != null) {
                        reads.require(who, fastrsc.server.staff.StaffRules.Capability.SEE_PRIVATE);
                        throw new BadRequest(400, "ip is no filter of who was online: read /v1/logins?ip= for an address's sessions");
                    }
                    Long at = longParam(query, "at");
                    if (at == null) {
                        throw new BadRequest(400, "at is required: the wall ms to read who was online at");
                    }
                    Long world = longParam(query, "world");
                    return page(reads.online(who, at, world == null ? null : world.intValue(), before, limit));
                }
                case "ips" -> {
                    String account = query.get("account");
                    if (account == null) {
                        throw new BadRequest(400, "account is required");
                    }
                    return new Reply(200, Map.of("items", reads.addressesOf(who, account, from, to, limit)));
                }
                case "accounts" -> {
                    if (ip == null) {
                        throw new BadRequest(400, "ip is required");
                    }
                    return new Reply(200, Map.of("items", reads.accountsOn(who, ip, from, to, limit)));
                }
                default -> {
                    Long character = longParam(query, "character");
                    String account = query.get("account");
                    Long world = longParam(query, "world");
                    if (character == null && account == null && ip == null) {
                        throw new BadRequest(400, "one of character, account or ip is required");
                    }
                    LoginHistoryReads.Filter f = new LoginHistoryReads.Filter(character, account, ip,
                            world == null ? null : world.intValue(), from, to, null);
                    return page(reads.logins(who, f, before, limit));
                }
            }
        } catch (LoginHistoryReads.BadCursor e) {
            throw new BadRequest(400, e.getMessage());
        }
    }

    private static Reply page(LoginHistoryReads.Page p) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("items", p.items());
        o.put("next", p.next());
        return new Reply(200, o);
    }

    private static LoginHistoryReads.Range range(String ip) {
        try {
            return LoginHistoryReads.Range.of(ip);
        } catch (IllegalArgumentException e) {
            throw new BadRequest(400, e.getMessage());
        }
    }

    /** A whole number in the query, null when absent. */
    private static Long longParam(Map<String, String> query, String key) {
        String v = query.get(key);
        if (v == null) {
            return null;
        }
        try {
            return Long.parseLong(v.strip());
        } catch (NumberFormatException e) {
            throw new BadRequest(400, key + " is a whole number");
        }
    }

    /**
     * The group, a ban and a mute are the whole account's, in every realm (docs/account-changes.md §8): a request naming a
     * realm is refused rather than made in every realm.
     */
    private static void noRealm(Map<String, ?> fields) {
        if (fields.containsKey("realm")) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "the group, a ban and a mute are the whole account's, in every realm:"
                    + " name no realm");
        }
    }

    private static boolean allow(String method, String allowed) {
        return method.equals(allowed);
    }

    private static Reply notAllowed() {
        return error(405, "method_not_allowed", "the path takes another method");
    }

    private static Reply error(int status, String kind, String message) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("error", kind);
        o.put("message", message);
        return new Reply(status, o);
    }

    /** The YAML spec as text, not JSON. */
    private record Yaml(String text) {}

    private static void send(HttpExchange x, Reply r) throws IOException {
        if (r.body() == null) {
            x.sendResponseHeaders(r.status(), -1);
            return;
        }
        byte[] b;
        if (r.body() instanceof Yaml y) {
            x.getResponseHeaders().set("Content-Type", "application/yaml");
            b = y.text().getBytes(StandardCharsets.UTF_8);
        } else {
            x.getResponseHeaders().set("Content-Type", "application/json");
            b = Json.write(r.body()).getBytes(StandardCharsets.UTF_8);
        }
        x.sendResponseHeaders(r.status(), b.length);
        try (OutputStream out = x.getResponseBody()) {
            out.write(b);
        }
    }

    static String spec() {
        try (InputStream in = AdminApi.class.getResourceAsStream("openapi.yaml")) {
            if (in == null) {
                throw new IllegalStateException("openapi.yaml is not on the class path");
            }
            return new String(in.readAllBytes(), StandardCharsets.UTF_8);
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }

    private static List<String> segments(String rawPath) {
        List<String> out = new ArrayList<>();
        for (String s : rawPath.split("/")) {
            if (!s.isEmpty()) {
                out.add(URLDecoder.decode(s.replace("+", "%2B"), StandardCharsets.UTF_8));
            }
        }
        return out;
    }

    private static Map<String, String> query(String raw) {
        Map<String, String> out = new LinkedHashMap<>();
        if (raw == null) {
            return out;
        }
        for (String kv : raw.split("&")) {
            int eq = kv.indexOf('=');
            String k = URLDecoder.decode(eq < 0 ? kv : kv.substring(0, eq), StandardCharsets.UTF_8);
            out.put(k, eq < 0 ? "" : URLDecoder.decode(kv.substring(eq + 1), StandardCharsets.UTF_8));
        }
        return out;
    }

    private static byte[] body(HttpExchange x, int limit) {
        try (InputStream in = x.getRequestBody()) {
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            byte[] buf = new byte[64 << 10];
            for (int n; (n = in.read(buf)) >= 0; ) {
                if (b.size() + n > limit) {
                    throw new BadRequest(413, "the body is larger than " + limit + " bytes");
                }
                b.write(buf, 0, n);
            }
            return b.toByteArray();
        } catch (IOException e) {
            throw new BadRequest(400, "the body could not be read: " + e.getMessage());
        }
    }

    @SuppressWarnings("unchecked")
    private static Map<String, Object> json(HttpExchange x) {
        Object v = Json.read(new String(body(x, MAX_JSON), StandardCharsets.UTF_8));
        if (!(v instanceof Map)) {
            throw new BadRequest(400, "the body is a JSON object");
        }
        return (Map<String, Object>) v;
    }

    /**
     * An account's creation IP as the request gives it: an address, written as the worlds write it
     * ({@link fastrsc.server.net.ClientAddresses#canonical}), and 0.0.0.0 when absent; anything else refused, so no row
     * holds text that no address matches.
     */
    private static String creationIp(String given) {
        if (given == null) {
            return "0.0.0.0";
        }
        String ip = fastrsc.server.net.ClientAddresses.canonical(given);
        if (ip == null) {
            throw new BadRequest(400, "creationIp is an IPv4 or IPv6 address");
        }
        return ip;
    }

    private static String string(Map<String, Object> b, String key, boolean required) {
        Object v = b.get(key);
        if (v == null) {
            if (required) {
                throw new BadRequest(400, key + " is required");
            }
            return null;
        }
        if (!(v instanceof String s)) {
            throw new BadRequest(400, key + " is a string");
        }
        return s;
    }

    private static long number(Map<String, Object> b, String key) {
        if (!(b.get(key) instanceof Long l)) {
            throw new BadRequest(400, key + " is a whole number");
        }
        return l;
    }

    private static boolean bool(Map<String, Object> b, String key) {
        Object v = b.get(key);
        if (v == null) {
            return false;
        }
        if (!(v instanceof Boolean bool)) {
            throw new BadRequest(400, key + " is true or false");
        }
        return bool;
    }

    private static String or(String v, String otherwise) {
        return v == null ? otherwise : v;
    }

    private static long or(Long v, long otherwise) {
        return v == null ? otherwise : v;
    }

    // ---- bodies ----

    private static Map<String, Object> mapSession(Accounts.MapSession s) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("session", s.id());
        if (s.token() != null) {
            o.put("token", s.token());
        }
        o.put("expiresAt", s.expiresMs());
        o.put("username", s.username());
        o.put("group", s.group());
        o.put("groupName", s.groupName());
        o.put("staff", s.staff());
        o.put("capabilities", s.capabilities().stream().map(fastrsc.server.staff.StaffRules.Capability::key).sorted().toList());
        o.put("characters", s.characters());
        return o;
    }

    private static Map<String, Object> account(Accounts.Account a) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("id", a.id());
        o.put("username", a.username());
        o.put("formerName", a.formerName());
        o.put("createdAt", a.createdAt());
        o.put("creationIp", a.creationIp());
        List<Map<String, Object>> sessions = new ArrayList<>();
        for (Accounts.Session held : a.sessions()) {
            Map<String, Object> s = new LinkedHashMap<>();
            s.put("world", held.world());
            s.put("worldName", held.worldName());
            s.put("live", held.live());
            sessions.add(s);
        }
        o.put("sessions", sessions);
        o.put("group", a.group());
        o.put("groupName", a.groupName());
        o.put("bannedUntil", a.bannedUntil());
        o.put("muteExpires", a.muteExpires());
        o.put("globalMute", a.globalMute());
        List<Map<String, Object>> characters = new ArrayList<>();
        for (Accounts.Character c : a.characters()) {
            Map<String, Object> m = new LinkedHashMap<>();
            m.put("realm", c.realm());
            m.put("id", c.id());
            m.put("lastLogin", c.lastLogin());
            m.put("lastIp", c.lastIp());
            characters.add(m);
        }
        o.put("characters", characters);
        List<Map<String, Object>> former = new ArrayList<>();
        for (Accounts.FormerName f : a.formerNames()) {
            Map<String, Object> m = new LinkedHashMap<>();
            m.put("name", f.name());
            m.put("changeType", f.changeType());
            m.put("changedAt", f.changedAt());
            m.put("changedBy", f.changedBy());
            m.put("reason", f.reason());
            former.add(m);
        }
        o.put("formerNames", former);
        List<Map<String, Object>> imports = new ArrayList<>();
        for (Accounts.Import i : a.imports()) {
            Map<String, Object> m = new LinkedHashMap<>();
            m.put("id", i.id());
            m.put("sourceServer", i.sourceServer());
            m.put("sourceAccount", i.sourceAccount());
            m.put("sourceUsername", i.sourceUsername());
            m.put("realm", i.realm());
            imports.add(m);
        }
        o.put("imports", imports);
        return o;
    }

    private static Map<String, Object> imported(Accounts.Imported i) {
        ImportReport.Entry e = i.entry();
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("username", i.username());
        o.put("importId", e.importId());
        o.put("sourceServer", e.candidate().sourceServer());
        o.put("sourceAccount", e.candidate().sourceAccount());
        o.put("sourceUsername", e.candidate().username());
        o.put("realm", e.realm());
        o.put("identityId", e.identityId());
        o.put("characterId", e.characterId());
        o.put("warnings", e.warnings());
        return o;
    }
}
