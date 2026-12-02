package fastrsc.web;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.IpBans;
import fastrsc.backbone.admin.StaffActor;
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
import org.springframework.web.bind.annotation.PutMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RestController;

/**
 * The deployment's IP bans and IP mutes (docs/staff-pages.md §4), under {@code /api/staff/ips} behind {@link StaffGuard}:
 * those held read, and a host banned or muted, or lifted ({@link IpBans}), the {@code ip_sanctions} capability's (Super
 * Moderator unless the deployment's {@code staff_rules} move it). A change is posted to the staff Discord channel
 * ({@link StaffPosts}).
 */
@RestController
class IpSanctionEndpoints {

    private final Backend backend;
    private final StaffAuth auth;
    private final MapSettings map;
    private final Accounts.MapPolicy policy;
    private final StaffPosts posts;

    IpSanctionEndpoints(Backend backend, StaffAuth auth, MapSettings map, Accounts.MapPolicy policy, StaffPosts posts) {
        this.backend = backend;
        this.auth = auth;
        this.map = map;
        this.policy = policy;
        this.posts = posts;
    }

    @GetMapping("/api/staff/ips")
    ResponseEntity<IpBans.Lists> lists(HttpServletRequest request) {
        StaffActor a = actor(request);
        return ok(backend.call(op -> op.accounts().ipBans().lists(a)));
    }

    /** An IP address or an account's name; minutes, -1 for good and 0 to lift; a reason for the staff row. */
    public record IpBody(@Nullable String target, @Nullable Long minutes, @Nullable String reason) {}

    /** {@code kind} {@code ban} or {@code mute}: the host banned or muted, or lifted. */
    @PutMapping("/api/staff/ips/{kind}")
    ResponseEntity<Map<String, Object>> set(@PathVariable String kind, @RequestBody(required = false) @Nullable IpBody body,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        if (!kind.equals("ban") && !kind.equals("mute")) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "an IP sanction is a ban or a mute");
        }
        if (body == null || body.minutes() == null) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "minutes is -1 (for good), 0 (lifted) or more");
        }
        boolean mute = kind.equals("mute");
        long minutes = body.minutes() > fastrsc.backbone.admin.Users.FOR_GOOD_PAST ? -1 : body.minutes();
        String reason = body.reason() == null ? "" : body.reason().strip();
        IpBans.Sanctioned s = backend.call(op -> op.accounts().ipBans().set(a, mute, body.target(), minutes, reason));
        // Upstream's line to the staff member (SuperModerator.java:589-593, :670, :675), its doubled space gone; an address
        // found by an account's name, to one who may not see addresses, named as the account's last.
        String line = (s.shown() ? "IP " + s.host() : s.account() + "'s last address") + " has been "
                + (s.until() == 0 ? "un" + kind + (mute ? "d." : "ned.")
                        : (mute ? "muted " : "banned ") + (s.until() == -1 ? "permanently." : "for " + minutes + " minutes."));
        posts.changed(a, line + (reason.isEmpty() ? "" : " Reason: " + reason));
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("host", s.shown() ? s.host() : null);
        o.put("until", s.until());
        o.put("account", s.account());
        o.put("message", line);
        return ok(o);
    }

    private StaffActor actor(HttpServletRequest request) {
        return StaffSessions.actor(backend, auth, map, policy, request);
    }

    private static <T> ResponseEntity<T> ok(T body) {
        return ResponseEntity.ok().header(HttpHeaders.CACHE_CONTROL, "no-store").body(body);
    }
}
