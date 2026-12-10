package fastrsc.web.map;

import fastrsc.map.PublicScope;
import fastrsc.map.FeedWorld;
import fastrsc.map.ViewScope;
import com.openrsc.client.entityhandling.EntityHandler;
import fastrsc.web.map.card3d.CardAngle;
import fastrsc.web.map.card3d.CardCamera;
import fastrsc.web.map.card3d.CardEncoder;
import fastrsc.web.map.card3d.CardRender;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;
import openrsc.bot.render.MobGait;
import openrsc.bot.render.Overhead;
import openrsc.bot.render.WorldRenderer;
import openrsc.gamedata.world.CollisionMap;
import openrsc.livemap.live.WorldWire;
import openrsc.maprender.bake.RealmScene;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.http.CacheControl;
import org.springframework.http.MediaType;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

/**
 * A realm's card in 3D, {@value #WIDTH} by {@value #HEIGHT} px, its crowd as the game client draws its world ({@link
 * CardRender}) from what the realm's bake is made from ({@link MapSettings.BakeInputs}: its data root, its conf and the
 * client's cache) and the world feed:
 *
 * <ul>
 *   <li>{@code GET /api/realms/{key}/card3d/{n}.jpg}: frame {@code n}, the {@code n}th {@link #FRAME_MS} of the
 *       realms' one clock ({@link #frame}), one of {@code n - 1} to {@code n + 1} of now; any other is 404. Every realm's
 *       frame {@code n} begins at once, so the cards change together. A frame shows the realm's
 *       crowd of the moment from one of {@link CardAngle#ALL}: each crowd is shown from {@link #ANGLES_PER_CROWD} angles
 *       in turn, the angles taken round the list, then the next crowd ({@link RealmShot}, the busiest places of the
 *       realm's busiest world in turn, or a spot of its land while no one is about), no two realms' crowds of a frame
 *       near each other ({@link CrowdsApart}). A frame is drawn once, at its first
 *       request, for every caller, and may be kept for good by anyone: its address is its own.
 *   <li>{@code GET /api/realms/{key}/card.jpg?v=n}: a link's preview, frame {@code n}'s image, kept for good by anyone
 *       as {@code card3d/n.jpg} is, for {@code n} one of {@code n - 1} to {@code n + 1} of now. Without {@code v}, or for
 *       any other, the frame of now, kept for one {@link #FRAME_MS}: a preview asked for again long after its page was
 *       read still shows the realm. 404 while the realm's inputs are not all there or its frame fails.
 * </ul>
 *
 * Nothing is drawn while no one asks: a realm's definitions, land and scenery are read when it is first asked about, and
 * kept; a realm whose inputs could not be read is tried again once a {@link #RETRY_MS}. Each realm draws with
 * definitions of its own, one frame at a time across the realms.
 */
@RestController
public class RealmCard3d {

    private static final Logger LOG = LoggerFactory.getLogger(RealmCard3d.class);

    public static final int WIDTH = 1200;
    public static final int HEIGHT = 630;
    public static final long FRAME_MS = 5000;
    public static final int ANGLES_PER_CROWD = 3;
    static final float QUALITY = 0.85f;
    /** The frames kept per realm: the one before now, now's and the next. */
    static final int KEPT_FRAMES = 3;
    static final long RETRY_MS = 60_000;

    private final MapSettings settings;
    private final WorldsEndpoint worlds;
    private final Map<String, Realm> realms = new ConcurrentHashMap<>();
    /** Held while a frame is drawn: one at a time, which bounds the CPU the cards take. */
    private final Object drawing = new Object();
    /** Each crowd's place for every realm, found together at the first frame of it any realm draws ({@link #plan}). */
    private final Map<Long, Map<String, Crowd>> plans = new java.util.HashMap<>();

    RealmCard3d(MapSettings settings, WorldsEndpoint worlds) {
        this.settings = settings;
        this.worlds = worlds;
    }

    /** The frame of wall-clock {@code nowMs}, every realm's. */
    public static long frame(long nowMs) {
        return Math.floorDiv(nowMs, FRAME_MS);
    }

    /** The realm's frame now; null while it has no 3D card. */
    public @Nullable Long frameNow(String key) {
        Realm r = realm(key);
        return r == null || r.render() == null ? null : frame(System.currentTimeMillis());
    }

