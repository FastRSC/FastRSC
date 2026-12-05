package fastrsc.web.map;

import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.SplittableRandom;
import java.util.concurrent.ConcurrentHashMap;
import openrsc.livemap.live.WorldWire;
import openrsc.mapbake.BakedTree;
import org.jspecify.annotations.Nullable;
import org.springframework.beans.factory.ObjectProvider;
import org.springframework.http.CacheControl;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;

/**
 * What the home page shows of the worlds, as the public map is shown them ({@link ViewScope#PUBLIC}), read from the
 * feeds at the call:
 *
 * <ul>
 *   <li>{@code GET /api/worlds}: {@code [{"world", "realm", "name", "live", "players", "full", "tickMs", "tick",
 *       "link", "browser"}]} in the realms' order, {@code players} the public's count, {@code full} whether every player the
 *       feed counts, hidden staff too, fills it ({@link WorldCapacity}), {@code tickMs} the game tick's length (null
 *       when the feed does not say), {@code tick} the live ticks timed over the last {@link FeedWorld#TIMES_KEPT_MS} as
 *       {@code {"p50Ms", "p95Ms"}} (null without one), {@code link} the URL of the link of the JVM serving it ({@link
 *       WorldLinks}; null for none), which a client keeps one of for every world sharing it, and {@code browser}
 *       whether the browser client may play it ({@link MapSettings.Play}, over that link). A world whose feed is not read is {@code live: false} with no players and no tick,
 *       and not full. Kept by no browser ({@code no-store}), and by a shared cache for {@link #SHARED_S} s ({@link
 *       SharedCache});
 *   <li>{@code GET /api/realms/players}: every realm's home card's shot by the realm's key, in the realms' order, one
 *       answer for every caller, each as {@code {"world", "box": [x0, z0, x1, z1], "players": [x, z, x, z, …],
 *       "count"}}: {@code world} the realm's busiest live world (the most players the public count shows, the first
 *       on a tie; null while none is live), the shot's, kept while the busiest has no more than {@link
 *       #SWITCH_MARGIN} times its players and it has some; {@code box} the tiles the shot shows, both corners in, z
 *       absolute (its floor {@code z0 / floorHeight}, the ground or the underground), inside its floor's edges, one of
 *       that world's busiest places in turn, a new one every few seconds (each realm's a share of {@link
 *       RealmShot#SHOT_MS} after the one before it in the realms' order), or while no one is about a spot of the
 *       realm's land at random ({@link RealmShot}); {@code players} where that world's players stand that the public
 *       map shows inside it, z absolute (floor {@code z / floorHeight}); {@code count} the public's count over the
 *       realm's live worlds, as {@code /api/worlds} gives each (null while none is live); {@code frame} the realm's 3D
 *       card's frame of now ({@link RealmCard3d}), null while it has no 3D card.
 *       A realm's answer is made at most once a game tick (the realm's worlds' shortest, {@link
 *       #DEFAULT_TICK_MS} while none says) for every caller, and kept by no browser ({@code no-store}): a browser that
 *       may keep it makes each request for it wait for the one still loading it. A shared cache keeps it {@link
 *       #SHARED_S} s ({@link SharedCache}), the cards' poll.
 * </ul>
 */
@RestController
public class WorldsEndpoint {

    private static final int X = FeedWorld.COLUMNS.indexOf("x");
    private static final int Z = FeedWorld.COLUMNS.indexOf("z");
    /** Upstream's game tick (ServerConfiguration.java:408), for a realm none of whose feeds says its own. */
    static final int DEFAULT_TICK_MS = 640;
    /** How many times the shown world's players the realm's busiest needs to take the shot from it. */
    static final double SWITCH_MARGIN = 1.10;
    /** How long a shared cache keeps either answer. */
    static final int SHARED_S = 1;

    private final MapSettings settings;
    private final WorldHub hub;
    private final WorldCapacity capacity;
    /** Each realm's answer as last made, and when: shared by every caller until a tick has passed. */
    private final Map<String, Answer> answers = new ConcurrentHashMap<>();
    private final Map<String, RealmShot> shots = new ConcurrentHashMap<>();
    /** Each realm's world its shot last showed. */
    private final Map<String, Integer> shown = new ConcurrentHashMap<>();

    private record Answer(long atNanos, Map<String, Object> body) {}

    /**
     * The realm's world the shot shows ({@link #busiest}; null while none is live), where its players stand that the
     * public map shows ({@code x, z} pairs), and the public's count over every live world of the realm.
     */
    record Seen(@Nullable Integer world, long[] at, @Nullable Integer count) {}

    private final @Nullable RealmAddresses addresses;
    /** The 3D cards, asked for at each answer: they ask this for the worlds. */
    private final ObjectProvider<RealmCard3d> cards3d;
    private final @Nullable WorldLinks links;

