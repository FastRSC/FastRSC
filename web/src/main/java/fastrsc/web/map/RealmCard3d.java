package fastrsc.web.map;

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
 *       realm's busiest world in turn, or a spot of its land while no one is about). A frame is drawn once, at its first
 *       request, for every caller, and may be kept for good by anyone: its address is its own.
 *   <li>{@code GET /api/realms/{key}/card.jpg?v=n}: a link's preview, frame {@code n}'s image, kept for good by anyone
 *       as {@code card3d/n.jpg} is, for {@code n} one of {@code n - 1} to {@code n + 1} of now. Without {@code v}, or for
 *       any other, the frame of now, kept for one {@link #FRAME_MS}: a preview asked for again long after its page was
 *       read still shows the realm. {@link RealmCard}'s 2D image while the realm's inputs are not all there or its
 *       frame fails.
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
    private final RealmCard flat;
    private final Map<String, Realm> realms = new ConcurrentHashMap<>();
    /** Held while a frame is drawn: one at a time, which bounds the CPU the cards take. */
    private final Object drawing = new Object();

    RealmCard3d(MapSettings settings, WorldsEndpoint worlds, RealmCard flat) {
        this.settings = settings;
        this.worlds = worlds;
        this.flat = flat;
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
            return flat.card(key);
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

    /** One realm's card: its renderer, the crowd shown and its last frames. */
    private final class Realm {

        private final MapSettings.Realm settings;
        private final CardRender.@Nullable Inputs inputs;
        /** Guards the renderer's reading: asking whether there is one never waits on a frame being drawn. */
        private final Object reading = new Object();
        private @Nullable CardRender render;
        /** When the inputs were last found unreadable; 0 before. */
        private long failedMs;
        private @Nullable RealmShot shot;
        private @Nullable Crowd crowd;
        private final Map<Long, CompletableFuture<byte @Nullable []>> frames = new ConcurrentHashMap<>();

        Realm(MapSettings.Realm settings) {
            this.settings = settings;
            MapSettings.BakeInputs b = settings.bake();
            this.inputs = CardRender.Inputs.of(b.dataRoot(), b.realmConf(), b.clientCache());
            if (inputs == null) {
                LOG.info("{}'s card stays flat: its data_root, conf or client_cache is not set or not there",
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
                        LOG.warn("{}'s card inputs unread: its card stays flat", settings.key(), e);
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
                Crowd c = crowd(r, n / ANGLES_PER_CROWD, angles);
                CardAngle angle = angles.get(Math.floorMod(n, ANGLES_PER_CROWD));
                FeedWorld w = c.world() == null ? null : worlds.feed(c.world());
                List<CardRender.Mob> mobs = w == null ? List.of() : mobs(w);
                List<RealmScene.Change> scenery = w == null ? List.of() : scenery(w);
                return CardEncoder.jpeg(r.draw(c.camera(), angle, mobs, scenery), QUALITY);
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

        /** Crowd {@code number}: found at its first frame, the same place and camera for the rest of its frames. */
        private Crowd crowd(CardRender r, long number, List<CardAngle> angles) {
            if (crowd != null && crowd.number() == number) {
                return crowd;
            }
            WorldsEndpoint.Seen seen = worlds.seen(settings);
            if (shot == null) {
                shot = worlds.shot(settings.key());
            }
            long[] box = shot.box(number, seen.at());
            int floor = (int) Math.floorDiv(box[1], CollisionMap.FLOOR_HEIGHT);
            long base = (long) floor * CollisionMap.FLOOR_HEIGHT;
            List<Long> in = WorldsEndpoint.inBox(seen.at(), box);
            long[] local = new long[in.size()];
            for (int i = 0; i + 1 < local.length; i += 2) {
                local[i] = in.get(i);
                local[i + 1] = in.get(i + 1) - base;
            }
            CardCamera camera = CardCamera.ofCrowd(local, floor, (box[0] + box[2] + 1) / 2.0,
                    (box[1] + box[3] + 1) / 2.0 - base, angles, WIDTH, HEIGHT, (x, z) -> r.standAt(floor, x, z));
            crowd = new Crowd(number, seen.world(), camera);
            return crowd;
        }
    }

    /** The players, NPCs and ground items of {@code w} that the public map shows. */
    static List<CardRender.Mob> mobs(FeedWorld w) {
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
                    out.add(new CardRender.Mob(kind, id, x.intValue(), z.intValue(), dir, look));
                }
            }
        }
        return out;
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