    /**
     * Where the 3D map shows frame {@code n} of a realm's card: {@code world} the world its crowd is of (the realm's
     * first while none is live), {@code x, z} the tile the map's camera looks at on floor {@code floor} (z floor-local,
     * as the map's URL names them), {@code zoom} the tiles the card shows top to bottom, and the card's angle.
     */
    public record MapView(int world, double x, double z, int floor, double zoom, double yaw, double pitch) {}

    /** The 3D map's view of frame {@code n} of the realm's card; null while it has no 3D card or no world. */
    public @Nullable MapView mapView(String key, long n) {
        Realm r = realm(key);
        if (r == null || r.render() == null) {
            return null;
        }
        Crowd c = crowd(r, n / ANGLES_PER_CROWD);
        Integer world = c.world() != null
                ? c.world()
                : r.settings.worlds().isEmpty() ? null : r.settings.worlds().getFirst();
        if (world == null) {
            return null;
        }
        CardAngle angle = Realm.angles(n).get(Math.floorMod(n, ANGLES_PER_CROWD));
        double[] v = c.camera().mapView(angle, HEIGHT, HEIGHT);
        return new MapView(world, v[0], v[1], c.camera().floor(), v[2], angle.yaw(), angle.pitch());
    }

    /** Whether the realm has a 3D card: its inputs are there and were read. */
    public boolean has(String key) {
        Realm r = realm(key);
        return r != null && r.render() != null;
    }

    @GetMapping("/api/realms/{key}/card3d/{n}.jpg")
    ResponseEntity<byte[]> frame(@PathVariable String key, @PathVariable long n) {
        Realm r = realm(key);
        if (r == null || r.render() == null) {
            return ResponseEntity.notFound().build();
        }
        long now = frame(System.currentTimeMillis());
        if (n < now - 1 || n > now + 1) {
            return ResponseEntity.notFound().build();
        }
        byte[] jpg = r.frame(n);
        if (jpg == null) {
            return ResponseEntity.notFound().build();
        }
        return ResponseEntity.ok()
                .contentType(MediaType.IMAGE_JPEG)
                .cacheControl(CacheControl.maxAge(365, TimeUnit.DAYS).cachePublic().immutable())
                .body(jpg);
    }

    @GetMapping("/api/realms/{key}/card.jpg")
    ResponseEntity<byte[]> card(@PathVariable String key, @RequestParam(required = false) @Nullable Long v) {
        if (settings.realms().stream().noneMatch(r -> r.key().equals(key))) {
            return ResponseEntity.notFound().build();
        }
        Realm r = realm(key);
        long now = frame(System.currentTimeMillis());
        boolean exact = v != null && v >= now - 1 && v <= now + 1;
        byte[] jpg = r == null || r.render() == null ? null : r.frame(exact ? v : now);
        if (jpg == null) {
            return ResponseEntity.notFound().build();
        }
        return ResponseEntity.ok()
                .contentType(MediaType.IMAGE_JPEG)
                .cacheControl(exact
                        ? CacheControl.maxAge(365, TimeUnit.DAYS).cachePublic().immutable()
                        : CacheControl.maxAge(FRAME_MS, TimeUnit.MILLISECONDS).cachePublic())
                .body(jpg);
    }

    private @Nullable Realm realm(String key) {
        for (MapSettings.Realm r : settings.realms()) {
            if (r.key().equals(key)) {
                return realms.computeIfAbsent(key, k -> new Realm(r));
            }
        }
        return null;
    }

    /** The crowd a run of frames shows: its world (null while none is live) and the camera on it. */
    private record Crowd(long number, @Nullable Integer world, CardCamera camera) {}

    /** One realm's card: its renderer, its shot and its last frames. */
    private final class Realm {

        private final MapSettings.Realm settings;
        private final CardRender.@Nullable Inputs inputs;
        /** Guards the renderer's reading: asking whether there is one never waits on a frame being drawn. */
        private final Object reading = new Object();
        private @Nullable CardRender render;
        /** When the inputs were last found unreadable; 0 before. */
        private long failedMs;
        private @Nullable RealmShot shot;
        private final Map<Long, CompletableFuture<byte @Nullable []>> frames = new ConcurrentHashMap<>();

        Realm(MapSettings.Realm settings) {
            this.settings = settings;
            MapSettings.BakeInputs b = settings.bake();
            this.inputs = CardRender.Inputs.of(b.dataRoot(), b.realmConf(), b.clientCache());
            if (inputs == null) {
                LOG.info("{} has no card: its data_root, conf or client_cache is not set or not there",
                        settings.key());
            }
        }

