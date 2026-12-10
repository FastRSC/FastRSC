package fastrsc.web;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.Users;
import fastrsc.server.staff.StaffRules;
import fastrsc.web.map.AuthEndpoints;
import fastrsc.web.map.MapSettings;
import fastrsc.web.map.SharedCache;
import fastrsc.web.map.StaffAuth;
import jakarta.servlet.http.HttpServletRequest;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.http.HttpHeaders;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

/**
 * The signed-in user's own routes (docs/2026-11-27-users-and-accounts.md, The API): who they are, their
 * accounts and characters, a name's availability, a new account, their website sessions and game
 * login history, a character of theirs in full, a login token to play one in the browser client, and signing out
 * everywhere; and, for anyone, each realm's hiscores
 * and how many played it lately. Each reads the session from the cookie and asks the database for it at
 * once, so a session revoked a moment ago is no session here: 401 {@code unauthorized} without one, 503 {@code
 * database_unavailable} while the database cannot be reached. A refusal is 400 {@code rules}, 403 {@code forbidden},
 * 404 {@code not_found} or 409 {@code taken}, with why ({@link StaffErrors}). Writes are JSON from the site's own pages
 * ({@code WriteGuard}); every answer is {@code no-store}.
 */
@RestController
class SiteEndpoints {

    private static final Logger LOG = LoggerFactory.getLogger(SiteEndpoints.class);

    private final SiteSettings site;
    private final Backend backend;
    private final StaffAuth auth;
    private final AuthEndpoints cookies;
    private final MapSettings map;
    private final Accounts.MapPolicy policy;
    private final fastrsc.web.map.WorldsEndpoint worlds;
    /** The login tokens minted, counted by user. */
    private final RateLimit tokens;

    SiteEndpoints(SiteSettings site, Backend backend, StaffAuth auth, AuthEndpoints cookies, MapSettings map, Accounts.MapPolicy policy,
            fastrsc.web.map.WorldsEndpoint worlds) {
        this.worlds = worlds;
        this.site = site;
        this.backend = backend;
        this.auth = auth;
        this.cookies = cookies;
        this.map = map;
        this.policy = policy;
        int perMinute = site.playTokens().perMinute();
        this.tokens = new RateLimit(map.clientAddress(), System::currentTimeMillis, perMinute, perMinute);
    }

    /** A request with no live session. */
    static final class Unauthorized extends RuntimeException {
        Unauthorized() {
            super("no session: sign in first", null, false, false);
        }
    }

    /**
     * What every page knows from its start ({@link SiteBoot} puts it in the page): each provider's name and start, how
     * many characters a user may have logged in in each realm ({@code onlineLimit}, the sign-up policy's default), and each realm in the map's order with its card's {@code label} ({@code
     * site.realm.<key>.label}, null unset), where a click on it leads ({@code labelHref}, {@code
     * site.realm.<key>.label_href}, null unset) and its conf's facts: {@code tickMs} ({@code game_tick}), {@code skills} (how
     * many its characters have), {@code modes} (the iron man modes its characters may play: 1 Ironman, 2 Ultimate, 3
     * Hardcore), its experience rates, {@code authenticClients}: whether its worlds take the authentic clients
     * (the launcher offers rsc-c and APOS there alone), and {@code auctionHouse}: whether it has the auction house
     * ({@code spawn_auction_npcs}), whose listings the site shows.
     */
    @GetMapping("/api/site")
    ResponseEntity<Map<String, Object>> site() {
        return shared(siteFacts(), SITE_SHARED_S);
    }

