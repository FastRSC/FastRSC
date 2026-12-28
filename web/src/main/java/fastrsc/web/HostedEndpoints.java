package fastrsc.web;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.HostedBots;
import fastrsc.backbone.admin.HostedRefused;
import fastrsc.backbone.admin.ScriptFiles;
import fastrsc.web.map.StaffAuth;
import jakarta.servlet.http.HttpServletRequest;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import org.jspecify.annotations.Nullable;
import org.springframework.http.HttpHeaders;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.PutMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

/**
 * The signed-in user's bot script files and hosted bots (docs/hosted-engine.md §12): the files the lab syncs ({@link
 * ScriptFiles}, each change naming the version it was made on), under {@code /api/me/scripts} with the website's
 * session and under {@code /api/launcher/scripts} with a launcher's or runner's session token, which the self-hosted bot
 * engine syncs its scripts folder through (docs/self-hosted-bots.md §6.2) while {@code site.launcher} is on; and their
 * characters' bots ({@link HostedBots}), each
 * assigned a script the website compiles from their files ({@link BotCompiler}) and started or stopped, and compiled
 * again as the files change ({@link HostedUpdates}). A user's writes of files are held to {@link #FILE_WRITES} a minute
 * and their assigns' compiles to {@link #COMPILES}, past which 429 {@code rate_limited}; nothing changes under View as.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
@RestController
class HostedEndpoints {

    /** A user's writes of their files a minute. */
    static final int FILE_WRITES = 240;
    /** A user's compiles a minute. */
    static final int COMPILES = 12;

    private final Backend backend;
    private final StaffAuth auth;
    private final Accounts.MapPolicy policy;
    private final fastrsc.web.map.MapSettings map;
    private final BotCompiler compiler;
    private final HostedMigrations migrations;
    private final HostedUpdates updates;
    private final PerUser writes = new PerUser(FILE_WRITES);
    private final PerUser compiles = new PerUser(COMPILES);
    /** {@code site.launcher}: the launcher's routes are served. */
    private final boolean launcher;

    /** The script files' routes asked with a launcher's or runner's session token. */
    private static final String LAUNCHER_SCRIPTS = "/api/launcher/scripts";

    HostedEndpoints(SiteSettings site, Backend backend, StaffAuth auth, Accounts.MapPolicy policy, fastrsc.web.map.MapSettings map) {
        this.launcher = site.launcher().enabled();
        this.backend = backend;
        this.auth = auth;
        this.policy = policy;
        this.map = map;
        this.compiler = new BotCompiler(site.hosted());
        this.updates = new HostedUpdates(backend, compiler, new HostedUpdates.Examples(HostedEndpoints.class.getClassLoader()));
        this.migrations = new HostedMigrations(backend, compiler, updates);
        boolean compiles = site.hosted().compiler() != null;
        if (compiles) {
            updates.start();
        }
        migrations.start(compiles);
    }

    HostedMigrations migrations() {
        return migrations;
    }

    HostedUpdates updates() {
        return updates;
    }

    // ---- script files ----

    /**
     * The user's files: {@code {"files": [{"path", "version", "bytes", "updatedMs", "api", "stuck"}], "bytes",
     * "fileMost", "userMost", "userFiles"}}, the bytes theirs together and the caps; each file's bot API version, and
     * why the last migration left it there.
     */
    @GetMapping({"/api/me/scripts", LAUNCHER_SCRIPTS})
    ResponseEntity<Map<String, Object>> files(HttpServletRequest request) {
        long user = reader(request);
        List<ScriptFiles.File> files = backend.call(op -> op.accounts().scripts().list(user));
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("files", files);
        o.put("bytes", files.stream().mapToLong(ScriptFiles.File::bytes).sum());
        o.put("fileMost", ScriptFiles.FILE_MOST);
        o.put("userMost", ScriptFiles.USER_MOST);
        o.put("userFiles", ScriptFiles.USER_FILES);
        return ok(o);
    }

    /**
     * One of the user's files whole: {@code {"path", "version", "text", "api", "stuck", "original", "originalApi"}}, its
     * version its ETag too, and its text before its last migration, if one changed it; 404 for none.
     */
    @GetMapping({"/api/me/scripts/file", LAUNCHER_SCRIPTS + "/file"})
    ResponseEntity<ScriptFiles.Text> file(@RequestParam String path, HttpServletRequest request) {
        long user = reader(request);
        ScriptFiles.Text t = backend.call(op -> op.accounts().scripts().read(user, path));
        return ResponseEntity.ok().header(HttpHeaders.CACHE_CONTROL, "no-store").eTag("\"" + t.version() + "\"").body(t);
    }

    public record Write(@Nullable String path, @Nullable String text, @Nullable Long base, @Nullable Integer api) {}

    /**
     * A file written: {@code {"path", "text", "base", "api"}}, {@code base} the version it was made on, 0 for a new
     * file, and {@code api} the bot API version it is written for, the current one unless given; answers the file as
     * {@code /api/me/scripts} lists it, its new version. 409 {@code stale} with the {@code version} it has for a base it
     * no longer has; 413 {@code too_big} past a cap. Each change of a file brings the user's bots compiled from it up to
     * date after the answer ({@link HostedUpdates#saved}).
     */
    @PutMapping({"/api/me/scripts/file", LAUNCHER_SCRIPTS + "/file"})
    ResponseEntity<ScriptFiles.File> write(@RequestBody Write body, HttpServletRequest request) {
        long user = filesWriter(request);
        writes.take(user);
        int api = body.api() == null ? HostedBots.API : body.api();
        ScriptFiles.File f =
                backend.call(op -> op.accounts().scripts().write(user, body.path(), body.text(), base(body.base()), api));
        updates.saved(user);
        return ok(f);
    }

    public record Rename(@Nullable String from, @Nullable String to, @Nullable Long base) {}

    /** A file renamed: {@code {"from", "to", "base"}}; answers it at its new path, its new version. 409 {@code stale} as a write's. */
    @PostMapping({"/api/me/scripts/rename", LAUNCHER_SCRIPTS + "/rename"})
    ResponseEntity<ScriptFiles.File> rename(@RequestBody Rename body, HttpServletRequest request) {
        long user = filesWriter(request);
        writes.take(user);
        ScriptFiles.File f =
                backend.call(op -> op.accounts().scripts().rename(user, body.from(), body.to(), base(body.base())));
        updates.saved(user);
        return ok(f);
    }

    public record Delete(@Nullable String path, @Nullable Long base) {}

    /** A file deleted: {@code {"path", "base"}}; 409 {@code stale} as a write's. */
    @PostMapping({"/api/me/scripts/delete", LAUNCHER_SCRIPTS + "/delete"})
    ResponseEntity<Map<String, Object>> delete(@RequestBody Delete body, HttpServletRequest request) {
        long user = filesWriter(request);
        writes.take(user);
        backend.call(op -> {
            op.accounts().scripts().delete(user, body.path(), base(body.base()));
            return null;
        });
        updates.saved(user);
        return ok(Map.of());
    }

    private static long base(@Nullable Long base) {
        if (base == null || base < 0) {
            throw new HostedRefused(400, HostedRefused.RULES, "base is the version the change was made on, 0 for a new file");
        }
        return base;
    }

    // ---- hosted bots ----

    /** The user's bots: {@code {"bots": [bot], "running"}}, each bot as {@link #bot} answers it, and how many run. */
    @GetMapping("/api/me/hosted")
    ResponseEntity<Map<String, Object>> bots(HttpServletRequest request) {
        Accounts.MapSession s = session(request);
        long running = backend.call(op -> op.accounts().hosted().running(s.userId()));
        List<HostedBots.Bot> bots = backend.call(op -> op.accounts().hosted().list(s.userId()));
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("bots", bots);
        o.put("running", running);
        return ok(o);
    }

    /**
     * One of the user's bots: {@code {"realm", "character", "world", "entry", "files": {path: version}, "program",
     * "running", "generation", "state", "reason", "stateMs", "api", "updateError", "lastStatus"}}; 404 for none.
     */
    @GetMapping("/api/me/hosted/{realm}/{name}")
    ResponseEntity<HostedBots.Bot> bot(@PathVariable String realm, @PathVariable String name, HttpServletRequest request) {
        Accounts.MapSession s = session(request);
        return ok(backend.call(op -> op.accounts().hosted().get(s.userId(), realm, name)));
    }

    public record Assign(@Nullable String entry, @Nullable Integer world) {}

    /** The lab's examples' folder: a script there is a shipped one, which the user's files never hold. */
    static final String EXAMPLES = HostedUpdates.EXAMPLES;

    /**
     * The user's character {@code name} of {@code realm} assigned the script of their file {@code entry}, compiled from
     * their files as they stand, each of an earlier bot API migrated first, to run on world {@code world}: {@code
     * {"entry", "world"}}; answers the bot. An entry in the lab's examples' folder ({@link #EXAMPLES}) is a shipped
     * script, compiled as this build ships it beside the user's files. 422 {@code compile} with its {@code errors}, each
     * {@code {"file", "at", "end", "message"}}, for a script that does not compile or a file a migration cannot rewrite;
     * 503 {@code compiler_unavailable} while none can be run.
     */
    @PutMapping("/api/me/hosted/{realm}/{name}")
    ResponseEntity<HostedBots.Bot> assign(@PathVariable String realm, @PathVariable String name, @RequestBody Assign body,
            HttpServletRequest request) {
        Accounts.MapSession s = writer(request);
        if (body.entry() == null || body.world() == null) {
            throw new HostedRefused(400, HostedRefused.RULES, "an assign is {\"entry\", \"world\"}");
        }
        if (!ScriptFiles.valid(body.entry())) {
            throw new HostedRefused(400, HostedRefused.RULES, "not a file's path: " + body.entry());
        }
        boolean example = body.entry().startsWith(EXAMPLES);
        String shipped = example ? updates.examples().text(body.entry()) : null;
        if (example && shipped == null) {
            throw new HostedRefused(404, HostedRefused.NOT_FOUND, "no example " + body.entry());
        }
        backend.call(op -> {
            op.accounts().hosted().check(s.userId(), realm, name, body.world());
            return null;
        });
        compiles.take(s.userId());
        Map<String, ScriptFiles.Text> all = new LinkedHashMap<>(backend.call(op -> op.accounts().scripts().all(s.userId())));
        all.keySet().removeIf(p -> p.startsWith(EXAMPLES));
        if (shipped != null) {
            all.put(body.entry(), new ScriptFiles.Text(body.entry(), 0, shipped, HostedBots.API, "", null, null));
        }
        if (!all.containsKey(body.entry())) {
            throw new HostedRefused(404, HostedRefused.NOT_FOUND, "no file " + body.entry() + " of yours");
        }
        Map<String, String> texts = new LinkedHashMap<>();
        Map<String, Integer> api = new LinkedHashMap<>();
        all.forEach((p, t) -> {
            texts.put(p, t.text());
            api.put(p, t.api());
        });
        BotCompiler.Compiled c = compiler.compile(s.userId(), texts, api, body.entry());
        Map<String, Long> versions = new LinkedHashMap<>();
        Map<String, String> sources = new LinkedHashMap<>();
        for (String f : c.files()) {
            ScriptFiles.Text t = all.get(f);
            if (t != null) {
                versions.put(f, t.version());
                sources.put(f, c.migrated().getOrDefault(f, t.text()));
            }
        }
        HostedBots.Compiled compiled = new HostedBots.Compiled(c.ir(), sha256(c.ir()), c.interests(), versions, sources);
        String address = map.clientAddress().recorded(request);
        return ok(backend.call(op -> op.accounts().hosted().assign(s.userId(), realm, name, body.world(), body.entry(), compiled,
                address)));
    }

    /**
     * The bot started; 409 {@code online_limit} where the user has their online limit's other characters in the realm,
     * logged in however they logged in or their bots wanted running, as the world's login counts them. Answers the bot.
     */
    @PostMapping("/api/me/hosted/{realm}/{name}/start")
    ResponseEntity<HostedBots.Bot> start(@PathVariable String realm, @PathVariable String name, HttpServletRequest request) {
        Accounts.MapSession s = writer(request);
        String address = map.clientAddress().recorded(request);
        return ok(backend.call(op -> op.accounts().hosted().start(s.userId(), realm, name, address)));
    }

    /** The bot stopped: it logs out by the normal rules. Answers the bot. */
    @PostMapping("/api/me/hosted/{realm}/{name}/stop")
    ResponseEntity<HostedBots.Bot> stop(@PathVariable String realm, @PathVariable String name, HttpServletRequest request) {
        Accounts.MapSession s = writer(request);
        return ok(backend.call(op -> op.accounts().hosted().stop(s.userId(), realm, name)));
    }

    /** The bot gone, stopped first where it runs. */
    @PostMapping("/api/me/hosted/{realm}/{name}/remove")
    ResponseEntity<Map<String, Object>> remove(@PathVariable String realm, @PathVariable String name, HttpServletRequest request) {
        Accounts.MapSession s = writer(request);
        backend.call(op -> {
            op.accounts().hosted().remove(s.userId(), realm, name);
            return null;
        });
        return ok(Map.of());
    }

    static byte[] sha256(String ir) {
        try {
            return MessageDigest.getInstance("SHA-256").digest(ir.getBytes(StandardCharsets.UTF_8));
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    /** A user's requests of one kind, held to so many a minute; at most {@link #USERS} users counted in a minute, the rest refused. */
    static final class PerUser {
        static final int USERS = 100_000;
        private final int most;
        private final Map<Long, int[]> counts = new ConcurrentHashMap<>();
        private volatile long minute;

        PerUser(int most) {
            this.most = most;
        }

        void take(long user) {
            long now = System.currentTimeMillis() / 60_000;
            if (now != minute) {
                synchronized (this) {
                    if (now != minute) {
                        counts.clear();
                        minute = now;
                    }
                }
            }
            int[] c = counts.size() < USERS ? counts.computeIfAbsent(user, k -> new int[1]) : counts.get(user);
            boolean over;
            if (c == null) {
                over = true;
            } else {
                synchronized (c) {
                    over = c[0] >= most;
                    if (!over) {
                        c[0]++;
                    }
                }
            }
            if (over) {
                throw new HostedRefused(429, "rate_limited", "too many requests: try again shortly");
            }
        }
    }

    private Accounts.MapSession writer(HttpServletRequest request) {
        return SiteEndpoints.notViewAs(session(request));
    }

    /**
     * The user a script files' read is of: the website session's, or under {@link #LAUNCHER_SCRIPTS} the launcher's or
     * runner's session token's.
     */
    private long reader(HttpServletRequest request) {
        return request.getRequestURI().startsWith(LAUNCHER_SCRIPTS) ? launcherUser(request) : session(request).userId();
    }

    /** The user a script files' change is of: as a read's, but never under View as. */
    private long filesWriter(HttpServletRequest request) {
        return request.getRequestURI().startsWith(LAUNCHER_SCRIPTS) ? launcherUser(request) : writer(request).userId();
    }

    /** The user of the request's launcher or runner session token; 404 while {@code site.launcher} is off. */
    private long launcherUser(HttpServletRequest request) {
        if (!launcher) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no launcher here");
        }
        return LauncherEndpoints.bearer(backend, map, request).user();
    }

    private Accounts.MapSession session(HttpServletRequest request) {
        String token = auth.token(request);
        if (token == null) {
            throw new SiteEndpoints.Unauthorized();
        }
        Accounts.MapSession s = backend.call(op -> op.accounts().mapResolve(token, policy));
        if (s == null) {
            throw new SiteEndpoints.Unauthorized();
        }
        return s;
    }

    private static <T> ResponseEntity<T> ok(T body) {
        return ResponseEntity.ok().header(HttpHeaders.CACHE_CONTROL, "no-store").body(body);
    }
}