        /** The realm's renderer, read at the first call; null while its inputs are missing or unreadable. */
        @Nullable CardRender render() {
            if (inputs == null) {
                return null;
            }
            synchronized (reading) {
                long now = System.currentTimeMillis();
                if (render == null && (failedMs == 0 || now - failedMs >= RETRY_MS)) {
                    try {
                        EntityHandler defs = inputs.defs();
                        render = new CardRender(inputs, defs, WIDTH, HEIGHT);
                        LOG.info("{}'s card drawn from {}", settings.key(), inputs);
                    } catch (IOException | RuntimeException e) {
                        failedMs = now;
                        LOG.warn("{}'s card inputs unread: it has no card", settings.key(), e);
                    }
                }
                return render;
            }
        }

        /** Frame {@code n}, drawn once for every caller; null where it cannot be drawn. */
        byte @Nullable [] frame(long n) {
            CompletableFuture<byte @Nullable []> mine = new CompletableFuture<>();
            CompletableFuture<byte @Nullable []> f = frames.putIfAbsent(n, mine);
            if (f == null) {
                f = mine;
                try {
                    mine.complete(draw(n));
                } catch (IOException | RuntimeException e) {
                    LOG.warn("{}'s card frame {} not drawn", settings.key(), n, e);
                    mine.complete(null);
                }
                frames.keySet().removeIf(k -> k <= n - KEPT_FRAMES || k > n + KEPT_FRAMES);
            }
            return f.join();
        }

        private byte @Nullable [] draw(long n) throws IOException {
            CardRender r = render();
            if (r == null) {
                return null;
            }
            synchronized (drawing) {
                List<CardAngle> angles = angles(n);
                Crowd c = crowd(this, n / ANGLES_PER_CROWD);
                CardAngle angle = angles.get(Math.floorMod(n, ANGLES_PER_CROWD));
                FeedWorld w = c.world() == null ? null : worlds.feed(c.world());
                long now = System.currentTimeMillis();
                List<CardRender.Mob> mobs = List.of();
                List<RealmScene.Change> scenery = List.of();
                List<CardRender.Shot> shots = List.of();
                List<CardRender.Bubble> bubbles = List.of();
                if (w != null) {
                    // One reading of the world, so a projectile's ends are where its mobs are drawn.
                    synchronized (w) {
                        mobs = mobs(w, now);
                        scenery = scenery(w);
                        shots = shots(w, now);
                        bubbles = bubbles(w, now);
                    }
                }
                int frameCounter = Math.floorMod(Math.floorDiv(now, MobGait.FRAME_MS), Integer.MAX_VALUE);
                return CardEncoder.jpeg(
                        r.draw(c.camera(), angle, mobs, scenery, shots, bubbles, frameCounter), QUALITY);
            }
        }

        /** The angles of frame {@code n}'s crowd: {@link #ANGLES_PER_CROWD} at a time, round {@link CardAngle#ALL}. */
        private static List<CardAngle> angles(long n) {
            List<CardAngle> all = CardAngle.ALL;
            long first = Math.floorDiv(n, ANGLES_PER_CROWD) * ANGLES_PER_CROWD;
            List<CardAngle> out = new ArrayList<>();
            for (int k = 0; k < ANGLES_PER_CROWD; k++) {
                out.add(all.get(Math.floorMod(first + k, all.size())));
            }
            return out;
        }

        /** The realm's shot, made at its first crowd. */
        RealmShot shot() {
            if (shot == null) {
                shot = worlds.shot(settings.key());
            }
            return shot;
        }
    }

    /** Crowd {@code number} of {@code realm}: its place as {@link #plan} found it, the same for all its frames. */
    private Crowd crowd(Realm realm, long number) {
        synchronized (plans) {
            Map<String, Crowd> plan = plans.get(number);
            if (plan == null || !plan.containsKey(realm.settings.key())) {
                plan = plan(number, plan == null ? Map.of() : plan);
                plans.put(number, plan);
                plans.keySet().removeIf(k -> k < number - KEPT_FRAMES || k > number + KEPT_FRAMES);
            }
            return plan.get(realm.settings.key());
        }
    }