    Map<String, Object> siteFacts() {
        List<Map<String, Object>> providers = new ArrayList<>();
        for (SiteSettings.Provider p : site.providers()) {
            providers.add(Map.of("id", p.id(), "name", p.name(), "start", "/api/auth/oauth/" + p.id() + "/start"));
        }
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("providers", providers);
        List<Map<String, Object>> realms = new ArrayList<>();
        int onlineLimit = backend.call(op -> {
            for (MapSettings.Realm m : map.realms()) {
                Accounts.RealmRules r = op.accounts().rules(m.key());
                Map<String, Object> f = new LinkedHashMap<>();
                f.put("realm", m.key());
                SiteSettings.RealmLabel label = site.realmLabels().get(m.key());
                f.put("label", label == null ? null : label.text());
                f.put("labelHref", label == null ? null : label.href());
                f.put("tickMs", r.tickMs());
                f.put("skills", r.skills());
                f.put("modes", r.ironMan() ? List.of(1, 2, 3) : List.of());
                f.put("combatXpRate", r.combatXpRate());
                f.put("skillingXpRate", r.skillingXpRate());
                f.put("authenticClients", r.authenticClients());
                f.put("auctionHouse", r.auctionHouse());
                realms.add(f);
            }
            return op.accounts().users().policy().defaultOnlineLimit();
        });
        o.put("onlineLimit", onlineLimit);
        o.put("realms", realms);
        return o;
    }

    /** The {@code /api/me} answer for the request's session; null for none. */
    @Nullable
    Map<String, Object> meOrNull(HttpServletRequest request) {
        try {
            return meOf(session(request));
        } catch (Unauthorized e) {
            return null;
        }
    }

    private Map<String, Object> meOf(Accounts.MapSession s) {
        Users.User u = backend.call(op -> op.accounts().users().user(s.userId()));
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("user", ownUser(u, s.staff()));
        o.put("needsFirstCharacter", u.accounts().isEmpty());
        o.put("session", Map.of("via", s.via(), "staff", s.staff(), "capabilities",
                s.capabilities().stream().map(StaffRules.Capability::key).sorted().toList(), "expiresMs", s.expiresMs()));
        return o;
    }

    /**
     * User {@code u} as their own pages see them: {@link Users.User} without the database's ids, a character named by its
     * account's name and its realm; with {@code handle}, the user's handle too, which the staff pages name users by (a
     * staff session's own, and a user as staff see them).
     */
    static Map<String, Object> ownUser(Users.User u, boolean handle) {
        Map<String, Object> o = new LinkedHashMap<>();
        if (handle) {
            o.put("handle", u.handle());
        }
        o.put("label", u.label());
        o.put("rank", u.rank());
        o.put("groupName", u.groupName());
        o.put("bannedUntil", u.bannedUntil());
        o.put("muteExpires", u.muteExpires());
        o.put("globalMute", u.globalMute());
        o.put("createdMs", u.createdMs());
        o.put("onlineLimit", u.onlineLimit());
        o.put("nextCreateMs", u.nextCreateMs());
        o.put("logins", u.logins().stream().map(SiteEndpoints::ownLogin).toList());
        o.put("accounts", u.accounts().stream().map(SiteEndpoints::ownAccount).toList());
        o.put("banReason", u.banReason());
        if (handle) {
            o.put("test", u.test());
        }
        return o;
    }

    /** A provider's login of the user's ({@link Users.Login}) without its id. */
    public record OwnLogin(String provider, String subject, String username, String displayName, String avatar, long linkedMs,
            long lastUsedMs) {}

    /** An account of the user's ({@link Users.OwnedAccount}) without its id, its characters without theirs. */
    public record OwnAccount(String name, long createdMs, List<OwnCharacter> characters) {}

    /** A character of an account's ({@link Users.Character}) without its id: the account's name and its realm name it. */
    public record OwnCharacter(String realm, int totalLevel, int combatLevel, int questPoints, Users.@Nullable Online online,
            long lastSeenMs, @Nullable Integer lastWorld) {}

    static OwnLogin ownLogin(Users.Login l) {
        return new OwnLogin(l.provider(), l.subject(), l.username(), l.displayName(), l.avatar(), l.linkedMs(), l.lastUsedMs());
    }

    private static OwnAccount ownAccount(Users.OwnedAccount a) {
        return new OwnAccount(a.name(), a.createdMs(), a.characters().stream().map(c -> new OwnCharacter(c.realm(), c.totalLevel(),
                c.combatLevel(), c.questPoints(), c.online(), c.lastSeenMs(), c.lastWorld())).toList());
    }

