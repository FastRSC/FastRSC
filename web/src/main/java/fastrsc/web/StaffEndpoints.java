package fastrsc.web;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.LoginHistoryReads;
import fastrsc.backbone.admin.StaffActor;
import fastrsc.backbone.admin.StaffReads;
import fastrsc.web.map.MapSettings;
import fastrsc.web.map.StaffAuth;
import jakarta.servlet.http.HttpServletRequest;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.jspecify.annotations.Nullable;
import org.springframework.http.HttpHeaders;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

/**
 * The staff pages' reads (docs/staff-pages.md, {@code staff-api.yaml}) under {@code /api/staff} behind {@link
 * StaffGuard}: each the admin module's {@link StaffReads}, which refuses it below its capability, hides what the
 * staff member's group may not see, and writes its staff row. The staff member is the session's user as the database
 * answers for it at the call. A user is named by its handle, an account by its name; no answer carries a row's id, and
 * a page's cursor is sealed ({@link Cursors}).
 */
@RestController
class StaffEndpoints {

    private static final int PAGE = 100;

    private final Backend backend;
    private final StaffAuth auth;
    private final MapSettings map;
    private final Accounts.MapPolicy policy;

    StaffEndpoints(Backend backend, StaffAuth auth, MapSettings map, Accounts.MapPolicy policy) {
        this.backend = backend;
        this.auth = auth;
        this.map = map;
        this.policy = policy;
    }