    WorldsEndpoint(MapSettings settings, WorldHub hub, ObjectProvider<WorldCapacity> capacity,
            ObjectProvider<RealmAddresses> addresses, ObjectProvider<RealmCard3d> cards3d, ObjectProvider<WorldLinks> links) {
        this.settings = settings;
        this.links = links.getIfAvailable();
        this.cards3d = cards3d;
        this.hub = hub;
        this.capacity = capacity.getIfAvailable(() -> WorldCapacity.SLOTS_ONLY);
        this.addresses = addresses.getIfAvailable();
    }

    /** A new shot of the realm, its land read from its bake's public ground-floor terrain. */
    RealmShot shot(String realm) {
        RealmShot.Land land = null;
        if (addresses != null) {
            for (RealmAddress a : addresses.all()) {
                if (!a.key().equals(realm)) {
                    continue;
                }
                Path png = a.tree().file(BakedTree.floorFile(0, ".png", BakedTree.PUBLIC_SET));
                if (png != null) {
                    land = RealmShot.Land.of(png);
                }
            }
        }
        return new RealmShot(realm, land, new SplittableRandom());
    }

    @GetMapping("/api/worlds")
    ResponseEntity<List<Map<String, Object>>> worlds() {
        return ResponseEntity.ok()
                .cacheControl(CacheControl.noStore())
                .header(SharedCache.HEADER, SharedCache.keep(SHARED_S))
                .body(listing());
    }

    /** The {@code /api/worlds} answer now. */
    public List<Map<String, Object>> listing() {
        Map<Integer, FeedWorld> byNumber = byNumber();
        MapSettings.Play play = settings.play();
        List<Map<String, Object>> out = new ArrayList<>();
        for (MapSettings.Realm r : settings.realms()) {
            for (MapSettings.FeedAddress a : r.worlds()) {
                FeedWorld w = byNumber.get(a.world());
                Map<String, Object> o = new LinkedHashMap<>();
                o.put("world", a.world());
                o.put("realm", r.key());
                boolean live = w != null && w.live();
                Map<String, Object> listing = live ? ViewScope.PUBLIC.listing(w) : Map.of();
                o.put("name", listing.getOrDefault("name", String.valueOf(a.world())));
                o.put("live", live);
                o.put("players", live ? listing.get("players") : null);
                o.put("full", live && full(w, capacity.fullAt(r.key())));
                o.put("tickMs", w != null && w.tickMs() > 0 ? w.tickMs() : null);
                o.put("tick", live ? tick(w.ticksKept()) : null);
                String link = link(a.world());
                o.put("link", link);
                o.put("browser", play != null && link != null);
                out.add(o);
            }
        }
        return out;
    }

    /** World {@code number}'s link URL ({@link WorldLinks}); null for none. */
    public @Nullable String link(int number) {
        return links == null ? null : links.url(number);
    }

    @GetMapping("/api/realms/players")
    ResponseEntity<Map<String, Map<String, Object>>> players() {
        return ResponseEntity.ok()
                .cacheControl(CacheControl.noStore())
                .header(SharedCache.HEADER, SharedCache.keep(SHARED_S))
                .body(realmPlayers());
    }

    /** The {@code /api/realms/players} answer now. */
    public Map<String, Map<String, Object>> realmPlayers() {
        Map<String, Map<String, Object>> out = new LinkedHashMap<>();
        for (MapSettings.Realm r : settings.realms()) {
            out.put(r.key(), answer(r));
        }
        return out;
    }

    /** Whether the players in {@code w}, every one the feed sends, are {@code fullAt} or more. */
    static boolean full(FeedWorld w, int fullAt) {
        return w.count("players") >= fullAt;
    }

    /** The realm's answer, made again once its tick has passed since the last. */
    private Map<String, Object> answer(MapSettings.Realm realm) {
        Map<Integer, FeedWorld> byNumber = byNumber();
        int tickMs = Integer.MAX_VALUE;
        for (MapSettings.FeedAddress a : realm.worlds()) {
            FeedWorld w = byNumber.get(a.world());
            if (w != null && w.tickMs() > 0) {
                tickMs = Math.min(tickMs, w.tickMs());
            }
        }
        long ttl = (tickMs == Integer.MAX_VALUE ? DEFAULT_TICK_MS : tickMs) * 1_000_000L;
        long now = System.nanoTime();
        return answers.compute(realm.key(), (k, was) -> was != null && now - was.atNanos() < ttl
                        ? was
                        : new Answer(now, body(realm, byNumber)))
                .body();
    }

    private Map<String, Object> body(MapSettings.Realm realm, Map<Integer, FeedWorld> byNumber) {
        Seen seen = seen(realm, byNumber);
        long[] box = shots.computeIfAbsent(realm.key(), this::shot)
                .box(shot(System.currentTimeMillis(), settings.realms().indexOf(realm), settings.realms().size()),
                        seen.at());
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("world", seen.world());
        o.put("box", box);
        o.put("players", inBox(seen.at(), box));
        o.put("count", seen.count());
        RealmCard3d cards = cards3d.getIfAvailable();
        o.put("frame", cards == null ? null : cards.frameNow(realm.key()));
        return Collections.unmodifiableMap(o);
    }

