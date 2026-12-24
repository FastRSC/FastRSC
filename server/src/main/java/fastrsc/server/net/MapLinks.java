package fastrsc.server.net;

import fastrsc.map.FeedWorld;
import fastrsc.map.MapHub;
import fastrsc.map.MapToken;
import fastrsc.server.social.MapSession;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import java.util.function.Supplier;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * A bot transport's map links (docs/2026-11-24-world-map.md §7): pages' live maps of the JVM's worlds of the realm, over
 * the JVM's WebSocket endpoint with the subprotocol {@code fastrsc-map.1}. A map link is never a game session: it opens
 * no channel, and nothing it sends reaches a world but as the map hub's reads.
 * A deliberate deviation (design §2, D-map-link).
 *
 * <p>Its limits, past the endpoint's own (the upgrade's, and the bot transport's pending links of a host): {@link
 * #PER_HOST} links of a host, {@link #PER_LOGIN} of a login, {@link #MAX_LINKS} of the JVM; the website's own links
 * (the token's audience {@code site}) are held to none of the per-host or per-login ones.
 */
public final class MapLinks {

    /** A host's map links at once: a few tabs of one household. */
    static final int PER_HOST = 8;
    /** A login's map links at once, every host's. */
    static final int PER_LOGIN = 16;
    /** The JVM's map links at once. */
    static final int MAX_LINKS = 8_192;
    /** How often a page asks for a link's token again, as WELCOME says: before half its lifetime is gone. */
    static final int TOKEN_SECONDS = MapToken.LIFETIME_S;
    /** The shortest wait before a key id not found is looked up again. */
    private static final long KEY_RETRY_NANOS = TimeUnit.SECONDS.toNanos(1);
    /**
     * How long a session's news ({@link #session}) is kept to refuse its tokens by: past the website's longest belief in
     * an answer (30 s) and a token's lifetime and skew, every token it would refuse has lapsed.
     */
    static final long NEWS_KEPT_MS = TimeUnit.MINUTES.toMillis(5);
    /** The most sessions' news kept; the oldest goes first. */
    static final int NEWS_KEPT = 65_536;
    /**
     * How long before the news a token of a session whose scope changed may have been answered for and still be taken:
     * the website's and the writer's clocks, and the answer read as the change commits.
     */
    static final long NEWS_SKEW_MS = 2_000;

    final BotTransport transport;
    final MapHub hub;
    final ObjectMapper mapper = JsonMapper.builder().build();
    private final Set<MapLink> links = ConcurrentHashMap.newKeySet();
    /** The keys read, by id. */
    private final Map<Long, byte[]> keys = new ConcurrentHashMap<>();
    /** The ids looked up and not found, each with when. */
    private final Map<Long, Long> missed = new ConcurrentHashMap<>();
    /** The links of each host, and of each login, counted while they hold a place. Guarded by this. */
    private final Map<String, Integer> perHost = new HashMap<>();

    private final Map<String, Integer> perLogin = new HashMap<>();
    private int total;
    /** Each website session's latest news, by its key, oldest first. Guarded by itself. */
    private final LinkedHashMap<String, MapSession> news = new LinkedHashMap<>();

    MapLinks(BotTransport transport) {
        this.transport = transport;
        this.hub = new MapHub(mapper, transport.log);
        transport.timers.scheduleAtFixedRate(this::watch, 1, 1, TimeUnit.SECONDS);
        transport.timers.scheduleAtFixedRate(hub::broadcastWorlds, 5, 5, TimeUnit.SECONDS);
    }

    /** The JVM's map hub, which each world's map feed publishes to. */
    public MapHub hub() {
        return hub;
    }

    /** A world of the JVM, from now on on the map. */
    public void attach(FeedWorld world) {
        hub.attach(world);
    }

    /** The JVM's worlds' owner taps (§7.5), by world. */
    private final Map<Integer, fastrsc.server.feed.OwnTaps> taps = new ConcurrentHashMap<>();

    /** The realm's hosted bots as their owners watch them, the engine hub's, given by the first world; a watch of none before. */
    private volatile BotWatch bots = new BotWatch(line -> {});

    /**
     * The website's asks of a user's kept memory (docs/hosted-engine.md §10.1): {@code msg} the MSG, whose {@code id} its
     * answer carries; {@code answer} takes the {@code memory} event's data, once, on any thread.
     */
    public interface Memory {
        void ask(JsonNode msg, Consumer<String> answer);
    }

    /** What answers the website's memory asks, the engine hub's, given by the first world; none before. */
    private volatile Memory memory = (msg, answer) -> answer.accept("{\"id\":" + msg.path("id").asLong(0)
            + ",\"outcome\":\"unavailable\"}");

    public void memory(Memory m) {
        memory = m;
    }

    Memory memory() {
        return memory;
    }

    /**
     * A page's watch of its login's hosted bots of the realm (docs/hosted-engine.md §13): the bots of {@code characters},
     * the login's own, as their owner's list has them, given to {@code to} as a {@code hosted} event's data, a value its
     * JSON is written from: all of them at once from the start and again at each change of any, until the returned stop
     * is run. {@code to} never blocks.
     */
    public interface Owners {
        Runnable watch(List<String> characters, Consumer<Object> to);
    }

    /** What watches the owners' bots, made by the first world that has one; none before, whose pages are sent nothing. */
    private volatile Owners owners = (characters, to) -> () -> {};

    private boolean ownersMade;

    /** What watches the owners' bots of the realm, {@code made} by the first world to give one; closed with the links. */
    public void owners(Supplier<Owners> made) {
        synchronized (this) {
            if (ownersMade) {
                return;
            }
            ownersMade = true;
        }
        Owners o = made.get();
        if (o != null) {
            owners = o;
        }
    }

    Owners owners() {
        return owners;
    }

    public void bots(BotWatch watch) {
        bots = watch;
    }

    BotWatch bots() {
        return bots;
    }

    /** World {@code t.world()}'s owner taps, from now on what its links' INTERESTs ask. */
    public void tap(fastrsc.server.feed.OwnTaps t) {
        taps.put(t.world(), t);
    }

    /** {@code t} gone with its world. */
    public void untap(fastrsc.server.feed.OwnTaps t) {
        taps.remove(t.world(), t);
    }

    /** World {@code world}'s owner taps; null for a world with none. */
    fastrsc.server.feed.OwnTaps taps(int world) {
        return taps.get(world);
    }

    /** A map link upgraded from {@code host}, a trusted proxy's or from loopback when {@code secure}. */
    MapLink take(ChannelLink pipe, String host, boolean secure) {
        MapLink l = new MapLink(this, pipe, host);
        if (!place(l)) {
            l.start();
            l.fail(BotWire.TOO_MANY, "too many map links");
            return l;
        }
        l.placed = true;
        links.add(l);
        l.start();
        if (!secure) {
            l.fail(BotWire.TLS_REQUIRED, "a map link is taken from a trusted proxy or from loopback alone");
        }
        return l;
    }

    /**
     * A website session's news (§7.2), from the bus at a world's tick boundary: its tokens are refused from now on, an
     * ended session's all, a changed one's those the website answered for before the change ({@link #refusal}), and the
     * links they signed in end at once, ERROR 11. A link signed in by a token answered for since the change goes on: the
     * website tells of a change it finds as it answers, after the change's own news. Never blocks.
     * A deliberate deviation (design §2, D-map-link).
     */
    public void session(MapSession s) {
        synchronized (news) {
            MapSession had = news.remove(s.key());
            news.put(s.key(), had == null || s.ended() || !had.ended() && s.atMs() >= had.atMs() ? s : had);
            long now = System.currentTimeMillis();
            var oldest = news.values().iterator();
            while (oldest.hasNext()) {
                MapSession o = oldest.next();
                if (news.size() <= NEWS_KEPT && now - o.atMs() <= NEWS_KEPT_MS) {
                    break;
                }
                oldest.remove();
            }
        }
        for (MapLink l : links) {
            MapToken t = l.token;
            if (t != null && s.key().equals(t.session()) && refusal(t) != null) {
                if (s.ended()) {
                    // Its controls' players logged out first: a deliberate deviation (design §2, D-map-control).
                    l.signOut("signed out: ask the website for another token");
                } else {
                    l.fail(BotWire.SESSION_REJECTED, "your sign-in changed: ask the website for another token");
                }
            }
        }
    }

    /**
     * Why {@code t} is refused for its session's news; null when it is not. A link asks again once its token is set, so
     * news that came as it was verified is not missed.
     */
    @Nullable String refusal(MapToken t) {
        if (t.session() == null) {
            return null;
        }
        MapSession s;
        synchronized (news) {
            s = news.get(t.session());
        }
        if (s == null) {
            return null;
        }
        if (s.ended()) {
            return "the token's sign-in has ended: ask the website for another";
        }
        return t.checkedMs() < s.atMs() - NEWS_SKEW_MS ? "the token's sign-in has changed: ask the website for another" : null;
    }

    /**
     * A place for {@code l}, counted as its host's until its HELLO says whose it is; one past its host's cap waits for
     * its HELLO uncounted, which only the website's own token passes. False past the JVM's cap.
     */
    private synchronized boolean place(MapLink l) {
        if (total >= MAX_LINKS) {
            return false;
        }
        total++;
        int h = perHost.getOrDefault(l.host, 0);
        if (h < PER_HOST || transport.settings.exempt(l.host)) {
            perHost.put(l.host, h + 1);
            l.hostCounted = true;
        }
        return true;
    }

    /**
     * {@code l}'s HELLO taken, its token {@code t}: the website's own link let go of its host's place, a login's counted;
     * why not, and nothing changed, when its host or its login holds as many as it may.
     */
    synchronized @Nullable String admit(MapLink l, MapToken t) {
        if (t.audience() == MapToken.Audience.SITE) {
            if (l.hostCounted) {
                down(perHost, l.host);
                l.hostCounted = false;
            }
            return null;
        }
        if (!l.hostCounted) {
            return "too many map links from your address";
        }
        if (t.login() != null) {
            int n = perLogin.getOrDefault(t.login(), 0);
            if (n >= PER_LOGIN) {
                return "too many map links of your login";
            }
            perLogin.put(t.login(), n + 1);
        }
        return null;
    }

    /** {@code l} is gone: its places given back. */
    void lost(MapLink l) {
        if (!links.remove(l) || !l.placed) {
            return;
        }
        synchronized (this) {
            total--;
            MapToken t = l.token;
            if (l.hostCounted) {
                down(perHost, l.host);
            }
            if (t != null && t.login() != null) {
                down(perLogin, t.login());
            }
        }
    }

    private static void down(Map<String, Integer> counts, String key) {
        counts.computeIfPresent(key, (k, n) -> n <= 1 ? null : n - 1);
    }

    /**
     * {@code token} read for this realm, its key looked up in the store the first time an id is named, again no sooner
     * than a second after one was not found; else {@link MapToken.Refused}. Blocks: a link's reader alone asks.
     */
    MapToken verify(String token) {
        return MapToken.verify(token, transport.realm, System.currentTimeMillis() / 1000, this::key, mapper);
    }

    private byte[] key(long id) {
        byte[] k = keys.get(id);
        if (k != null) {
            return k;
        }
        Long at = missed.get(id);
        if (at != null && System.nanoTime() - at < KEY_RETRY_NANOS) {
            return null;
        }
        BotTransport.World w = transport.firstWorld();
        if (w == null) {
            return null;
        }
        try {
            k = w.hooks.mapKey(id).get(10, TimeUnit.SECONDS);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            return null;
        } catch (java.util.concurrent.ExecutionException | java.util.concurrent.TimeoutException e) {
            transport.log.accept("map links: reading map token key " + id + " failed: " + e);
            return null;
        }
        if (k == null || k.length != MapToken.KEY_BYTES) {
            missed.put(id, System.nanoTime());
            return null;
        }
        missed.remove(id);
        keys.put(id, k);
        return k;
    }

    /** Links whose HELLO is overdue, which are silent too long or whose token lapsed, ended; once a second. */
    private void watch() {
        long now = System.nanoTime();
        long silence = TimeUnit.SECONDS.toNanos(3L * transport.settings.heartbeatSeconds());
        long nowS = System.currentTimeMillis() / 1000;
        for (MapLink l : links) {
            if (!l.welcomed && now - l.opened > TimeUnit.SECONDS.toNanos(10)) {
                l.kill("no HELLO in 10 s");
            } else if (now - l.lastRead > silence) {
                l.kill("nothing read in " + TimeUnit.NANOSECONDS.toSeconds(silence) + " s");
            } else if (l.welcomed && l.token != null && l.token.expires() < nowS) {
                l.fail(BotWire.SESSION_REJECTED, "the map token lapsed: ask the website for another");
            }
        }
        missed.values().removeIf(at -> now - at > TimeUnit.MINUTES.toNanos(1));
    }

    /** The map links up; for a test. */
    java.util.List<MapLink> up() {
        return java.util.List.copyOf(links);
    }

    /** How many map links are up, for the metrics. */
    public int links() {
        return links.size();
    }

    /** Every link ended, as the JVM stops. */
    void close() {
        for (MapLink l : links) {
            l.fail(BotWire.STOPPING, "the server is stopping");
        }
        if (owners instanceof AutoCloseable c) {
            try {
                c.close();
            } catch (Exception e) {
                transport.log.accept("the owners' watch did not close: " + e);
            }
        }
    }
}