    /** A player by an account's name ({@code account}) or the user's handle ({@code user}). */
    @GetMapping("/api/staff/players")
    ResponseEntity<StaffReads.Player> player(@RequestParam(required = false) @Nullable String account,
            @RequestParam(required = false) @Nullable String user, HttpServletRequest request) {
        StaffActor a = actor(request);
        if ((user == null) == (account == null)) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "name the player by account or by user");
        }
        return ok(backend.call(op -> op.accounts().staffReads().player(a, account, user == null ? null : op.accounts().users().userOf(user))));
    }

    @GetMapping("/api/staff/players/activity")
    ResponseEntity<Map<String, Object>> activity(@RequestParam(required = false) @Nullable String user,
            @RequestParam(required = false) @Nullable String cursor, @RequestParam(required = false) @Nullable String limit,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        String handle = required("user", user);
        String after = Cursors.open(cursor);
        int n = number("limit", limit, PAGE);
        return ok(actions(backend.call(op -> op.accounts().staffReads().activity(a, op.accounts().users().userOf(handle), after, n))));
    }

    @GetMapping("/api/staff/players/sessions")
    ResponseEntity<Map<String, Object>> sessions(@RequestParam(required = false) @Nullable String user,
            @RequestParam(required = false) @Nullable String cursor, @RequestParam(required = false) @Nullable String limit,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        String handle = required("user", user);
        String before = Cursors.open(cursor);
        int n = Math.clamp(number("limit", limit, LoginHistoryReads.DEFAULT_LIMIT), 1, LoginHistoryReads.MAX_LIMIT);
        LoginHistoryReads.Page p;
        try {
            p = backend.call(op -> op.accounts().staffReads().userSessions(a, op.accounts().users().userOf(handle), before, n));
        } catch (LoginHistoryReads.BadCursor e) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "not a cursor");
        }
        List<Map<String, Object>> sessions = new ArrayList<>();
        for (Map<String, Object> s : p.items()) {
            Map<String, Object> named = new LinkedHashMap<>(s);
            named.keySet().removeAll(SESSION_IDS);
            sessions.add(named);
        }
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("sessions", sessions);
        o.put("cursor", Cursors.seal(p.next()));
        return ok(o);
    }

    /** A login history item's ids: its own (its world instance's and its number there), its account's, character's and user's. */
    private static final Set<String> SESSION_IDS = Set.of("id", "accountId", "characterId", "userId");

    /** The staff audit; below {@code audit_all} the caller's own rows alone. Times are epoch ms, {@code to} not included. */
    @GetMapping("/api/staff/actions")
    ResponseEntity<Map<String, Object>> actions(@RequestParam(required = false) @Nullable String issuer,
            @RequestParam(required = false) @Nullable String account, @RequestParam(required = false) @Nullable String action,
            @RequestParam(required = false) @Nullable String from, @RequestParam(required = false) @Nullable String to,
            @RequestParam(required = false) @Nullable String cursor, @RequestParam(required = false) @Nullable String limit,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        Long fromMs = from == null || from.isBlank() ? null : whole("from", from, 0);
        Long toMs = to == null || to.isBlank() ? null : whole("to", to, 0);
        int n = number("limit", limit, PAGE);
        String after = Cursors.open(cursor);
        return ok(actions(backend.call(op -> op.accounts().staffReads().actions(a, blank(issuer), blank(account), blank(action), fromMs,
                toMs, after, n))));
    }

    /**
     * Every character of a realm, newest made first; {@code q} the start of an account's name or a former name, or for
     * those who see addresses an address.
     */
    @GetMapping("/api/staff/characters")
    ResponseEntity<Map<String, Object>> characters(@RequestParam(required = false) @Nullable String realm,
            @RequestParam(required = false) @Nullable String q, @RequestParam(required = false) @Nullable String cursor,
            @RequestParam(required = false) @Nullable String limit, HttpServletRequest request) {
        StaffActor a = actor(request);
        String after = Cursors.open(cursor);
        int n = number("limit", limit, PAGE);
        return ok(page("characters", backend.call(op -> op.accounts().staffReads().characters(a, realm, blank(q), after, n))));
    }

    /** Every user's provider logins, newest linked first; {@code q} the start of a login's username or display name, or its user's label. */
    @GetMapping("/api/staff/logins")
    ResponseEntity<Map<String, Object>> logins(@RequestParam(required = false) @Nullable String q,
            @RequestParam(required = false) @Nullable String cursor, @RequestParam(required = false) @Nullable String limit,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        String after = Cursors.open(cursor);
        int n = number("limit", limit, PAGE);
        return ok(page("logins", backend.call(op -> op.accounts().staffReads().userLogins(a, blank(q), after, n))));
    }

    private static Map<String, Object> page(String key, StaffReads.Page<?> p) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put(key, p.rows());
        o.put("cursor", Cursors.seal(p.next()));
        return o;
    }

    @GetMapping("/api/staff/accounts/{name}/characters/{realm}")
    ResponseEntity<StaffReads.StoredCharacter> character(@PathVariable String name, @PathVariable String realm,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        return ok(backend.call(op -> op.accounts().staffReads().character(a, name, realm)));
    }

    private static Map<String, Object> actions(StaffReads.Page<StaffReads.StaffRow> p) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("actions", p.rows().stream().map(StaffEndpoints::row).toList());
        o.put("cursor", Cursors.seal(p.next()));
        return o;
    }

    /**
     * A staff row as the pages see it: when, where, the account by its name, its version, the issuer by name, the action
     * and its detail, and the user it is about and the issuer's user by their handles.
     */
    static Map<String, Object> row(StaffReads.StaffRow r) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("atMs", r.atMs());
        o.put("world", r.world());
        o.put("account", r.account());
        o.put("version", r.version());
        o.put("issuer", r.issuer());
        o.put("action", r.action());
        o.put("detail", r.detail());
        o.put("user", r.user());
        o.put("issuerUser", r.issuerUser());
        return o;
    }

    private static @Nullable String blank(@Nullable String s) {
        return s == null || s.isBlank() ? null : s.strip();
    }

    private static String required(String key, @Nullable String value) {
        if (value == null || value.isBlank()) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, key + " is required");
        }
        return value.strip();
    }

    /** A whole number of the query; {@code otherwise} when absent. */
    private static int number(String key, @Nullable String value, int otherwise) {
        return Math.clamp(whole(key, value, otherwise), Integer.MIN_VALUE, Integer.MAX_VALUE);
    }

    private static long whole(String key, @Nullable String value, long otherwise) {
        if (value == null || value.isBlank()) {
            return otherwise;
        }
        try {
            return Long.parseLong(value.strip());
        } catch (NumberFormatException e) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, key + " is a whole number");
        }
    }

    private StaffActor actor(HttpServletRequest request) {
        return StaffSessions.actor(backend, auth, map, policy, request);
    }

    private static <T> ResponseEntity<T> ok(T body) {
        return ResponseEntity.ok().header(HttpHeaders.CACHE_CONTROL, "no-store").body(body);
    }
}
