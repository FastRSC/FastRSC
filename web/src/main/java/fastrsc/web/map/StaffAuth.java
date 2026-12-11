package fastrsc.web.map;

import jakarta.servlet.http.Cookie;
import jakarta.servlet.http.HttpServletRequest;
import java.io.IOException;
import java.time.Duration;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.Consumer;
import java.util.function.LongSupplier;
import java.util.regex.Pattern;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * The map's sessions, staff's and those of users owning characters. A sign-in proved elsewhere (a provider's grant)
 * starts a session the logins keep ({@link #adopt}), whose token the browser holds in an {@code HttpOnly} cookie: the
 * session lives in the API's database, so it outlives this service, and lasts until its logout, its expiry (the API's:
 * a while after its last use, renewed by each use, and a longest length after its login) or its revocation (a change of
 * group, an unlink of its login). This service only keeps what the API last answered for a token, for
 * {@link #CHECKED_MS}, and asks again after that, at each map token's minting, and every {@link #revalidate} while a
 * map token minted for it may be live; a session the API no longer answers for ends here too, and {@code ended} hears its
 * token, and a session the API answers for in another scope than before (staff's no more, another group or other reads
 * of staff's, or other characters) is told of ({@link #onRescope}), so the worlds end its map links; while the API
 * cannot be reached, a session whose last answer came at most {@link #CHECKED_MS} before the first
 * failure (as fresh as an answer is ever believed: every session with a map token live is) is held to that answer for as
 * long as the logins say ({@link StaffLogins#heldWhileUnreachable}), and a session not held is neither logged out nor
 * served. A token reaches it
 * from the cookie, or in a tab of its own from {@link #HEADER} alone, never from a URL, and a token it did not hand out
 * is no session. A logout the API could not take is offered again at each {@link #sweep}. Thread-safe.
 */
public final class StaffAuth {

    private static final Logger LOG = LoggerFactory.getLogger(StaffAuth.class);

    /** The session cookie's name unless the settings name another ({@code session_cookie}). */
    public static final String COOKIE = "worldmap_session";

    /**
     * The header a tab of its own sends its session's token in, in place of the cookie: a View as tab
     * (docs/staff-pages.md, View as), which keeps the token in its {@code sessionStorage}. A request carrying it is that
     * tab's, its session the header's alone, none for a value that is no token (the tab's session ended), and its answers
     * never set or drop the cookie.
     */
    public static final String HEADER = "Fastrsc-View-As";

    /** How long an answer of the API's for a token is believed before the API is asked again. */
    static final long CHECKED_MS = Duration.ofSeconds(30).toMillis();

    /** The tokens the API hands out: 256 random bits as URL-safe base64. Anything else is asked of no one. */
    private static final Pattern TOKEN = Pattern.compile("[A-Za-z0-9_-]{43}");

    /** The most tokens remembered as no session's, so a stream of made-up tokens does not each reach the API twice. */
    private static final int MAX_UNKNOWN = 4096;

    /** An account logged in to the map, as the API last answered for it. */
    public static final class Session {
        final String token;
        volatile StaffLogins.Login login;
        volatile long expiresMs;
        volatile long checkedMs;
        /** Until when a map token minted for it may be live, epoch ms ({@link #mapped}). */
        volatile long mappedUntilMs;

        Session(String token, StaffLogins.Live live, long nowMs) {
            this.token = token;
            this.login = live.login();
            this.expiresMs = live.expiresMs();
            this.checkedMs = nowMs;
        }

        public String token() {
            return token;
        }

        public StaffLogins.Login login() {
            return login;
        }

        /** When the session ends unless used again, epoch ms. */
        public long expiresMs() {
            return expiresMs;
        }

        /** When the logins last answered for it, epoch ms: what is known of it is as of then. */
        public long checkedMs() {
            return checkedMs;
        }
    }

    /**
     * What is known of a token now: its live session, or none; {@code known} is false when the API could not be asked
     * and no answer of its for the token is held, so that none means only that this service cannot tell.
     */
    public record Check(@Nullable Session session, boolean known) {

        private static final Check NONE = new Check(null, true);
        private static final Check UNKNOWN = new Check(null, false);

        /** Whether the API could not be asked whether the token has a session. */
        public boolean unknown() {
            return !known;
        }
    }

    private final StaffLogins logins;
    /** {@link StaffLogins#heldWhileUnreachable}, ms. */
    private final long heldMs;
    /** When the logins first could not be asked since they last answered, epoch ms; -1 while they answer. */
    private final AtomicLong unreachableSince = new AtomicLong(-1);

    private final LongSupplier clock;
    private final Consumer<String> ended;
    private final List<Consumer<String>> rescoped = new java.util.concurrent.CopyOnWriteArrayList<>();
    private final Map<String, Session> sessions = new ConcurrentHashMap<>();
    /** Tokens no session has here, by token: when the API said so, or when the session ended here. */
    private final Map<String, Long> unknown = new LinkedHashMap<>();
    /** The API's answers being awaited, by token: every asker of one token waits on the one call. */
    private final Map<String, CompletableFuture<Answer>> asking = new ConcurrentHashMap<>();

    /** Tokens whose logout the API could not take: no session's here meanwhile, offered to the API again. */
    private final Set<String> unrecorded = ConcurrentHashMap.newKeySet();

    private volatile boolean closing;

    /** What the API answered for a token: its session, none, or nothing at all (it could not be reached). */
    private record Answer(StaffLogins.@Nullable Live live, boolean reached) {}

    private final String cookie;
    private final List<String> formerCookies;

    /** @param clock epoch ms */
    public StaffAuth(StaffLogins logins, LongSupplier clock, Consumer<String> ended) {
        this(logins, clock, ended, COOKIE, List.of());
    }

    /**
     * @param clock epoch ms
     * @param cookie the session cookie's name
     * @param formerCookies names the cookie had before, read when it is absent, so that a session outlives a rename
     */
    public StaffAuth(
            StaffLogins logins, LongSupplier clock, Consumer<String> ended, String cookie, List<String> formerCookies) {
        this.logins = logins;
        this.heldMs = logins.heldWhileUnreachable().toMillis();
        this.clock = clock;
        this.ended = ended;
        this.cookie = cookie;
        this.formerCookies = List.copyOf(formerCookies);
    }

    /**
     * Has {@code rescoped} hear, beside those before it, the token of a session the logins answered for in another scope
     * ({@link #sameScope}), whose map links the worlds end, for the page to open them again in it.
     */
    public void onRescope(Consumer<String> rescoped) {
        this.rescoped.add(rescoped);
    }

    /** The session of {@code token} as last answered for, without asking; null for none held. */
    public @Nullable Session known(String token) {
        return sessions.get(token);
    }

    /** The session cookie's name. */
    public String cookie() {
        return cookie;
    }

    /** The names the session cookie had before, which a response drops once it sets the cookie. */
    public List<String> formerCookies() {
        return formerCookies;
    }

    /**
     * A session the logins started for a sign-in proved elsewhere (a provider's grant), kept here; null once the service
     * is stopping.
     */
    public @Nullable Session adopt(StaffLogins.Started in) {
        if (closing) {
            return null;
        }
        Session s = new Session(in.token(), in.live(), clock.getAsLong());
        sessions.put(s.token, s);
        LOG.info("website sign-in: {} ({}), session {}", s.login.username(), s.login.groupName(), s.login.session());
        return s;
    }

    /** The live session the request's cookie names; null for none. */
    public @Nullable Session session(HttpServletRequest request) {
        return session(token(request));
    }

    /** The live session of {@code token}, as the API answered for it in the last {@link #CHECKED_MS}; null for none. */
    public @Nullable Session session(@Nullable String token) {
        if (token == null) {
            return null;
        }
        Session s = sessions.get(token);
        if (s != null && clock.getAsLong() - s.checkedMs < CHECKED_MS) {
            return s;
        }
        return ask(token).session();
    }

    /** The live session of {@code token} as the API answers for it now: at a map token's minting; null for none. */
    public @Nullable Session checked(@Nullable String token) {
        return check(token).session();
    }

    /** {@link #checked}, telling apart a token that has no session from one the API could not be asked about. */
    public Check check(@Nullable String token) {
        return token == null ? Check.NONE : ask(token);
    }

    /** Whether {@code token} is one no session has: a cookie the browser may drop. */
    public boolean refused(@Nullable String token) {
        if (token == null) {
            return false;
        }
        if (!TOKEN.matcher(token).matches() || unrecorded.contains(token)) {
            return true;
        }
        synchronized (unknown) {
            return unknown.containsKey(token);
        }
    }

    /**
     * Whether {@code s} was answered for by the logins within {@link #CHECKED_MS}: not a session held to an older answer
     * while they cannot be asked.
     */
    public boolean current(Session s) {
        return clock.getAsLong() - s.checkedMs < CHECKED_MS;
    }

    /** Whether {@code s} is still a live session of this service's. */
    public boolean live(Session s) {
        return sessions.get(s.token) == s;
    }

    /**
     * The API's answer for {@code token}: the session kept up to date, or ended here when the API has none. While the
     * API cannot be reached, the session as it was last answered for, for as long as the logins hold one, and after that
     * {@link Check#unknown}.
     */
    private Check ask(String token) {
        if (!TOKEN.matcher(token).matches()) {
            return Check.NONE;
        }
        long asked = clock.getAsLong();
        if (unrecorded.contains(token) || unknownSince(token, asked - CHECKED_MS)) {
            end(token, null);
            return Check.NONE;
        }
        Answer a = answer(token);
        if (!a.reached()) {
            Session held = fallback(token, asked);
            return held != null ? new Check(held, true) : Check.UNKNOWN;
        }
        StaffLogins.Live live = a.live();
        if (live == null) {
            end(token, "the logins hold it no more");
            return Check.NONE;
        }
        StaffLogins.Login[] before = new StaffLogins.Login[1];
        Session s = sessions.compute(token, (k, was) -> {
            // A logout or a refusal since this question was asked wins over its answer.
            if (unknownSince(k, asked)) {
                return was;
            }
            if (was == null) {
                return new Session(k, live, asked);
            }
            before[0] = was.login;
            was.login = live.login();
            was.expiresMs = live.expiresMs();
            was.checkedMs = asked;
            return was;
        });
        if (unknownSince(token, asked)) {
            end(token, null);
            return Check.NONE;
        }
        StaffLogins.Login was = before[0];
        if (was != null && !sameScope(was, live.login())) {
            // The session stays, in another scope: its map links open again in the new one.
            LOG.info(
                    "map session {} of {}: its scope changed",
                    live.login().session(),
                    live.login().username());
            for (Consumer<String> r : rescoped) {
                r.accept(token);
            }
        }
        return new Check(s, true);
    }

    /**
     * Whether {@code a} and {@code b} are sent the same: staff's view of the same group with the same reads
     * ({@link fastrsc.map.StaffScope}), or the same characters in full.
     */
    static boolean sameScope(StaffLogins.Login a, StaffLogins.Login b) {
        return a.staff() == b.staff()
                && a.characters().equals(b.characters())
                && a.banned() == b.banned()
                && (!a.staff() || (a.group() == b.group() && a.reads().equals(b.reads())));
    }

    /** The API's answer for {@code token}, one call however many ask for it at once. */
    private Answer answer(String token) {
        CompletableFuture<Answer> mine = new CompletableFuture<>();
        CompletableFuture<Answer> theirs = asking.putIfAbsent(token, mine);
        if (theirs != null) {
            return theirs.join();
        }
        Answer a;
        try {
            a = new Answer(logins.resolve(token), true);
            unreachableSince.set(-1);
        } catch (IOException | RuntimeException e) {
            LOG.warn("map session: the logins could not be asked: {}", e.getMessage());
            unreachableSince.compareAndSet(-1, clock.getAsLong());
            a = new Answer(null, false);
        } finally {
            asking.remove(token, mine);
        }
        mine.complete(a);
        return a;
    }

    /** The session of {@code token} as last answered for, while it is {@link #held}. */
    private @Nullable Session fallback(String token, long now) {
        Session s = sessions.get(token);
        if (s == null) {
            return null;
        }
        if (held(s, now)) {
            return s;
        }
        if (sessions.remove(token, s)) {
            LOG.info(
                    "map session {} of {} ended: the logins could not be asked", s.login.session(), s.login.username());
            ended.accept(token);
        }
        return null;
    }

    /**
     * Whether {@code s} is held to its last answer while the logins cannot be asked: that answer came at most {@link
     * #CHECKED_MS} before they first could not be (so it misses no revocation an answer believed anyway would not), it
     * is younger than the logins' hold, and the session has not ended.
     */
    private boolean held(Session s, long now) {
        long since = unreachableSince.get();
        return now < s.expiresMs && now - s.checkedMs < heldMs && s.checkedMs >= (since < 0 ? now : since) - CHECKED_MS;
    }

    /** Whether {@code token} was named no session's at {@code since} or after. */
    private boolean unknownSince(String token, long since) {
        synchronized (unknown) {
            Long said = unknown.get(token);
            return said != null && said >= since;
        }
    }

    /** Ends the session of {@code token} here, if there is one, remembering the token as no session's. */
    private void end(String token, @Nullable String why) {
        long now = clock.getAsLong();
        synchronized (unknown) {
            unknown.put(token, Math.max(now, unknown.getOrDefault(token, now)));
            if (unknown.size() > MAX_UNKNOWN) {
                unknown.remove(unknown.keySet().iterator().next());
            }
        }
        Session gone = sessions.remove(token);
        if (gone != null) {
            if (why != null) {
                LOG.info("map session {} of {} ended: {}", gone.login.session(), gone.login.username(), why);
            }
            ended.accept(token);
        }
    }

    /**
     * The session token of the request's {@link #HEADER}, for a request that carries it (null when its value is no
     * token: never the cookie's then), else of its cookie, else of a cookie of a former name; null for none. Nothing else
     * of the request names a session.
     */
    public @Nullable String token(HttpServletRequest request) {
        String tab = request.getHeader(HEADER);
        if (tab != null) {
            return TOKEN.matcher(tab).matches() ? tab : null;
        }
        return cookieToken(request);
    }

    /** Whether the request is a tab's of its own, its session named by {@link #HEADER}, whatever the cookie holds. */
    public static boolean tabScoped(HttpServletRequest request) {
        return request.getHeader(HEADER) != null;
    }

    /**
     * The session token of the request's cookie, else of a cookie of a former name, whatever {@link #HEADER} says; null
     * for none: the browser's sign-in, which a provider's sign-in replaces.
     */
    public @Nullable String cookieToken(HttpServletRequest request) {
        String t = cookie(request, cookie);
        for (int i = 0; t == null && i < formerCookies.size(); i++) {
            t = cookie(request, formerCookies.get(i));
        }
        return t;
    }

    /**
     * The former names of the request's cookies that are this service's to drop: those holding the token {@link #token}
     * reads. One holding another token is another service's of that name, and is left as it is.
     */
    public List<String> formerCookiesToDrop(HttpServletRequest request) {
        String t = cookieToken(request);
        if (t == null) {
            return List.of();
        }
        List<String> drop = new ArrayList<>();
        for (String name : formerCookies) {
            if (t.equals(cookie(request, name))) {
                drop.add(name);
            }
        }
        return drop;
    }

    private static @Nullable String cookie(HttpServletRequest request, String name) {
        Cookie[] cookies = request.getCookies();
        if (cookies == null) {
            return null;
        }
        for (Cookie c : cookies) {
            if (name.equals(c.getName())) {
                return c.getValue();
            }
        }
        return null;
    }

    /**
     * A map token minted for {@code s} that may be live until {@code untilMs}: until then the session is asked about every
     * {@link #revalidate}, so a change of its scope reaches its links within one.
     */
    public void mapped(Session s, long untilMs) {
        if (untilMs > s.mappedUntilMs) {
            s.mappedUntilMs = untilMs;
        }
    }

    /** Whether a map token minted for {@code s} may be live at {@code now}. */
    private static boolean open(Session s, long now) {
        return s.mappedUntilMs > now;
    }

    /**
     * Ends the session of {@code token} here and at the API, by its token. A logout the API cannot take now is offered
     * again at each {@link #sweep}, and the token is no session's here meanwhile.
     */
    public void logout(@Nullable String token) {
        if (token == null || !TOKEN.matcher(token).matches()) {
            return;
        }
        end(token, "logout");
        try {
            logins.logout(token);
        } catch (IOException e) {
            unrecorded.add(token);
            LOG.warn("map logout: the logins could not take it, and are asked again: {}", e.getMessage());
        }
    }

    /**
     * Forgets the sessions with no map token live that the API was not asked about lately (the API keeps them), but those
     * held while it cannot be reached, and offers the API the logouts it could not take; now and then.
     */
    public void sweep() {
        long now = clock.getAsLong();
        boolean away = unreachableSince.get() >= 0;
        for (Session s : List.copyOf(sessions.values())) {
            synchronized (s) {
                if (!open(s, now) && now - s.checkedMs >= CHECKED_MS && !(away && held(s, now))) {
                    sessions.remove(s.token, s);
                }
            }
        }
        synchronized (unknown) {
            unknown.values().removeIf(said -> now - said >= CHECKED_MS);
        }
        for (String token : List.copyOf(unrecorded)) {
            try {
                logins.logout(token);
                unrecorded.remove(token);
            } catch (IOException e) {
                return;
            }
        }
    }

    /**
     * Asks the API about every session with a map token live ({@link #mapped}), which renews it, ending
     * here those it no longer holds (a demoted moderator's map links end, and open again as the public's); now and then.
     * Once the API cannot be reached, the rest are held to their last answers without asking.
     */
    public void revalidate() {
        boolean away = false;
        for (Session s : List.copyOf(sessions.values())) {
            if (!open(s, clock.getAsLong())) {
                continue;
            }
            if (away) {
                fallback(s.token, clock.getAsLong());
            } else {
                long asked = clock.getAsLong();
                ask(s.token);
                away = live(s) && s.checkedMs < asked;
            }
        }
    }

    /** Refuses every sign-in from now on; at the service's stop. The sessions are the API's, and outlive the service. */
    public void stop() {
        closing = true;
    }

    public List<Session> sessions() {
        return new ArrayList<>(sessions.values());
    }
}
