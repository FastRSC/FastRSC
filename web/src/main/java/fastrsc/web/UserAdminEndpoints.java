package fastrsc.web;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.StaffActor;
import fastrsc.backbone.admin.Users;
import fastrsc.backbone.importer.ImportPolicy;
import fastrsc.server.staff.StaffRules.Capability;
import fastrsc.web.map.MapSettings;
import fastrsc.web.map.StaffAuth;
import jakarta.servlet.http.HttpServletRequest;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import org.jspecify.annotations.Nullable;
import org.springframework.http.HttpHeaders;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.DeleteMapping;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.PutMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

/**
 * Staff's user tools (docs/2026-11-27-users-and-accounts.md, The API), under {@code /api/staff/users} behind {@link StaffGuard}: a user found
 * by a provider's subject id, a login's name, an account's name or the user's handle; a user's page; a provider login linked
 * or unlinked; the online limit set. Each is the {@code users} capability's (Admin unless the
 * deployment's {@code staff_rules} move it; 403 {@code forbidden} below it), and each call is a staff row, lookups
 * included ({@link Users}). A user's rank is the {@code manage_ranks} capability's, a ban the {@code ban} capability's and
 * a mute the {@code mute} capability's, a kick the {@code kick} capability's, and the users related to a user by address
 * banned the {@code ban_related} capability's and muted the {@code mute} capability's, each posted to the staff Discord channel as a change ({@link StaffPosts}). The staff member is the session's user as the database answers for it at the call.
 * A user is named by its handle, in the path and in every answer.
 */
@RestController
class UserAdminEndpoints {

    private final Backend backend;
    private final StaffAuth auth;
    private final MapSettings map;
    private final Accounts.MapPolicy policy;
    private final StaffPosts posts;

    UserAdminEndpoints(Backend backend, StaffAuth auth, MapSettings map, Accounts.MapPolicy policy, StaffPosts posts) {
        this.backend = backend;
        this.auth = auth;
        this.map = map;
        this.policy = policy;
        this.posts = posts;
    }