    /**
     * Crowd {@code number}'s place for every realm with a card, found together so no two cards of a frame show places
     * near each other and none looks at the hidden area or the wilderness ({@link #pickApart}), a different realm first
     * at each crowd. The crowds of {@code fixed}, found before a realm's card could be drawn, are kept and picked first.
     */
    private Map<String, Crowd> plan(long number, Map<String, Crowd> fixed) {
        List<Realm> withCards = new ArrayList<>();
        for (MapSettings.Realm s : settings.realms()) {
            Realm r = realm(s.key());
            if (r != null && !fixed.containsKey(s.key()) && r.render() != null) {
                withCards.add(r);
            }
        }
        Map<String, Crowd> out = new java.util.HashMap<>(fixed);
        if (withCards.isEmpty()) {
            return out;
        }
        java.util.Collections.rotate(withCards, -Math.floorMod(number, withCards.size()));
        List<WorldsEndpoint.Seen> seen = new ArrayList<>();
        List<RealmShot> shots = new ArrayList<>();
        List<long[]> at = new ArrayList<>();
        for (Realm r : withCards) {
            WorldsEndpoint.Seen s = worlds.seen(r.settings);
            seen.add(s);
            shots.add(r.shot());
            at.add(s.at());
        }
        List<double[]> taken = fixed.values().stream().map(c -> at(c.camera())).toList();
        List<RealmShot.Choice> picks = pickApart(number, shots, at, taken);
        for (int i = 0; i < withCards.size(); i++) {
            Realm r = withCards.get(i);
            out.put(r.settings.key(), place(r, number, picks.get(i).box(), seen.get(i)));
        }
        return out;
    }

    /**
     * Crowd {@code number}'s place for each of {@code shots}, in turn, its players at the same index of {@code at}: its
     * shot's first choice ({@link RealmShot#choices}) whose camera's focus is not near one of {@code taken} nor of a pick
     * before it ({@link CrowdsApart}), each pick taken by its shot. A choice whose focus is a tile the public is sent
     * nothing on is passed over, but for the last, the fallback, which lies outside.
     */
    static List<RealmShot.Choice> pickApart(long number, List<RealmShot> shots, List<long[]> at, List<double[]> taken) {
        List<List<RealmShot.Choice>> choices = new ArrayList<>();
        List<List<double[]>> places = new ArrayList<>();
        for (double[] t : taken) {
            places.add(List.of(t));
        }
        for (int i = 0; i < shots.size(); i++) {
            List<RealmShot.Choice> offered = shots.get(i).choices(number, at.get(i));
            List<RealmShot.Choice> mine = new ArrayList<>();
            List<double[]> foci = new ArrayList<>();
            for (int k = 0; k < offered.size(); k++) {
                double[] focus = focus(number, offered.get(k).box(), at.get(i));
                if (k < offered.size() - 1 && hidden(focus)) {
                    continue;
                }
                mine.add(offered.get(k));
                foci.add(focus);
            }
            choices.add(mine);
            places.add(foci);
        }
        int[] picks = CrowdsApart.pick(places);
        List<RealmShot.Choice> out = new ArrayList<>();
        for (int i = 0; i < shots.size(); i++) {
            RealmShot.Choice c = choices.get(i).get(picks[taken.size() + i]);
            shots.get(i).take(number, c);
            out.add(c);
        }
        return out;
    }

    /** The tile {@code x, z} (z absolute) crowd {@code number}'s camera on the players at {@code at} in {@code box} looks at. */
    static double[] focus(long number, long[] box, long[] at) {
        return at(camera(box, at, Realm.angles(number * ANGLES_PER_CROWD), (x, z) -> 0));
    }

    /** Whether a camera's focus ({@link #at}) is on a tile the public is sent nothing on ({@link PublicScope#hiddenTile}). */
    static boolean hidden(double[] focus) {
        return PublicScope.hiddenTile((long) Math.floor(focus[0]), (long) Math.floor(focus[1]));
    }

    /** The tile {@code x, z} (z absolute) a camera looks at. */
    private static double[] at(CardCamera c) {
        return new double[] {c.x(), c.z() + (double) c.floor() * CollisionMap.FLOOR_HEIGHT};
    }

    /** {@code realm}'s crowd {@code number} in {@code box}: the camera on its players there. */
    private Crowd place(Realm realm, long number, long[] box, WorldsEndpoint.Seen seen) {
        CardRender r = realm.render();
        int floor = (int) Math.floorDiv(box[1], CollisionMap.FLOOR_HEIGHT);
        CardCamera.StandHeight stand = r == null ? (x, z) -> 0 : (x, z) -> r.standAt(floor, x, z);
        return new Crowd(number, seen.world(), camera(box, seen.at(), Realm.angles(number * ANGLES_PER_CROWD), stand));
    }