    @GetMapping("/api/me")
    ResponseEntity<Map<String, Object>> me(HttpServletRequest request) {
        return ok(meOf(session(request)));
    }

    /**
     * The user's sessions: {@code {"current", "sessions": [website sessions], "launchers": [{"id", "kind", "label",
     * "createdMs", "lastUsedMs", "lastIp"}]}}, the launchers' and runners' (docs/launcher.md §4).
     */
    @GetMapping("/api/me/sessions")
    ResponseEntity<Map<String, Object>> sessions(HttpServletRequest request) {
        Accounts.MapSession s = session(request);
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("current", s.id());
        o.put("sessions", backend.call(op -> op.accounts().sessionsOf(s.userId(), policy)));
        o.put("launchers", backend.call(op -> op.accounts().launchers().sessions(s.userId())));
        return ok(o);
    }

    /**
     * One of the user's website sessions ended, this one too, and the characters its browser tokens logged in logged out
     * where they play (Accounts#logOut); 404 for none of theirs. Ending this one drops its cookie.
     */
    @PostMapping("/api/me/sessions/{id}/revoke")
    ResponseEntity<Map<String, Object>> revokeSession(@PathVariable String id, HttpServletRequest request) {
        Accounts.MapSession s = notViewAs(session(request));
        if (!backend.call(op -> op.accounts().endSessionOf(s.userId(), id, "revoked by its user"))) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no such session of yours");
        }
        ResponseEntity.BodyBuilder b = ResponseEntity.ok().header(HttpHeaders.CACHE_CONTROL, "no-store");
        if (id.equals(s.id())) {
            auth.logout(auth.token(request));
            for (String c : cookies.cookies(request, null)) {
                b.header(HttpHeaders.SET_COOKIE, c);
            }
        }
        return b.body(Map.of("revoked", true));
    }

    @GetMapping("/api/me/history")
    ResponseEntity<Map<String, Object>> history(@RequestParam(defaultValue = "0") long before,
            @RequestParam(defaultValue = "50") int limit, HttpServletRequest request) {
        Accounts.MapSession s = session(request);
        return ok(Map.of("sessions", backend.call(op -> op.accounts().users().history(s.userId(), before, limit))));
    }

    /** Every website session of the user ended, this one too, its cookie dropped. */
    @PostMapping("/api/me/logout-everywhere")
    ResponseEntity<Map<String, Object>> logoutEverywhere(HttpServletRequest request) {
        Accounts.MapSession s = notViewAs(session(request));
        int n = backend.call(op -> op.accounts().logoutUser(s.userId(), "logout everywhere"));
        auth.logout(auth.token(request));
        ResponseEntity.BodyBuilder b = ResponseEntity.ok().header(HttpHeaders.CACHE_CONTROL, "no-store");
        for (String c : cookies.cookies(request, null)) {
            b.header(HttpHeaders.SET_COOKIE, c);
        }
        return b.body(Map.of("ended", n));
    }

    public record PlayBody(@Nullable Integer world, @Nullable String character) {}

    /**
     * A login token for the browser client ({@link Users#playToken}): {@code {"world", "character"}}, the character by its
     * account's name, the world's realm its realm, answers {@code {"account", "token"}}, the client's name and password for
     * one login there and its reconnects; 404 while the website serves no browser client to that world. At most {@link
     * SiteSettings.PlayTokens#perMinute} a minute of a user, then 429 {@code rate_limited}. The token is never put in a URL,
     * a log or a page's storage.
     */
    @PostMapping("/api/play/token")
    ResponseEntity<Map<String, Object>> playToken(@RequestBody(required = false) @Nullable PlayBody body, HttpServletRequest request) {
        Accounts.MapSession s = session(request);
        if (body == null || body.world() == null || body.character() == null || body.character().isBlank()) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a world and a character, by number and name");
        }
        int world = body.world();
        String character = body.character();
        MapSettings.Play play = map.play();
        if (play == null || worlds.link(world) == null) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no browser client plays world " + world);
        }
        long wait = tokens.admit(String.valueOf(s.userId()), true);
        if (wait > 0) {
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("error", "rate_limited");
            o.put("message", "too many requests: try again shortly");
            return ResponseEntity.status(429).header(HttpHeaders.RETRY_AFTER, String.valueOf((wait + 999) / 1000))
                    .header(HttpHeaders.CACHE_CONTROL, "no-store").body(o);
        }
        SiteSettings.PlayTokens t = site.playTokens();
        Users.PlayToken minted = backend.call(op -> op.accounts().users().playToken(s.userId(), s.id(), character, world,
                t.unusedSeconds() * 1000L, t.idleSeconds() * 1000L));
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("account", minted.account());
        o.put("token", minted.token());
        return ok(o);
    }

    /**
     * One of the user's characters in full ({@link Users#character}): account {@code name}'s (any case) in realm {@code
     * realm}; 404 {@code not_found} for none of the user's.
     */
    @GetMapping("/api/me/characters/{realm}/{name}")
    ResponseEntity<Users.CharacterDetail> character(@PathVariable String realm, @PathVariable String name, HttpServletRequest request) {
        Accounts.MapSession s = settled(request);
        Users.CharacterDetail c = backend.call(op -> op.accounts().users().character(s.userId(), realm, name));
        if (c == null) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no such character of yours");
        }
        return ok(c);
    }

    /**
     * A page of a realm's hiscores ({@link Users#hiscores}), for anyone: {@code table} {@code overall}, {@code
     * skill:<index>}, {@code npc:<id>} or {@code npcs} (every NPC's kills); {@code mode} 0 (every character), or the
     * iron man mode 1, 2 or 3; {@code page} from 1, {@code per} rows a page ({@link Users#HISCORE_PAGE} to {@link
     * Users#HISCORE_PAGE_MAX}, held to them); {@code name} narrows the rows to the names holding it. {@code {"rows": [{"rank",
     * "account", "level", "value", "iron"}], "total", "page", "pages", "perPage", "found"}}, {@code
     * value} whole experience or kills. 404 for a realm the map does not serve, 400 for a table or mode it cannot read.
     */
    @GetMapping("/api/hiscores/{realm}")
    ResponseEntity<Map<String, Object>> hiscores(@PathVariable String realm, @RequestParam(defaultValue = "overall") String table,
            @RequestParam(defaultValue = "0") int mode, @RequestParam(defaultValue = "1") int page,
            @RequestParam(defaultValue = "" + Users.HISCORE_PAGE) int per, @RequestParam(required = false) @Nullable String name) {
        hiscoreRealm(realm);
        Users.HiscoreTable t = table(table);
        if (mode < 0 || mode > 3) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "mode is 0 to 3, not " + mode);
        }
        Users.HiscorePage h = backend.call(op -> op.accounts().users().hiscores(realm, t, mode, page, per, name));
        List<Map<String, Object>> rows = new ArrayList<>();
        for (Users.HiscoreRow r : h.rows()) {
            rows.add(Map.of("rank", r.rank(), "account", r.account(), "level", r.level(), "value", r.value(), "iron", r.ironMode()));
        }
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("rows", rows);
        o.put("total", h.total());
        o.put("page", h.page());
        o.put("pages", h.pages());
        o.put("perPage", h.perPage());
        o.put("found", h.found());
        return shared(o, HISCORES_SHARED_S);
    }

    /**
     * A character on a realm's hiscores, by its account's name in any case ({@link Users#hiscoreCharacter}), for anyone:
     * {@code {"account", "iron", "overall": {"rank", "level", "value"}, "skills": [{"rank", "level", "value"}], "npcs":
     * {"rank", "level", "value"}, "kills": [{"npc", "rank", "value"}]}}, the skills in the world's order, {@code npcs}
     * every NPC's kills (level 0), a rank null where the table does not list it, {@code kills} each NPC's table that
     * lists it (by NPC id, the lowest first). 404 for a realm the map does not serve, and for a name the hiscores do not
     * list, as for none.
     */
    @GetMapping("/api/hiscores/{realm}/{name}")
    ResponseEntity<Map<String, Object>> hiscoreCharacter(@PathVariable String realm, @PathVariable String name) {
        hiscoreRealm(realm);
        Users.HiscoreCharacter h = backend.call(op -> op.accounts().users().hiscoreCharacter(realm, name));
        if (h == null) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no character " + name + " on the hiscores of " + realm);
        }
        List<Map<String, Object>> skills = new ArrayList<>();
        for (Users.HiscoreStanding st : h.skills()) {
            skills.add(standing(st));
        }
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("account", h.account());
        o.put("iron", h.ironMode());
        o.put("overall", standing(h.overall()));
        o.put("skills", skills);
        o.put("npcs", standing(h.npcs()));
        List<Map<String, Object>> kills = new ArrayList<>();
        for (Users.NpcStanding k : h.kills()) {
            kills.add(Map.of("npc", k.npc(), "rank", k.rank(), "value", k.kills()));
        }
        o.put("kills", kills);
        return shared(o, HISCORES_SHARED_S);
    }

    private static Map<String, Object> standing(Users.HiscoreStanding st) {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("rank", st.rank());
        o.put("level", st.level());
        o.put("value", st.value());
        return o;
    }

    private void hiscoreRealm(String realm) {
        if (map.realms().stream().noneMatch(r -> r.key().equals(realm))) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no realm " + realm);
        }
    }

    private static Users.HiscoreTable table(String table) {
        try {
            if (table.equals("overall")) {
                return new Users.HiscoreTable.Overall();
            }
            if (table.equals("npcs")) {
                return new Users.HiscoreTable.NpcOverall();
            }
            if (table.startsWith("skill:")) {
                int i = Integer.parseInt(table.substring("skill:".length()));
                if (i >= 0 && i < MAX_SKILLS) {
                    return new Users.HiscoreTable.Skill(i);
                }
            }
            if (table.startsWith("npc:")) {
                int id = Integer.parseInt(table.substring("npc:".length()));
                if (id >= 0) {
                    return new Users.HiscoreTable.Npc(id);
                }
            }
        } catch (NumberFormatException e) {
            // refused below
        }
        throw new Accounts.Refused(Accounts.Refusal.RULES, "table is overall, skill:<index>, npc:<id> or npcs, not " + table);
    }

    /**
     * Each realm in figures ({@link Users#realmStats}), for anyone: {@code {"realms": [{"realm", "recent", "characters",
     * "upSinceMs", "combatXpRate", "skillingXpRate"}], "windowMs"}} in the map's realm order, {@code recent} the
     * characters that played in the last 48 hours, {@code upSinceMs} null while no world of it is up. Asked of the
     * database at most once a minute.
     */
    @GetMapping("/api/activity")
    ResponseEntity<Map<String, Object>> activity() {
        return shared(activityFacts(), ACTIVITY_SHARED_S);
    }

    /** The {@code /api/activity} answer. */
    Map<String, Object> activityFacts() {
        Recent r = recent;
        long now = System.nanoTime();
        if (r == null || now - r.atNanos() > RECENT_TTL_NANOS) {
            r = new Recent(now, backend.call(op -> op.accounts().users().realmStats(RECENT_WINDOW_MS)));
            recent = r;
        }
        List<Map<String, Object>> realms = new ArrayList<>();
        for (MapSettings.Realm m : map.realms()) {
            Users.RealmStats st = r.stats().get(m.key());
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("realm", m.key());
            o.put("recent", st == null ? 0 : st.recent());
            o.put("characters", st == null ? 0 : st.characters());
            o.put("upSinceMs", st == null ? null : st.upSinceMs());
            o.put("combatXpRate", st == null ? null : st.combatXpRate());
            o.put("skillingXpRate", st == null ? null : st.skillingXpRate());
            realms.add(o);
        }
        return Map.of("realms", realms, "windowMs", RECENT_WINDOW_MS);
    }

    private record Recent(long atNanos, Map<String, Users.RealmStats> stats) {}

    private static final long RECENT_WINDOW_MS = 48L * 3_600_000L;
    /** How long a shared cache keeps the site's facts, a hiscores page, and the activity ({@link SharedCache}). */
    static final int SITE_SHARED_S = 60;
    static final int HISCORES_SHARED_S = 30;
    static final int ACTIVITY_SHARED_S = 60;
    private static final long RECENT_TTL_NANOS = 60_000_000_000L;
    /** More skills than any world counts; a table past a realm's own is empty. */
    private static final int MAX_SKILLS = 32;

    private volatile @Nullable Recent recent;

    @GetMapping("/api/names/{name}")
    ResponseEntity<Map<String, Object>> name(@PathVariable String name, HttpServletRequest request) {
        session(request);
        Users.NameAnswer n = backend.call(op -> op.accounts().users().nameCheck(name));
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("name", n.name());
        o.put("available", n.available());
        o.put("code", n.code());
        o.put("reason", n.reason());
        return ok(o);
    }

    public record NewAccount(@Nullable String name) {}

    /**
     * A new account of the user's, which claims its name in every realm; 201 with it. 429 {@code rate_limited} while the
     * user's creation bucket is empty ({@link Users.TooSoon}, {@link StaffErrors}); under {@code public_clients_only},
     * 403 {@code address} for a request that names no public client, as a world refuses its registration:
     * a deliberate deviation (design §2, D-public-clients).
     */
    @PostMapping("/api/accounts")
    ResponseEntity<?> create(@RequestBody(required = false) @Nullable NewAccount body, HttpServletRequest request) {
        Accounts.MapSession s = session(request);
        String name = body == null ? null : body.name();
        String why = map.clientAddress().refusal(request);
        if (why != null) {
            LOG.info("refusing the character of user {} from {}: {}", s.userId(), map.clientAddress().of(request), why);
            return StaffErrors.error(403, StaffErrors.ADDRESS, StaffErrors.ADDRESS_MESSAGE);
        }
        String peer = map.clientAddress().recorded(request);
        Users.OwnedAccount a = backend.call(op -> op.accounts().users().createAccount(s.userId(), name, peer));
        return ResponseEntity.status(201).header(HttpHeaders.CACHE_CONTROL, "no-store").body(ownAccount(a));
    }

    /**
     * The request's session, of a user who owns an account: one who owns none yet makes their first before their other
     * routes answer ({@link Accounts.Refusal#FIRST_CHARACTER}, 403 {@code first_character}). {@code /api/me}, the name
     * check, making an account, the account page's routes (sessions, history) and the logouts
     * answer anyway.
     */
    private Accounts.MapSession settled(HttpServletRequest request) {
        Accounts.MapSession s = session(request);
        if (!backend.call(op -> op.accounts().users().hasAccount(s.userId()))) {
            throw new Accounts.Refused(Accounts.Refusal.FIRST_CHARACTER, "make your first character first");
        }
        return s;
    }

    /**
     * {@code s}, refused ({@link Accounts.Refusal#FORBIDDEN}) for a View as session ({@link Accounts#viewAs}): the user's
     * account security (their sessions, their launchers and runners) is theirs alone, never changed under View as.
     */
    static Accounts.MapSession notViewAs(Accounts.MapSession s) {
        if (Accounts.VIEW_AS_VIA.equals(s.via())) {
            throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "not under View as");
        }
        return s;
    }

    /** The request's session as the database answers for it now; {@link Unauthorized} for none. */
    private Accounts.MapSession session(HttpServletRequest request) {
        String token = auth.token(request);
        if (token == null) {
            throw new Unauthorized();
        }
        Accounts.MapSession s = backend.call(op -> op.accounts().mapResolve(token, policy));
        if (s == null) {
            throw new Unauthorized();
        }
        return s;
    }

    private static <T> ResponseEntity<T> ok(T body) {
        return ResponseEntity.ok().header(HttpHeaders.CACHE_CONTROL, "no-store").body(body);
    }

    /** {@link #ok}, kept {@code seconds} by a shared cache: an answer the same for every caller. */
    private static <T> ResponseEntity<T> shared(T body, int seconds) {
        return ResponseEntity.ok()
                .header(HttpHeaders.CACHE_CONTROL, "no-store")
                .header(SharedCache.HEADER, SharedCache.keep(seconds))
                .body(body);
    }
}
