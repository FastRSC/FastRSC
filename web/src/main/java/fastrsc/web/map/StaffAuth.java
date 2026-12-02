package fastrsc.web.map;

import jakarta.servlet.http.Cookie;
import jakarta.servlet.http.HttpServletRequest;
import java.io.IOException;
import java.time.Duration;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.HashMap;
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
 * The map's sessions, staff's and those of accounts owning characters. A login checked by {@link StaffLogins} starts a
 * session the logins keep, and hands out its token, which the browser holds in an {@code HttpOnly} cookie: the session
 * lives in the API's database, so it outlives this service, and lasts until its logout, its expiry (the API's:
 * a while after its last use, renewed by each use, and a longest length after its login) or its revocation (a ban, a
 * password change, a change of group). This service only keeps what the API last answered for a token, for
 * {@link #CHECKED_MS}, and asks again after that, at each socket's opening, and every {@link #revalidate} while a socket
 * is open; a session the API no longer answers for ends here too, and {@code ended} hears its token, so its sockets
 * close, and a session the API answers for in another scope than before (staff's no more, another group or other reads of
 * staff's, or other characters) has its
 * sockets closed too, to open again in the new one; while the API cannot be reached, a session whose last answer came at most {@link #CHECKED_MS} before the first
 * failure (as fresh as an answer is ever believed: every session with a socket open is) is held to that answer for as
 * long as the logins say ({@link StaffLogins#heldWhileUnreachable}), and a session not held is neither logged out nor
 * served. A token reaches it
 * only from the cookie, never from a URL or another header, and a token it did not hand out is no session. A logout the
 * API could not take is offered again at each {@link #sweep}. Logins are limited per address as
 * a game login's are, ten wrong in five minutes, each counted before it is checked so that a burst cannot outrun the
 * count. Thread-safe.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/login/LoginRequest.java#L208-L210">LoginRequest.validateLogin</a>
 */
public final class StaffAuth {

    private static final Logger LOG = LoggerFactory.getLogger(StaffAuth.class);

    /** The session cookie's name unless the settings name another ({@code session_cookie}). */
    public static final String COOKIE = "worldmap_session";

    // https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/ServerConfiguration.java#L431
    static final int GUESSES = 10;
    static final long GUESS_WINDOW_MS = Duration.ofMinutes(5).toMillis();

    /** How long an answer of the API's for a token is believed before the API is asked again. */
    static final long CHECKED_MS = Duration.ofSeconds(30).toMillis();

    /** The tokens the API hands out: 256 random bits as URL-safe base64. Anything else is asked of no one. */
    private static final Pattern TOKEN = Pattern.compile("[A-Za-z0-9_-]{43}");

    /** The most addresses whose wrong logins are counted apart. */
    static final int MAX_GUESSERS = 65_536;

    /** The count every address past {@link #MAX_GUESSERS} shares; no address is written so. */
    private static final String OVERFLOW = "(every other address)";

    /** The most tokens remembered as no session's, so a stream of made-up tokens does not each reach the API twice. */
    private static final int MAX_UNKNOWN = 4096;

    /** An account logged in to the map, as the API last answered for it. */
    public static final class Session {
        final String token;
        volatile StaffLogins.Login login;
        volatile long expiresMs;
        volatile long checkedMs;
        int sockets;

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
    }

    /** How a login went. */
    public enum Outcome {
        IN,
        DENIED,
        TOO_MANY_GUESSES,
        UNREACHABLE
    }

    public record Result(Outcome outcome, @Nullable Session session) {}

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
    private final Map<String, Session> sessions = new ConcurrentHashMap<>();
    /** Tokens no session has here, by token: when the API said so, or when the session ended here. */
    private final Map<String, Long> unknown = new LinkedHashMap<>();
    /** The API's answers being awaited, by token: every asker of one token waits on the one call. */
    private final Map<String, CompletableFuture<Answer>> asking = new ConcurrentHashMap<>();

    /**
     * The wrong logins of the last {@link #GUESS_WINDOW_MS} by address: an address whose guesses all fell out of the
     * window is dropped at each {@link #sweep}. Past {@link #MAX_GUESSERS} addresses, every address not counted yet is
     * counted as one, {@link #OVERFLOW}, so that no count is forgotten while it holds.
     */
    private final Map<String, ArrayDeque<Long>> wrong = new HashMap<>();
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

    /** The session cookie's name. */
    public String cookie() {
        return cookie;
    }

    /** The names the session cookie had before, which a response drops once it sets the cookie. */
    public List<String> formerCookies() {
        return formerCookies;
    }

    /** Checks the name and password, starting a session for those the logins take. */
    public Result login(String name, String password, String peer, @Nullable String userAgent) {
        if (closing) {
            return new Result(Outcome.UNREACHABLE, null);
        }
        Attempt attempt = attempt(peer);
        if (attempt == null) {
            LOG.info("map login from {}: refused, too many wrong logins", peer);
            return new Result(Outcome.TOO_MANY_GUESSES, null);
        }
        StaffLogins.Started in;
        try {
            in = logins.login(name, password, peer, userAgent == null ? "" : userAgent);
            unreachableSince.set(-1);
        } catch (IOException e) {
            unreachableSince.compareAndSet(-1, clock.getAsLong());
            forgive(attempt);
            LOG.warn("map login from {}: the logins failed: {}", peer, e.getMessage());
            return new Result(Outcome.UNREACHABLE, null);
        }
        if (in == null) {
            LOG.info("map login from {}: denied", peer);
            return new Result(Outcome.DENIED, null);
        }
        forgive(attempt);
        Session s = new Session(in.token(), in.live(), clock.getAsLong());
        sessions.put(s.token, s);
        StaffLogins.Login l = s.login;
        LOG.info("map login: {} ({}) from {}, session {}", l.username(), l.groupName(), peer, l.session());
        return new Result(Outcome.IN, s);
    }

    /**
     * A session the logins started for a sign-in proved elsewhere (a provider's grant, which counts no wrong guess),
     * kept here as {@link #login}'s are; null once the service is stopping.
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

    /** The live session of {@code token} as the API answers for it now: at a socket's opening; null for none. */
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
            // The session stays, sent another scope: its sockets close, and open again in the new one.
            LOG.info(
                    "map session {} of {}: its scope changed",
                    live.login().session(),
                    live.login().username());
            ended.accept(token);
        }
        return new Check(s, true);
    }

    /**
     * Whether {@code a} and {@code b} are sent the same: staff's view of the same group with the same reads
     * ({@link StaffScope}), or the same characters in full.
     */
    static boolean sameScope(StaffLogins.Login a, StaffLogins.Login b) {
        return a.staff() == b.staff()
                && a.characters().equals(b.characters())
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
     * The session token of the request's cookie, else of a cookie of a former name; null for none. Nothing else of the
     * request names a session.
     */
    public @Nullable String token(HttpServletRequest request) {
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
        String t = token(request);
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

    /** A socket of the session's opened; it is asked about every {@link #revalidate} until {@link #closed}. */
    public void opened(Session s) {
        synchronized (s) {
            s.sockets++;
        }
    }

    public void closed(Session s) {
        synchronized (s) {
            s.sockets--;
        }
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
     * Forgets the sessions with no socket open that the API was not asked about lately (the API keeps them), but those
     * held while it cannot be reached, and offers the API the logouts it could not take; now and then.
     */
    public void sweep() {
        long now = clock.getAsLong();
        boolean away = unreachableSince.get() >= 0;
        for (Session s : List.copyOf(sessions.values())) {
            synchronized (s) {
                if (s.sockets == 0 && now - s.checkedMs >= CHECKED_MS && !(away && held(s, now))) {
                    sessions.remove(s.token, s);
                }
            }
        }
        synchronized (unknown) {
            unknown.values().removeIf(said -> now - said >= CHECKED_MS);
        }
        forgetOldGuesses(now);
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
     * Asks the API about every session with a socket open, which renews it, ending here those it no longer holds (a
     * demoted moderator's sockets close, and open again as the public's); now and then. Once the API cannot be reached,
     * the rest are held to their last answers without asking.
     */
    public void revalidate() {
        boolean away = false;
        for (Session s : List.copyOf(sessions.values())) {
            boolean open;
            synchronized (s) {
                open = s.sockets > 0;
            }
            if (!open) {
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

    /** Refuses every login from now on; at the service's stop. The sessions are the API's, and outlive the service. */
    public void stop() {
        closing = true;
    }

    public List<Session> sessions() {
        return new ArrayList<>(sessions.values());
    }

    /** A login counted as wrong until it is forgiven: the count it went to, and its time. */
    private record Attempt(String key, long at) {}

    /**
     * Counts a login from {@code peer} as wrong until it is forgiven; null when the address, or past {@link
     * #MAX_GUESSERS} addresses the count it shares, has used up its guesses.
     */
    private synchronized @Nullable Attempt attempt(String peer) {
        long now = clock.getAsLong();
        String key = wrong.containsKey(peer) || wrong.size() < MAX_GUESSERS ? peer : OVERFLOW;
        ArrayDeque<Long> times = wrong.computeIfAbsent(key, p -> new ArrayDeque<>());
        while (!times.isEmpty() && times.peekFirst() < now - GUESS_WINDOW_MS) {
            times.pollFirst();
        }
        if (times.size() >= GUESSES) {
            return null;
        }
        times.addLast(now);
        return new Attempt(key, now);
    }

    /** Drops each address whose wrong logins all fell out of the window by {@code now}. */
    private synchronized void forgetOldGuesses(long now) {
        wrong.values().removeIf(times -> times.isEmpty() || times.peekLast() < now - GUESS_WINDOW_MS);
    }

    /** How many addresses' wrong logins are counted now. */
    synchronized int guessers() {
        return wrong.size();
    }

    private synchronized void forgive(Attempt attempt) {
        ArrayDeque<Long> times = wrong.get(attempt.key());
        if (times != null) {
            times.removeLastOccurrence(attempt.at());
            if (times.isEmpty()) {
                wrong.remove(attempt.key());
            }
        }
    }
}