    /**
     * The camera on the players at {@code at} in {@code box}, standing where {@code stand} has the ground; on the box's
     * middle where the crowd's own would be a tile the public is sent nothing on.
     */
    private static CardCamera camera(long[] box, long[] at, List<CardAngle> angles, CardCamera.StandHeight stand) {
        int floor = (int) Math.floorDiv(box[1], CollisionMap.FLOOR_HEIGHT);
        long base = (long) floor * CollisionMap.FLOOR_HEIGHT;
        List<Long> in = WorldsEndpoint.inBox(at, box);
        long[] local = new long[in.size()];
        for (int i = 0; i + 1 < local.length; i += 2) {
            local[i] = in.get(i);
            local[i + 1] = in.get(i + 1) - base;
        }
        double cx = (box[0] + box[2] + 1) / 2.0;
        double cz = (box[1] + box[3] + 1) / 2.0 - base;
        CardCamera c = CardCamera.ofCrowd(local, floor, cx, cz, angles, WIDTH, HEIGHT, stand);
        return hidden(at(c))
                ? new CardCamera(cx, cz, floor, stand.at((int) Math.floor(cx), (int) Math.floor(cz)), c.zoom())
                : c;
    }

    /**
     * The players, NPCs and ground items of {@code w} that the public map shows, as the public's game client has them at
     * wall-clock {@code nowMs}: a player or NPC where its walk has brought it ({@link FeedWorld#gait}), facing the way
     * it walks or was last sent, with what the client still shows over it ({@link #overhead}).
     */
    static List<CardRender.Mob> mobs(FeedWorld w, long nowMs) {
        List<CardRender.Mob> out = new ArrayList<>();
        synchronized (w) {
            for (String cls : WorldWire.MOBS) {
                CardRender.Kind kind = switch (cls) {
                    case "players" -> CardRender.Kind.PLAYER;
                    case "npcs" -> CardRender.Kind.NPC;
                    default -> CardRender.Kind.ITEM;
                };
                for (long k : w.keys(cls)) {
                    List<@Nullable Object> row = w.row(cls, k);
                    List<@Nullable Object> v = row == null ? null : ViewScope.PUBLIC.row(cls, row);
                    if (v == null || !(at(v, WorldWire.X) instanceof Long x) || !(at(v, WorldWire.Z) instanceof Long z)) {
                        continue;
                    }
                    int id = at(v, WorldWire.ID) instanceof Long i ? i.intValue() : 0;
                    int dir = at(v, WorldWire.DIR) instanceof Long d ? d.intValue() : -1;
                    String look = at(v, WorldWire.LOOK) instanceof String s ? s : null;
                    FeedWorld.Walked walked = kind == CardRender.Kind.ITEM ? null : w.gait(cls, k, nowMs);
                    if (walked == null) {
                        out.add(new CardRender.Mob(kind, id, x.intValue(), z.intValue(), dir, look));
                        continue;
                    }
                    MobGait g = walked.gait();
                    int tx = Math.floorDiv(g.x(), FeedWorld.TILE_UNITS);
                    int tz = Math.floorDiv(g.z(), FeedWorld.TILE_UNITS);
                    boolean walking = g.x() != tx * FeedWorld.TILE_UNITS + FeedWorld.TILE_UNITS / 2
                            || g.z() != tz * FeedWorld.TILE_UNITS + FeedWorld.TILE_UNITS / 2
                            || (walked.movedMs() != Long.MIN_VALUE && nowMs - walked.movedMs() < TILE_WALK_MS);
                    out.add(new CardRender.Mob(kind, id, tx, tz, g.direction(), look, g.x(), g.z(), g.stepFrame(),
                            overhead(w, kind, v, walked, nowMs), phase(cls, k), walking));
                }
            }
        }
        return out;
    }

    /** How long the client takes to walk a tile: 32 frames of 4 units (Config.java:58). */
    static final long TILE_WALK_MS = FeedWorld.TILE_UNITS / 4 * MobGait.FRAME_MS;