    @GetMapping("/api/staff/users")
    ResponseEntity<Map<String, Object>> find(@RequestParam String by, @RequestParam String q, HttpServletRequest request) {
        Users.By how;
        try {
            how = Users.By.valueOf(by.toUpperCase(Locale.ROOT));
        } catch (IllegalArgumentException e) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "by is subject, login, account or handle");
        }
        StaffActor a = actor(request);
        List<Users.Found> found = backend.call(op -> op.accounts().users().find(a, how, q));
        return ok(Map.of("users", found.stream().map(UserAdminEndpoints::found).toList()));
    }

    /** A user found as staff see it: {@link Users.Found} without the database's ids. */
    private static Map<String, Object> found(Users.Found f) {
        Map<String, Object> o = new java.util.LinkedHashMap<>();
        o.put("handle", f.handle());
        o.put("label", f.label());
        o.put("rank", f.rank());
        o.put("groupName", f.groupName());
        o.put("logins", f.logins().stream().map(SiteEndpoints::ownLogin).toList());
        o.put("accounts", f.accounts());
        o.put("test", f.test());
        return o;
    }

    @GetMapping("/api/staff/users/{user}")
    ResponseEntity<Map<String, Object>> user(@PathVariable String user, HttpServletRequest request) {
        StaffActor a = actor(request);
        return ok(SiteEndpoints.ownUser(backend.call(op -> op.accounts().users().look(a, op.accounts().users().userOf(a, Capability.USERS, "user", user))), true));
    }

    public record LinkBody(@Nullable String provider, @Nullable String subject, @Nullable Boolean move) {}

    /** A provider's subject linked as the user's login of that provider: a recovery's new login. */
    @PostMapping("/api/staff/users/{user}/logins")
    ResponseEntity<Map<String, Object>> link(@PathVariable String user, @RequestBody(required = false) @Nullable LinkBody body,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        LinkBody b = body == null ? new LinkBody(null, null, null) : body;
        return ok(SiteEndpoints.ownUser(backend.call(op -> {
            long id = op.accounts().users().userOf(a, Capability.USERS, "link", user);
            op.accounts().users().link(a, id, b.provider(), b.subject(), Boolean.TRUE.equals(b.move()));
            return op.accounts().users().user(id);
        }), true));
    }

    /** The user's login of {@code provider} unlinked, and the sessions it started ended. */
    @PostMapping("/api/staff/users/{user}/logins/{provider}/unlink")
    ResponseEntity<Map<String, Object>> unlink(@PathVariable String user, @PathVariable String provider, HttpServletRequest request) {
        StaffActor a = actor(request);
        return ok(SiteEndpoints.ownUser(backend.call(op -> {
            long id = op.accounts().users().userOf(a, Capability.USERS, "unlink", user);
            op.accounts().users().unlink(a, id, provider);
            return op.accounts().users().user(id);
        }), true));
    }

    /** A group by its id (upstream's, {@code ImportPolicy.GROUPS}). */
    public record RankBody(@Nullable Integer rank) {}

    /** The user's rank, below the staff member's own and only for a user below it ({@link Users#setRank}). */
    @PutMapping("/api/staff/users/{user}/rank")
    ResponseEntity<Map<String, Object>> rank(@PathVariable String user, @RequestBody(required = false) @Nullable RankBody body,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        if (body == null || body.rank() == null) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "rank is a group's id");
        }
        Users.RankChange r = backend.call(op -> op.accounts().users().setRank(a, op.accounts().users().userOf(a, Capability.MANAGE_RANKS, "rank", user), body.rank()));
        String before = ImportPolicy.GROUPS.get(r.before());
        String after = ImportPolicy.GROUPS.get(r.after());
        // Upstream's staff log line of ::setgroup (Event.java:1054-1056).
        posts.changed(a, "has changed " + r.label() + "'s group to " + after + " from " + before);
        Map<String, Object> o = new java.util.LinkedHashMap<>();
        o.put("user", user);
        o.put("rank", r.after());
        o.put("groupName", after);
        o.put("before", r.before());
        return ok(o);
    }

    /** A ban's minutes, -1 for good and 0 to lift it, and a reason for the staff row. */
    public record BanBody(@Nullable Long minutes, @Nullable String reason) {}

    /** The user banned, or their ban lifted ({@link Users#ban}); every character of theirs online kicked. */
    @PutMapping("/api/staff/users/{user}/ban")
    ResponseEntity<Map<String, Object>> ban(@PathVariable String user, @RequestBody(required = false) @Nullable BanBody body,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        if (body == null || body.minutes() == null) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "minutes is -1 (for good), 0 (lifted) or more");
        }
        long minutes = body.minutes() > Users.FOR_GOOD_PAST ? -1 : body.minutes();
        String reason = body.reason() == null ? "" : body.reason().strip();
        Users.Sanctioned s = backend.call(op -> op.accounts().users().ban(a, op.accounts().users().userOf(a, Capability.BAN, "ban", user), minutes, reason));
        // Upstream's staff log line of ::ban and ::unban (GameDatabase.java:471-475), the player named once (U112), its
        // doubled space gone and the reason added.
        posts.changed(a, minutes == 0 ? s.label() + " was unbanned by " + a.name()
                : s.label() + " was banned by " + a.name() + (minutes == -1 ? " permanently." : " for " + minutes + " minutes.")
                        + reason(reason));
        return ok(sanctioned(user, s, "bannedUntil"));
    }

    /**
     * A mute's minutes, -1 for good and 0 to lift it; {@code global} for global chat alone ({@code ::gmute}); {@code shadow}
     * for a mute its player is not told of; a reason; {@code force} to overwrite a longer mute.
     */
    public record MuteBody(@Nullable Long minutes, @Nullable Boolean global, @Nullable Boolean shadow, @Nullable String reason,
            @Nullable Boolean force) {}

    /** The user muted, or their mute lifted ({@link Users#mute}); every character of theirs online told. */
    @PutMapping("/api/staff/users/{user}/mute")
    ResponseEntity<Map<String, Object>> mute(@PathVariable String user, @RequestBody(required = false) @Nullable MuteBody body,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        if (body == null || body.minutes() == null) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "minutes is -1 (for good), 0 (lifted) or more");
        }
        long minutes = body.minutes() > Users.FOR_GOOD_PAST ? -1 : body.minutes();
        boolean global = Boolean.TRUE.equals(body.global());
        String reason = body.reason() == null ? "" : body.reason().strip();
        Users.Sanctioned s = backend.call(op -> op.accounts().users().mute(a, op.accounts().users().userOf(a, Capability.MUTE, "mute", user), minutes, global,
                Boolean.TRUE.equals(body.shadow()),
                reason, Boolean.TRUE.equals(body.force())));
        // Upstream's staff log line of the mutes (PlayerModerator.java:349-360), its doubled spaces gone and a space before
        // the reason.
        String muteText = global ? "global chat " : "";
        posts.changed(a, minutes == 0 ? s.label() + " had their " + muteText + "mute lifted."
                : s.label() + " was given a " + (minutes == -1 ? "permanent " : minutes + " minute ") + muteText + "mute." + reason(reason));
        return ok(sanctioned(user, s, global ? "globalMute" : "muteExpires"));
    }

    /**
     * A related ban's or mute's minutes, -1 for good and 0 to lift; a mute's {@code shadow} and {@code force}; a reason;
     * {@code preview} for who it would change, nothing written, or else {@code users}, the handles that preview answered,
     * which alone it may change.
     */
    public record RelatedBody(@Nullable Long minutes, @Nullable Boolean shadow, @Nullable String reason, @Nullable Boolean force,
            @Nullable Boolean preview, @Nullable List<String> users) {

        /** The users a preview named, or null. */
        @Nullable List<String> previewed() {
            return users;
        }
    }

    /** Every user related to the user by address banned, or their bans lifted ({@link Users#banRelated}). */
    @PutMapping("/api/staff/users/{user}/ban-related")
    ResponseEntity<Map<String, Object>> banRelated(@PathVariable String user, @RequestBody(required = false) @Nullable RelatedBody body,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        if (body == null || body.minutes() == null) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "minutes is -1 (for good), 0 (lifted) or more");
        }
        long minutes = body.minutes() > Users.FOR_GOOD_PAST ? -1 : body.minutes();
        String reason = body.reason() == null ? "" : body.reason().strip();
        boolean preview = Boolean.TRUE.equals(body.preview());
        Users.Related r = backend.call(op -> op.accounts().users().banRelated(a, op.accounts().users().userOf(a, Capability.BAN_RELATED, "ban_related", user), minutes, reason, preview,
                body.previewed()));
        String action = minutes == 0 ? "unbanned" : "banned";
        String duration = duration(minutes);
        if (!r.webclientOnly() && !preview) {
            // Upstream's staff log line of ::banall (SuperModerator.java:424-427), users for accounts, and the reason after it.
            posts.changed(a, action + " " + r.affected().size() + " user(s) related to " + r.label() + duration + list(r, action, reason));
        }
        return ok(related(user, r, action, duration, preview));
    }

    /** Every user related to the user by address muted, or their mutes lifted ({@link Users#muteRelated}). */
    @PutMapping("/api/staff/users/{user}/mute-related")
    ResponseEntity<Map<String, Object>> muteRelated(@PathVariable String user, @RequestBody(required = false) @Nullable RelatedBody body,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        if (body == null || body.minutes() == null) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "minutes is -1 (for good), 0 (lifted) or more");
        }
        long minutes = body.minutes() > Users.FOR_GOOD_PAST ? -1 : body.minutes();
        String reason = body.reason() == null ? "" : body.reason().strip();
        boolean preview = Boolean.TRUE.equals(body.preview());
        Users.Related r = backend.call(op -> op.accounts().users().muteRelated(a, op.accounts().users().userOf(a, Capability.MUTE, "mute_related", user), minutes,
                Boolean.TRUE.equals(body.shadow()), reason,
                Boolean.TRUE.equals(body.force()), preview, body.previewed()));
        String action = minutes == 0 ? "unmuted" : "muted";
        if (!preview && r.webclientOnly()) {
            // The user named muted alone, as ::mute's line says it (PlayerModerator.java:349-360).
            posts.changed(a, minutes == 0 ? r.label() + " had their mute lifted."
                    : r.label() + " was given a " + (minutes == -1 ? "permanent " : minutes + " minute ") + "mute." + reason(reason));
        } else if (!preview) {
            // Upstream's staff log line of ::muteall (PlayerModerator.java:669-673), users for accounts, with the length as
            // ::banall's has it and the reason after it.
            posts.changed(a, action + " " + r.affected().size() + " user(s) related to " + r.label() + duration(minutes)
                    + list(r, action, reason));
        }
        return ok(related(user, r, action, minutes == 0 ? "." : duration(minutes), preview));
    }

    private static String duration(long minutes) {
        return minutes == -1 ? " permanently." : minutes == 0 ? "." : " for " + minutes + " minutes.";
    }

    private static String list(Users.Related r, String action, String reason) {
        return (r.affected().isEmpty() ? "" : " Affected: " + String.join(", ", r.affected()))
                + (r.skipped().isEmpty() ? "" : " | Skipped already " + action + ": " + String.join(", ", r.skipped()))
                + (r.staff().isEmpty() ? "" : " | Skipped staff: " + String.join(", ", r.staff()))
                + (r.longer().isEmpty() ? "" : " | Skipped held longer: " + String.join(", ", r.longer()))
                + (reason.isEmpty() ? "" : " | Reason: " + reason);
    }

    /**
     * The answer, with upstream's line to the staff member (SuperModerator.java:366, :413-415; PlayerModerator.java:649-651),
     * a preview's saying what would be; the user named by {@code user}, its handle.
     */
    private static Map<String, Object> related(String user, Users.Related r, String action, String duration, boolean preview) {
        Map<String, Object> o = new java.util.LinkedHashMap<>();
        o.put("user", user);
        o.put("affected", r.affected());
        o.put("skipped", r.skipped());
        o.put("staff", r.staff());
        o.put("longer", r.longer());
        o.put("gone", r.gone());
        o.put("unpreviewed", r.unpreviewed());
        o.put("users", r.users());
        o.put("preview", preview);
        o.put("message", r.webclientOnly() ? r.label() + " was a webclient-only player."
                : r.affected().size() + " user(s) related to " + r.label() + (preview ? " will be " : " have been ") + action + duration
                        + (r.skipped().isEmpty() ? "" : " (" + r.skipped().size() + " skipped)")
                        + (r.staff().isEmpty() ? "" : " (" + r.staff().size() + " staff skipped)")
                        + (r.longer().isEmpty() ? "" : " (" + r.longer().size() + " held longer skipped)")
                        + (r.gone().isEmpty() ? "" : " (" + r.gone().size() + " no longer related)")
                        + (r.unpreviewed().isEmpty() ? "" : " (" + r.unpreviewed().size() + " not in the preview)"));
        return o;
    }

    /** Every character of the user's online kicked ({@link Users#kick}). */
    @PostMapping("/api/staff/users/{user}/kick")
    ResponseEntity<Map<String, Object>> kick(@PathVariable String user, HttpServletRequest request) {
        StaffActor a = actor(request);
        Users.Sanctioned s = backend.call(op -> op.accounts().users().kick(a, op.accounts().users().userOf(a, Capability.KICK, "kick", user)));
        // Upstream's staff log line of ::kick (Moderator.java:1052-1054).
        posts.changed(a, s.label() + " has been kicked by " + a.name());
        return ok(Map.of("user", user, "online", s.online()));
    }

    private static String reason(String reason) {
        return reason.isEmpty() ? "" : " Reason: " + reason;
    }

    private static Map<String, Object> sanctioned(String user, Users.Sanctioned s, String key) {
        Map<String, Object> o = new java.util.LinkedHashMap<>();
        o.put("user", user);
        o.put(key, s.until());
        o.put("online", s.online());
        return o;
    }

    /** How many characters the user may have logged in at once; {@code limit} null for the policy's default. */
    public record OnlineLimitBody(@Nullable Integer limit) {}

    @PutMapping("/api/staff/users/{user}/online-limit")
    ResponseEntity<Map<String, Object>> onlineLimit(@PathVariable String user, @RequestBody(required = false) @Nullable OnlineLimitBody body,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        return ok(SiteEndpoints.ownUser(backend.call(op -> {
            long id = op.accounts().users().userOf(a, Capability.USERS, "online_limit", user);
            op.accounts().users().setOnlineLimit(a, id, body == null ? null : body.limit());
            return op.accounts().users().user(id);
        }), true));
    }

    public record NewLogin(@Nullable String name) {}

    /**
     * A test login named {@code name} ({@link Users#createTest}): a user no sign-in method opens, used by View as alone; 201
     * with its handle.
     */
    @PostMapping("/api/staff/users")
    ResponseEntity<Map<String, Object>> create(@RequestBody(required = false) @Nullable NewLogin body, HttpServletRequest request) {
        StaffActor a = actor(request);
        String handle = backend.call(op -> op.accounts().users().createTest(a, body == null ? null : body.name()));
        return ResponseEntity.status(201).header(HttpHeaders.CACHE_CONTROL, "no-store").body(Map.of("user", handle));
    }

    /** A test login deleted ({@link Users#deleteTest}): refused while it owns an account. */
    @DeleteMapping("/api/staff/users/{user}")
    ResponseEntity<Map<String, Object>> delete(@PathVariable String user, HttpServletRequest request) {
        StaffActor a = actor(request);
        backend.call(op -> {
            op.accounts().users().deleteTest(a, op.accounts().users().userOf(a, Capability.USERS, "delete", user));
            return null;
        });
        return ok(Map.of("user", user, "deleted", true));
    }

    /**
     * A View as session of the user ({@link Accounts#viewAs}), for a tab of its own to send in {@link StaffAuth#HEADER}:
     * {@code {"token", "until"}}, when it ends (epoch ms). The token is in this answer alone.
     */
    @PostMapping("/api/staff/users/{user}/view-as")
    ResponseEntity<Map<String, Object>> viewAs(@PathVariable String user, HttpServletRequest request) {
        StaffActor a = actor(request);
        String agent = request.getHeader(HttpHeaders.USER_AGENT);
        Accounts.MapSession s = backend.call(op -> op.accounts().viewAs(a, op.accounts().users().userOf(a, Capability.VIEW_AS, "view_as", user),
                agent, policy));
        return ok(Map.of("token", s.token(), "until", s.expiresMs()));
    }

    private StaffActor actor(HttpServletRequest request) {
        return StaffSessions.actor(backend, auth, map, policy, request);
    }

    private static <T> ResponseEntity<T> ok(T body) {
        return ResponseEntity.ok().header(HttpHeaders.CACHE_CONTROL, "no-store").body(body);
    }
}
