package fastrsc.web;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.LoginHistoryReads;
import fastrsc.backbone.admin.StaffActor;
import fastrsc.backbone.admin.StaffReads;
import fastrsc.web.map.MapSettings;
import fastrsc.web.map.StaffAuth;
import jakarta.servlet.http.HttpServletRequest;
import java.util.LinkedHashMap;
import java.util.Map;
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
 * answers for it at the call.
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

    @GetMapping("/api/staff/search")
    ResponseEntity<StaffReads.Found> search(@RequestParam(required = false) @Nullable String q,
            @RequestParam(required = false) @Nullable String limit, HttpServletRequest request) {
        StaffActor a = actor(request);
        int n = number("limit", limit, 25);
        return ok(backend.call(op -> op.accounts().staffReads().search(a, q, n)));
    }

    /** A player by an account's name ({@code account}) or the user's id ({@code user}). */
    @GetMapping("/api/staff/players")
    ResponseEntity<StaffReads.Player> player(@RequestParam(required = false) @Nullable String account,
            @RequestParam(required = false) @Nullable String user, HttpServletRequest request) {
        StaffActor a = actor(request);
        Long id = user == null ? null : whole("user", user, 0);
        if ((id == null) == (account == null)) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "name the player by account or by user");
        }
        return ok(backend.call(op -> op.accounts().staffReads().player(a, account, id)));
    }

    @GetMapping("/api/staff/players/activity")
    ResponseEntity<Map<String, Object>> activity(@RequestParam(required = false) @Nullable String user,
            @RequestParam(required = false) @Nullable String cursor, @RequestParam(required = false) @Nullable String limit,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        long id = required("user", user);
        int n = number("limit", limit, PAGE);
        return ok(actions(backend.call(op -> op.accounts().staffReads().activity(a, id, cursor, n))));
    }

    @GetMapping("/api/staff/players/sessions")
    ResponseEntity<Map<String, Object>> sessions(@RequestParam(required = false) @Nullable String user,
            @RequestParam(required = false) @Nullable String cursor, @RequestParam(required = false) @Nullable String limit,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        long id = required("user", user);
        int n = Math.clamp(number("limit", limit, LoginHistoryReads.DEFAULT_LIMIT), 1, LoginHistoryReads.MAX_LIMIT);
        LoginHistoryReads.Page p;
        try {
            p = backend.call(op -> op.accounts().staffReads().userSessions(a, id, cursor, n));
        } catch (LoginHistoryReads.BadCursor e) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, e.getMessage());
        }
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("sessions", p.items());
        o.put("cursor", p.next());
        return ok(o);
    }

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
        return ok(actions(backend.call(op -> op.accounts().staffReads().actions(a, blank(issuer), blank(account), blank(action), fromMs,
                toMs, cursor, n))));
    }

    @GetMapping("/api/staff/accounts/{name}/characters/{realm}")
    ResponseEntity<StaffReads.StoredCharacter> character(@PathVariable String name, @PathVariable String realm,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        return ok(backend.call(op -> op.accounts().staffReads().character(a, name, realm)));
    }

    private static Map<String, Object> actions(StaffReads.Page<StaffReads.StaffRow> p) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("actions", p.rows());
        o.put("cursor", p.next());
        return o;
    }

    private static @Nullable String blank(@Nullable String s) {
        return s == null || s.isBlank() ? null : s.strip();
    }

    private static long required(String key, @Nullable String value) {
        if (value == null) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, key + " is required");
        }
        return whole(key, value, 0);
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