    /**
     * The quarter of the walk cycle the cards move the mob of {@code cls} at {@code key} on ({@link CardRender#drawnStep}):
     * the same at every frame, and spread over the four for a crowd.
     */
    static int phase(String cls, long key) {
        long h = (key + cls.hashCode()) * 0x9E3779B97F4A7C15L;
        return (int) (h >>> 62);
    }

    /**
     * How many client frames a line over a head and an action bubble show, and a hits bar and a hit splat after a hit:
     * a line's and a bubble's timers start at 150 (PacketHandler.java:1896, 2614, 2644, 2666), the combat timer at 200
     * (PacketHandler.java:1916, 2686), each counted down a frame at a time (mudclient.java:11831-11841), the bar drawn
     * while the combat timer runs and the splat while it is above 150 (mudclient.java:6795-6823).
     */
    static final int LINE_FRAMES = 150;
    static final int BAR_FRAMES = 200;
    static final int SPLAT_FRAMES = 50;

    /**
     * What the public's game client still draws over the mob of public row {@code v}, walking as {@code walked}, at
     * wall-clock {@code nowMs}: its line over its head and its action bubble while their timers run, its hits bar as of
     * its last hit for a while after it and that hit's splat for the first of it, each timed from when the frame of its
     * tick was read, none from before the client held the mob; and a player's skull.
     */
    static Overhead overhead(
            FeedWorld w, CardRender.Kind kind, List<@Nullable Object> v, FeedWorld.Walked walked, long nowMs) {
        long since = walked.since();
        String message = at(v, WorldWire.MSG) instanceof String m && !m.isEmpty()
                        && shown(w, at(v, WorldWire.MSG_TICK), since, nowMs, LINE_FRAMES)
                ? m
                : null;
        int bubble = kind == CardRender.Kind.PLAYER && at(v, WorldWire.BUBBLE) instanceof Long b && b >= 0
                        && shown(w, at(v, WorldWire.BUBBLE_TICK), since, nowMs, LINE_FRAMES)
                ? b.intValue()
                : -1;
        int bar = -1;
        int damage = -1;
        if (shown(w, at(v, WorldWire.DMG_TICK), since, nowMs, BAR_FRAMES)) {
            bar = walked.hitBar();
            if (at(v, WorldWire.DMG) instanceof Long d
                    && shown(w, at(v, WorldWire.DMG_TICK), since, nowMs, SPLAT_FRAMES)) {
                damage = d.intValue();
            }
        }
        int skull = kind == CardRender.Kind.PLAYER && at(v, WorldWire.SKULLED) instanceof Long k && k > 0 ? k.intValue() : 0;
        return new Overhead(message, bubble, bar, damage, skull);
    }

    /**
     * The projectiles of {@code w} in flight at wall-clock {@code nowMs}, as the public's game client flies them: each
     * between a caster and a victim the public map shows, from where each's walk has brought it, with the frames left of
     * its flight from when the frame of its tick was read; none from or at a mob the client did not yet hold then.
     */
    static List<CardRender.Shot> shots(FeedWorld w, long nowMs) {
        List<CardRender.Shot> out = new ArrayList<>();
        synchronized (w) {
            // The client holds one projectile a caster, a new one replacing it (PacketHandler.java:1919-1936, 2688-2705).
            Map<List<Object>, FeedWorld.Seen<WorldWire.Projectile>> latest = new java.util.LinkedHashMap<>();
            for (FeedWorld.Seen<WorldWire.Projectile> s : w.recentProjectiles()) {
                latest.remove(List.of(s.event().fromNpc(), s.event().from()));
                latest.put(List.of(s.event().fromNpc(), s.event().from()), s);
            }
            for (FeedWorld.Seen<WorldWire.Projectile> s : latest.values()) {
                long flown = Math.floorDiv(nowMs, MobGait.FRAME_MS) - Math.floorDiv(s.readMs(), MobGait.FRAME_MS);
                if (flown < 0 || flown >= WorldRenderer.PROJECTILE_FRAMES) {
                    continue;
                }
                WorldWire.Projectile p = s.event();
                int[] from = end(w, p.fromNpc(), p.from(), s.tick(), nowMs);
                int[] to = end(w, p.toNpc(), p.to(), s.tick(), nowMs);
                if (from != null && to != null) {
                    out.add(new CardRender.Shot(from[0], from[1], to[0], to[1], p.fromNpc() ? from[2] : 0,
                            (int) p.type(), WorldRenderer.PROJECTILE_FRAMES - (int) flown));
                }
            }
        }
        return out;
    }

