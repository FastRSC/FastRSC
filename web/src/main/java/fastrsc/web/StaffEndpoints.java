package fastrsc.web;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.LoginHistoryReads;
import fastrsc.backbone.admin.StaffActor;
import fastrsc.backbone.admin.StaffReads;
import fastrsc.web.map.CharacterLive;
import fastrsc.web.map.MapSettings;
import fastrsc.web.map.StaffAuth;
import fastrsc.web.map.WorldHub;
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
import org.springframework.web.servlet.mvc.method.annotation.SseEmitter;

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
    private final WorldHub hub;

    StaffEndpoints(Backend backend, StaffAuth auth, MapSettings map, Accounts.MapPolicy policy, WorldHub hub) {
        this.backend = backend;
        this.auth = auth;
        this.map = map;
        this.policy = policy;
        this.hub = hub;
    }

    /** A player by an account's name ({@code account}) or the user's handle ({@code user}). */
    @GetMapping("/api/staff/players")
    ResponseEntity<StaffReads.Player> player(@RequestParam(required = false) @Nullable String account,
            @RequestParam(required = false) @Nullable String user, HttpServletRequest request) {
        StaffActor a = actor(request);
        if ((user == null) == (account == null)) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "name the player by account or by user");
        }
        return ok(backend.call(op -> op.accounts().staffReads().player(a, account, user)));
    }

    @GetMapping("/api/staff/players/activity")
    ResponseEntity<Map<String, Object>> activity(@RequestParam(required = false) @Nullable String user,
            @RequestParam(required = false) @Nullable String sort,
            @RequestParam(required = false) @Nullable String desc, @RequestParam(required = false) @Nullable String cursor, @RequestParam(required = false) @Nullable String limit,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        String handle = required("user", user);
        String after = Cursors.open(cursor);
        int n = number("limit", limit, PAGE);
        Boolean way = way(desc);
        return ok(actions(backend.call(op -> op.accounts().staffReads().activity(a, handle, blank(sort), way, after, n))));
    }

    @GetMapping("/api/staff/players/sessions")
    ResponseEntity<Map<String, Object>> sessions(@RequestParam(required = false) @Nullable String user,
            @RequestParam(required = false) @Nullable String sort,
            @RequestParam(required = false) @Nullable String desc, @RequestParam(required = false) @Nullable String cursor, @RequestParam(required = false) @Nullable String limit,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        String handle = required("user", user);
        String before = Cursors.open(cursor);
        int n = Math.clamp(number("limit", limit, LoginHistoryReads.DEFAULT_LIMIT), 1, LoginHistoryReads.MAX_LIMIT);
        Boolean way = way(desc);
        LoginHistoryReads.Page p = backend.call(op -> op.accounts().staffReads().userSessions(a, handle, blank(sort), way, before, n));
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

    /**
     * The staff audit; below {@code audit_all} the caller's own rows alone. {@code action} repeated for a row of any of
     * them, each whole: a value is never split. Times are epoch ms, {@code to} not included.
     */
    @GetMapping("/api/staff/actions")
    ResponseEntity<Map<String, Object>> actions(@RequestParam(required = false) @Nullable String issuer,
            @RequestParam(required = false) @Nullable String account,
            @RequestParam(required = false) @Nullable String from, @RequestParam(required = false) @Nullable String to,
            @RequestParam(required = false) @Nullable String sort,
            @RequestParam(required = false) @Nullable String desc, @RequestParam(required = false) @Nullable String cursor, @RequestParam(required = false) @Nullable String limit,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        Long fromMs = from == null || from.isBlank() ? null : whole("from", from, 0);
        Long toMs = to == null || to.isBlank() ? null : whole("to", to, 0);
        int n = number("limit", limit, PAGE);
        String after = Cursors.open(cursor);
        Boolean way = way(desc);
        String[] named = request.getParameterValues("action");
        List<String> actions = named == null ? List.of() : List.of(named);
        return ok(actions(backend.call(op -> op.accounts().staffReads().actions(a, blank(issuer), blank(account), actions, fromMs,
                toMs, blank(sort), way, after, n))));
    }

    /** The actions the audit holds, each once, in order, for its filter; below {@code audit_all} those of the caller's own rows. */
    @GetMapping("/api/staff/actions/kinds")
    ResponseEntity<Map<String, Object>> actionKinds(HttpServletRequest request) {
        StaffActor a = actor(request);
        return ok(Map.of("actions", backend.call(op -> op.accounts().staffReads().actionKinds(a))));
    }

    /**
     * Every character of a realm, newest made first; {@code q} the start of an account's name or a former name, or for
     * those who see addresses an address; {@code online} true for those online now alone.
     */
    @GetMapping("/api/staff/characters")
    ResponseEntity<Map<String, Object>> characters(@RequestParam(required = false) @Nullable String realm,
            @RequestParam(required = false) @Nullable String q, @RequestParam(required = false) @Nullable String online,
            @RequestParam(required = false) @Nullable String sort,
            @RequestParam(required = false) @Nullable String desc, @RequestParam(required = false) @Nullable String cursor,
            @RequestParam(required = false) @Nullable String limit, HttpServletRequest request) {
        StaffActor a = actor(request);
        String after = Cursors.open(cursor);
        int n = number("limit", limit, PAGE);
        boolean now = Boolean.TRUE.equals(flag("online", online));
        Boolean way = way(desc);
        return ok(page("characters", backend.call(op -> op.accounts().staffReads().characters(a, realm, blank(q), now, blank(sort), way, after,
                n))));
    }

    /** Every user's provider logins, newest linked first; {@code q} the start of a login's username or display name, or its user's label. */
    @GetMapping("/api/staff/logins")
    ResponseEntity<Map<String, Object>> logins(@RequestParam(required = false) @Nullable String q,
            @RequestParam(required = false) @Nullable String sort,
            @RequestParam(required = false) @Nullable String desc, @RequestParam(required = false) @Nullable String cursor, @RequestParam(required = false) @Nullable String limit,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        String after = Cursors.open(cursor);
        int n = number("limit", limit, PAGE);
        Boolean way = way(desc);
        return ok(page("logins", backend.call(op -> op.accounts().staffReads().userLogins(a, blank(q), blank(sort), way, after, n))));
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

    /**
     * A character's page by its realm and its account's name: who it is, and for those who read characters what its last
     * save stored and the look that save shows ({@code look}, the world feed's appearance token; null where the realm's
     * game data is not here).
     */
    @GetMapping("/api/staff/characters/{realm}/{name}")
    ResponseEntity<Map<String, Object>> characterPage(@PathVariable String realm, @PathVariable String name, HttpServletRequest request) {
        StaffActor a = actor(request);
        record Read(StaffReads.CharacterPage page, @Nullable String look) {}
        Read r = backend.call(op -> {
            StaffReads.CharacterPage page = op.accounts().staffReads().characterPage(a, name, realm);
            return new Read(page, page.state() == null ? null : op.look(realm, page.state()));
        });
        StaffReads.CharacterPage p = r.page();
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("identity", p.identity());
        o.put("state", p.state());
        o.put("look", r.look());
        if (p.state() != null) {
            List<Map<String, Object>> quests = new ArrayList<>();
            for (fastrsc.world.quests.Quest q : fastrsc.world.quests.QuestList.plugins()) {
                quests.add(Map.of("quest", q.id(), "name", q.name(), "members", q.members(), "questPoints", q.questPoints()));
            }
            o.put("questList", quests);
        }
        return ok(o);
    }

    /** The staff rows about the character's account, staff reads left out, newest first until another order is asked for. */
    @GetMapping("/api/staff/characters/{realm}/{name}/staff")
    ResponseEntity<Map<String, Object>> characterStaff(@PathVariable String realm, @PathVariable String name,
            @RequestParam(required = false) @Nullable String sort, @RequestParam(required = false) @Nullable String desc,
            @RequestParam(required = false) @Nullable String cursor, @RequestParam(required = false) @Nullable String limit,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        String after = Cursors.open(cursor);
        int n = number("limit", limit, PAGE);
        Boolean way = way(desc);
        return ok(actions(backend.call(op -> op.accounts().staffReads().history(a, name, blank(sort), way, after, n))));
    }

    /** The character's game sessions, newest first until another order is asked for. */
    @GetMapping("/api/staff/characters/{realm}/{name}/sessions")
    ResponseEntity<Map<String, Object>> characterSessions(@PathVariable String realm, @PathVariable String name,
            @RequestParam(required = false) @Nullable String sort, @RequestParam(required = false) @Nullable String desc,
            @RequestParam(required = false) @Nullable String cursor, @RequestParam(required = false) @Nullable String limit,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        String before = Cursors.open(cursor);
        int n = Math.clamp(number("limit", limit, LoginHistoryReads.DEFAULT_LIMIT), 1, LoginHistoryReads.MAX_LIMIT);
        Boolean way = way(desc);
        LoginHistoryReads.Page p = backend.call(op -> op.accounts().staffReads().characterSessions(a, name, realm, blank(sort), way, before,
                n));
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

    /** The items the character gave to or took from other characters, newest first until another order is asked for. */
    @GetMapping("/api/staff/characters/{realm}/{name}/handovers")
    ResponseEntity<Map<String, Object>> characterHandovers(@PathVariable String realm, @PathVariable String name,
            @RequestParam(required = false) @Nullable String sort, @RequestParam(required = false) @Nullable String desc,
            @RequestParam(required = false) @Nullable String cursor, @RequestParam(required = false) @Nullable String limit,
            HttpServletRequest request) {
        StaffActor a = actor(request);
        String after = Cursors.open(cursor);
        int n = number("limit", limit, PAGE);
        Boolean way = way(desc);
        return ok(page("handovers", backend.call(op -> op.accounts().staffReads().handovers(a, name, realm, blank(sort), way, after, n))));
    }

    /**
     * The game log's lines the character is party to, newest first, of the kinds named ({@code kinds}, comma-separated;
     * all the caller may read when none are).
     */
    @GetMapping("/api/staff/characters/{realm}/{name}/log")
    ResponseEntity<Map<String, Object>> characterLog(@PathVariable String realm, @PathVariable String name,
            @RequestParam(required = false) @Nullable String kinds, @RequestParam(required = false) @Nullable String cursor,
            @RequestParam(required = false) @Nullable String limit, HttpServletRequest request) {
        StaffActor a = actor(request);
        String after = Cursors.open(cursor);
        int n = number("limit", limit, 50);
        Set<String> asked = new java.util.LinkedHashSet<>();
        if (kinds != null) {
            for (String k : kinds.split(",")) {
                if (!k.isBlank()) {
                    asked.add(k.strip());
                }
            }
        }
        long nowWs = System.currentTimeMillis() / 1000;
        StaffReads.Page<StaffReads.LogLine> p = backend.call(op -> op.accounts().staffReads().characterLog(a, name, realm, asked, after, n, nowWs));
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("lines", p.rows().stream().map(StaffEndpoints::line).toList());
        o.put("cursor", Cursors.seal(p.next()));
        return ok(o);
    }

    /**
     * A game log line as the pages see it: when (epoch ms), where, its kind, its two characters by their accounts' names,
     * its message, its detail with no character's id, and a trade's items each way.
     */
    static Map<String, Object> line(StaffReads.LogLine l) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("atMs", l.atWs() * 1000);
        o.put("world", l.world());
        o.put("kind", l.kind());
        o.put("actor", l.actorName());
        o.put("target", l.targetName());
        o.put("message", l.message());
        Map<String, Object> detail = l.detail() == null ? null : new LinkedHashMap<>(l.detail());
        if (detail != null) {
            detail.keySet().removeAll(LOG_IDS);
        }
        o.put("detail", detail);
        o.put("actorItems", items(l.actorItems()));
        o.put("targetItems", items(l.targetItems()));
        return o;
    }

    private static @Nullable List<Map<String, Object>> items(@Nullable List<StaffReads.TradeItem> items) {
        return items == null ? null : items.stream().map(i -> Map.<String, Object>of("item", i.id(), "amount", i.amount())).toList();
    }

    /** A log line's detail keys that hold a character's id: the line names its characters already. */
    private static final Set<String> LOG_IDS = Set.of("playerID");

    /**
     * The character as the world it is online on shows it, live, as server-sent events: {@code live}, what its world's
     * feed shows of it ({@link CharacterLive#now}) each time that changes, {@code unseen} while the feed does not show
     * it, and {@code offline} alone when it is online nowhere; the stream ends when it has gone from its world's feed, or
     * after {@link #LIVE_FOR}, and the page asks again.
     */
    @GetMapping("/api/staff/characters/{realm}/{name}/live")
    SseEmitter characterLive(@PathVariable String realm, @PathVariable String name, HttpServletRequest request) {
        StaffActor a = actor(request);
        StaffReads.Online online = backend.call(op -> op.accounts().staffReads().characterOnline(a, name, realm));
        SseEmitter out = new SseEmitter(LIVE_FOR.toMillis() + 5_000);
        if (online == null) {
            try {
                out.send(SseEmitter.event().name("offline").data("{}"));
            } catch (java.io.IOException e) {
                // the page left
            }
            out.complete();
            return out;
        }
        CharacterLive live = new CharacterLive(hub, online.world(), name, a.group());
        java.util.concurrent.atomic.AtomicBoolean open = new java.util.concurrent.atomic.AtomicBoolean(true);
        out.onCompletion(() -> open.set(false));
        out.onTimeout(() -> open.set(false));
        out.onError(e -> open.set(false));
        Thread.ofVirtual().name("staff-live-" + online.world()).start(() -> {
            long until = System.nanoTime() + LIVE_FOR.toNanos();
            Object last = new Object();
            int unseen = 0;
            try (live) {
                while (open.get() && System.nanoTime() < until) {
                    Map<String, Object> now = live.now();
                    unseen = now == null ? unseen + 1 : 0;
                    if (!java.util.Objects.equals(now, last)) {
                        out.send(now == null ? SseEmitter.event().name("unseen").data("{}")
                                : SseEmitter.event().name("live").data(now, org.springframework.http.MediaType.APPLICATION_JSON));
                        last = now;
                    }
                    if (unseen > LIVE_UNSEEN) {
                        // Gone from its world's feed (logged out, hopped, or not shown to this reader): the page stops asking.
                        out.send(SseEmitter.event().name("gone").data("{}"));
                        break;
                    }
                    live.await();
                }
                out.complete();
            } catch (java.io.IOException | IllegalStateException e) {
                out.completeWithError(e);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                out.complete();
            }
        });
        return out;
    }

    /** How long one live stream lasts; the page opens another, with a staff row of its own. */
    static final java.time.Duration LIVE_FOR = java.time.Duration.ofMinutes(30);

    /** How many looks in a row may find the character not in its world's feed before the stream ends: some ten seconds. */
    private static final int LIVE_UNSEEN = 10;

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

    /** A list's way, {@code desc}: true for the other way round from the lowest first, false not; null for its column's first way. */
    private static @Nullable Boolean way(@Nullable String desc) {
        return flag("desc", desc);
    }

    /** A parameter that is true or false; null where it is absent. */
    private static @Nullable Boolean flag(String name, @Nullable String value) {
        if (value == null || value.isBlank()) {
            return null;
        }
        return switch (value.strip()) {
            case "true" -> Boolean.TRUE;
            case "false" -> Boolean.FALSE;
            default -> throw new Accounts.Refused(Accounts.Refusal.RULES, name + " is true or false");
        };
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