    /** Where the realm's shot looks now: its busiest live world, as the shot's answer takes it, and that world's players. */
    Seen seen(MapSettings.Realm realm) {
        return seen(realm, byNumber());
    }

    /** World {@code number}'s feed; null for none. */
    @Nullable FeedWorld feed(int number) {
        return byNumber().get(number);
    }

    private Seen seen(MapSettings.Realm realm, Map<Integer, FeedWorld> byNumber) {
        List<Integer> worlds = new ArrayList<>();
        List<Integer> players = new ArrayList<>();
        List<FeedWorld> feeds = new ArrayList<>();
        Integer count = null;
        for (MapSettings.FeedAddress a : realm.worlds()) {
            FeedWorld w = byNumber.get(a.world());
            if (w == null) {
                continue;
            }
            synchronized (w) {
                if (!w.live()) {
                    continue;
                }
                int n = ViewScope.PUBLIC.listing(w).get("players") instanceof Integer i ? i : 0;
                count = (count == null ? 0 : count) + n;
                worlds.add(a.world());
                players.add(n);
                feeds.add(w);
            }
        }
        Integer world = busiest(worlds, players, shown.get(realm.key()));
        if (world == null) {
            shown.remove(realm.key());
            return new Seen(null, new long[0], count);
        }
        shown.put(realm.key(), world);
        List<Long> here = new ArrayList<>();
        FeedWorld w = feeds.get(worlds.indexOf(world));
        synchronized (w) {
            for (long k : w.keys("players")) {
                List<@Nullable Object> row = w.row("players", k);
                List<@Nullable Object> visible = row == null ? null : ViewScope.PUBLIC.row("players", row);
                if (visible != null && visible.get(X) instanceof Long x && visible.get(Z) instanceof Long z) {
                    here.add(x);
                    here.add(z);
                }
            }
        }
        return new Seen(world, here.stream().mapToLong(Long::longValue).toArray(), count);
    }

    /**
     * The world of {@code worlds} (live, in the realm's order, with the {@code players} the public count shows) the
     * realm's shot shows: {@code shown}, the one it showed last, while it has players and the busiest (the first on a
     * tie) has no more than {@link #SWITCH_MARGIN} times as many; else the busiest. Null for no world.
     */
    static @Nullable Integer busiest(List<Integer> worlds, List<Integer> players, @Nullable Integer shown) {
        int best = -1;
        for (int i = 0; i < worlds.size(); i++) {
            if (best < 0 || players.get(i) > players.get(best)) {
                best = i;
            }
        }
        if (best < 0) {
            return null;
        }
        int was = shown == null ? -1 : worlds.indexOf(shown);
        if (was >= 0 && players.get(was) > 0 && players.get(best) <= players.get(was) * SWITCH_MARGIN) {
            return shown;
        }
        return worlds.get(best);
    }

    /**
     * The shot (over {@link RealmShot#SHOT_MS}) at wall-clock {@code nowMs} of the realm {@code index}th of {@code
     * realms}: each realm's shots begin a share of a shot after the one before it, so the cards change one at a time.
     */
    static long shot(long nowMs, int index, int realms) {
        return Math.floorDiv(nowMs + RealmShot.SHOT_MS * Math.max(index, 0) / Math.max(realms, 1), RealmShot.SHOT_MS);
    }

    /** The positions ({@code x, z} pairs) inside {@code box} ({@code x0, z0, x1, z1}), both corners in. */
    static List<Long> inBox(long[] at, long[] box) {
        List<Long> out = new ArrayList<>();
        for (int i = 0; i + 1 < at.length; i += 2) {
            long x = at[i];
            long z = at[i + 1];
            if (x >= box[0] && z >= box[1] && x <= box[2] && z <= box[3]) {
                out.add(x);
                out.add(z);
            }
        }
        return out;
    }

    private Map<Integer, FeedWorld> byNumber() {
        Map<Integer, FeedWorld> out = new LinkedHashMap<>();
        for (FeedWorld w : hub.worlds()) {
            out.put(w.number(), w);
        }
        return out;
    }

    /** The ticks' median and 95th percentile time on the game thread, ms to a tenth; null for none. */
    static @Nullable Map<String, Object> tick(List<WorldWire.TickTime> ticks) {
        if (ticks.isEmpty()) {
            return null;
        }
        long[] us = ticks.stream().mapToLong(WorldWire.TickTime::micros).toArray();
        Arrays.sort(us);
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("p50Ms", tenths(us[(us.length - 1) / 2]));
        o.put("p95Ms", tenths(us[(int) Math.ceil(0.95 * us.length) - 1]));
        return o;
    }

    private static double tenths(long micros) {
        return Math.round(micros / 100.0) / 10.0;
    }
}