    /**
     * Where the mob of {@code key} stands at {@code nowMs}, in world units, and its id: null where the public map does
     * not show it, or showed it only after {@code tick}.
     */
    private static int @Nullable [] end(FeedWorld w, boolean npc, long key, long tick, long nowMs) {
        String cls = npc ? "npcs" : "players";
        List<@Nullable Object> row = w.row(cls, key);
        List<@Nullable Object> v = row == null ? null : ViewScope.PUBLIC.row(cls, row);
        FeedWorld.Walked walked = v == null ? null : w.gait(cls, key, nowMs);
        if (walked == null || tick < walked.since()) {
            return null;
        }
        int id = at(v, WorldWire.ID) instanceof Long i ? i.intValue() : 0;
        return new int[] {walked.gait().x(), walked.gait().z(), id};
    }

    /** The frames the game's client shows a teleport bubble: from 0 to 50 (mudclient.java:12329-12341). */
    static final int BUBBLE_FRAMES = 51;

    /**
     * The teleport bubbles of {@code w} still shown at wall-clock {@code nowMs}, as the public map is sent them ({@link
     * ViewScope#bubble}, a bubble's records of one tick, tile and kind together), each with its frames shown from when
     * the frame of its tick was read.
     */
    static List<CardRender.Bubble> bubbles(FeedWorld w, long nowMs) {
        Map<List<Long>, List<WorldWire.Bubble>> records = new java.util.LinkedHashMap<>();
        Map<List<Long>, Long> read = new java.util.HashMap<>();
        synchronized (w) {
            for (FeedWorld.Seen<WorldWire.Bubble> s : w.recentBubbles()) {
                WorldWire.Bubble b = s.event();
                List<Long> k = List.of(s.tick(), b.x(), b.z(), b.kind());
                records.computeIfAbsent(k, x -> new ArrayList<>()).add(b);
                read.putIfAbsent(k, s.readMs());
            }
        }
        List<CardRender.Bubble> out = new ArrayList<>();
        for (Map.Entry<List<Long>, List<WorldWire.Bubble>> e : records.entrySet()) {
            long shown = Math.floorDiv(nowMs, MobGait.FRAME_MS) - Math.floorDiv(read.get(e.getKey()), MobGait.FRAME_MS);
            WorldWire.Bubble b = shown < 0 || shown >= BUBBLE_FRAMES ? null : ViewScope.PUBLIC.bubble(e.getValue());
            if (b != null) {
                out.add(new CardRender.Bubble((int) b.x(), (int) b.z(), (int) b.kind(), (int) shown));
            }
        }
        return out;
    }

    /**
     * Whether something of tick {@code tick}, not before {@code since}, still shows {@code frames} client frames from
     * when its frame was read.
     */
    private static boolean shown(FeedWorld w, @Nullable Object tick, long since, long nowMs, int frames) {
        if (!(tick instanceof Long t) || t < since) {
            return false;
        }
        Long read = w.readAt(t);
        return read != null
                && Math.floorDiv(nowMs, MobGait.FRAME_MS) - Math.floorDiv(read, MobGait.FRAME_MS) < frames;
    }

    /**
     * The places of {@code w} whose scenery or boundary is not the one the world booted with, as the public map has them
     * ({@link WorldWire#SCENERY}): its id now, or -1 for the booted one gone.
     */
    static List<RealmScene.Change> scenery(FeedWorld w) {
        List<RealmScene.Change> out = new ArrayList<>();
        synchronized (w) {
            for (String cls : WorldWire.SCENERY) {
                for (long k : w.keys(cls)) {
                    List<@Nullable Object> row = w.row(cls, k);
                    List<@Nullable Object> v = row == null ? null : ViewScope.PUBLIC.row(cls, row);
                    if (v == null || !(at(v, WorldWire.ID) instanceof Long id) || !(at(v, WorldWire.X) instanceof Long x)
                            || !(at(v, WorldWire.Z) instanceof Long z)) {
                        continue;
                    }
                    int dir = at(v, WorldWire.DIR) instanceof Long d ? d.intValue() : 0;
                    out.add(new RealmScene.Change(cls.equals("walls"), id.intValue(), x.intValue(), z.intValue(), dir));
                }
            }
        }
        return out;
    }

    private static @Nullable Object at(List<@Nullable Object> row, int col) {
        return col < row.size() ? row.get(col) : null;
    }
}
