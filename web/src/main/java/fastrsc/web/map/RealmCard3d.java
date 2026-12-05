package fastrsc.web.map;

import fastrsc.web.map.card3d.CardAngle;
import fastrsc.web.map.card3d.CardBake;
import fastrsc.web.map.card3d.CardCamera;
import fastrsc.web.map.card3d.CardComposer;
import fastrsc.web.map.card3d.CardEncoder;
import fastrsc.web.map.card3d.CardSprites;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;
import openrsc.gamedata.world.CollisionMap;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.http.CacheControl;
import org.springframework.http.MediaType;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.RestController;

/**
 * A realm's card in 3D, as the 3D map draws its crowd ({@link CardComposer}), {@value #WIDTH} by {@value #HEIGHT} px,
 * from the realm's card bake ({@code <bake_dir>/card3d/}, tools/realm3d) and the world feed:
 *
 * <ul>
 *   <li>{@code GET /api/realms/{key}/card3d/{n}.jpg}: frame {@code n}, the {@code n}th {@link #FRAME_MS} of the realm's
 *       clock ({@link #frame}), one of {@code n - 1} to {@code n + 1} of now; any other is 404. A frame shows the realm's
 *       crowd of the moment from one of the bake's angles: each crowd is shown from {@link #ANGLES_PER_CROWD} angles in
 *       turn, the angles taken round the bake's list, then the next crowd ({@link RealmShot}, the busiest places of
 *       the realm's busiest world in turn, or a spot of its land while no one is about). A frame is made once, at its
 *       first request, for every caller, and may be kept for good by anyone: its address is its own.
 *   <li>{@code GET /api/realms/{key}/card.jpg}: the frame of now, for a link's preview (its {@code ?v=} the caller's),
 *       kept for {@link RealmCard#KEEP_MS} by anyone; {@link RealmCard}'s 2D image while the realm has no card bake or
 *       its frame fails.
 * </ul>
 *
 * Nothing is drawn while no one asks: a realm's bake is read when first asked about, its sprites at its first frame,
 * and both kept. The bake named in {@code card3d/current} is looked at again once a {@link #RECHECK_MS}, so a card bake
 * shipped after the website started is taken up without a restart.
 */
@RestController
public class RealmCard3d {

    private static final Logger LOG = LoggerFactory.getLogger(RealmCard3d.class);

    public static final int WIDTH = 1200;
    public static final int HEIGHT = 630;
    public static final long FRAME_MS = 5000;
    public static final int ANGLES_PER_CROWD = 3;
    static final float QUALITY = 0.85f;
    /**
     * The bake's decoded tiles kept per realm while a frame is drawn: a frame's at the finest level, about a dozen. They
     * are dropped once it is drawn: the next frame is of another angle, and an angle comes back only for another crowd.
     */
    static final int KEPT_TILES = 16;
    /** The frames kept per realm: the one before now, now's and the next. */
    static final int KEPT_FRAMES = 3;
    static final long RECHECK_MS = 60_000;

    private final MapSettings settings;
    private final WorldsEndpoint worlds;
    private final RealmAddresses addresses;
    private final RealmCard flat;
    private final Map<String, Realm> realms = new ConcurrentHashMap<>();

    RealmCard3d(MapSettings settings, WorldsEndpoint worlds, RealmAddresses addresses, RealmCard flat) {
        this.settings = settings;
        this.worlds = worlds;
        this.addresses = addresses;
        this.flat = flat;
    }

    /**
     * Frame {@code n} of the realm {@code index}th of {@code realms} at wall-clock {@code nowMs}: each realm's frames
     * begin a share of a frame after the one before it, so the cards change one at a time.
     */
    public static long frame(long nowMs, int index, int realms) {
        return Math.floorDiv(nowMs + FRAME_MS * Math.max(index, 0) / Math.max(realms, 1), FRAME_MS);
    }

    /** The realm's frame now; null while it has no card bake. */
    public @Nullable Long frameNow(String key) {
        Realm r = realm(key);
        return r == null || r.loaded() == null ? null : frameOf(key, System.currentTimeMillis());
    }

    /** Whether the realm has a card bake that goes with its map's. */
    public boolean has(String key) {
        Realm r = realm(key);
        return r != null && r.loaded() != null;
    }

    private long frameOf(String key, long nowMs) {
        List<MapSettings.Realm> all = settings.realms();
        int index = 0;
        for (int i = 0; i < all.size(); i++) {
            if (all.get(i).key().equals(key)) {
                index = i;
            }
        }
        return frame(nowMs, index, all.size());
    }

    @GetMapping("/api/realms/{key}/card3d/{n}.jpg")
    ResponseEntity<byte[]> frame(@PathVariable String key, @PathVariable long n) {
        Realm r = realm(key);
        if (r == null || r.loaded() == null) {
            return ResponseEntity.notFound().build();
        }
        long now = frameOf(key, System.currentTimeMillis());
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
    ResponseEntity<byte[]> card(@PathVariable String key) {
        if (settings.realms().stream().noneMatch(r -> r.key().equals(key))) {
            return ResponseEntity.notFound().build();
        }
        Realm r = realm(key);
        byte[] jpg = r == null || r.loaded() == null ? null : r.frame(frameOf(key, System.currentTimeMillis()));
        if (jpg == null) {
            return flat.card(key);
        }
        return ResponseEntity.ok()
                .contentType(MediaType.IMAGE_JPEG)
                .cacheControl(CacheControl.maxAge(RealmCard.KEEP_MS, TimeUnit.MILLISECONDS).cachePublic())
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

    /** What a realm's frames are drawn from: its bake, read when first asked about, and its sprites, at its first frame. */
    private static final class Loaded {
        final CardBake bake;
        final Path world3d;
        private @Nullable CardComposer composer;

        Loaded(CardBake bake, Path world3d) {
            this.bake = bake;
            this.world3d = world3d;
        }

        CardBake bake() {
            return bake;
        }

        CardComposer composer() throws IOException {
            if (composer == null) {
                composer = new CardComposer(bake, new CardSprites(world3d));
            }
            return composer;
        }
    }

    /** The crowd a run of frames shows: its world (null while none is live) and the camera on it, in bake {@code of}. */
    private record Crowd(Loaded of, long number, @Nullable Integer world, CardCamera camera) {}

    /** One realm's card: its bake, the crowd shown and its last frames. */
    private final class Realm {

        private final MapSettings.Realm settings;
        /** Guards the bake: looking at {@code current} never waits on a frame being drawn. */
        private final Object looking = new Object();
        private @Nullable Loaded loaded;
        /** The bake {@code current} named when last looked at, and when; null before the first look. */
        private @Nullable String named;
        private long lookedMs;
        private @Nullable RealmShot shot;
        private @Nullable Crowd crowd;
        private final Map<Long, CompletableFuture<byte @Nullable []>> frames = new ConcurrentHashMap<>();

        Realm(MapSettings.Realm settings) {
            this.settings = settings;
        }

        /**
         * The bake {@code current} names and its composer, read when it names another; null for none, or one made from
         * another map bake.
         */
        @Nullable Loaded loaded() {
            synchronized (looking) {
                long now = System.currentTimeMillis();
                if (named == null || now - lookedMs >= RECHECK_MS) {
                    lookedMs = now;
                    String name = current();
                    if (!name.equals(named)) {
                        named = name;
                        loaded = name.isEmpty() ? null : load(name);
                        frames.clear();
                    }
                }
                return loaded;
            }
        }

        /** The name in {@code card3d/current}; empty for none. */
        private String current() {
            try {
                Path current = settings.bakeDir().resolve("card3d").resolve("current");
                return Files.isRegularFile(current) ? Files.readString(current).strip() : "";
            } catch (IOException e) {
                LOG.warn("{}'s card bake unread: its cards stay flat", settings.key(), e);
                return "";
            }
        }

        private @Nullable Loaded load(String name) {
            try {
                Path dir = settings.bakeDir().resolve("card3d").resolve(name);
                CardBake bake = new CardBake(dir, KEPT_TILES);
                RealmAddress a = addresses.of(settings.key());
                if (!bake.mapHash().equals(a.tree().hash())) {
                    LOG.warn("{}'s card bake {} is of map bake {}, not {}: its cards stay flat", settings.key(), dir,
                            bake.mapHash(), a.tree().hash());
                    return null;
                }
                LOG.info("{}'s card bake {}", settings.key(), dir);
                return new Loaded(bake, a.tree().files().resolve("api/world3d"));
            } catch (IOException | RuntimeException e) {
                LOG.warn("{}'s card bake unread: its cards stay flat", settings.key(), e);
                return null;
            }
        }

        /** Frame {@code n}, made once for every caller; null where it cannot be drawn. */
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

        private synchronized byte @Nullable [] draw(long n) throws IOException {
            Loaded l = loaded();
            if (l == null) {
                return null;
            }
            List<CardAngle> angles = angles(l.bake(), n);
            Crowd c = crowd(l, n / ANGLES_PER_CROWD, angles);
            if (c == null) {
                return null;
            }
            CardAngle angle = angles.get(Math.floorMod(n, ANGLES_PER_CROWD));
            if (!l.bake().has(c.camera().floor(), angle)) {
                return null;
            }
            FeedWorld w = c.world() == null ? null : worlds.feed(c.world());
            List<CardComposer.Mob> mobs = w == null ? List.of() : mobs(w);
            try {
                return CardEncoder.jpeg(l.composer().compose(c.camera(), angle, mobs, WIDTH, HEIGHT, null), QUALITY);
            } finally {
                l.bake().forget();
            }
        }

        /** The angles of frame {@code n}'s crowd: the bake's, {@link #ANGLES_PER_CROWD} at a time, round its list. */
        private List<CardAngle> angles(CardBake bake, long n) {
            List<CardAngle> all = bake.angles();
            long first = Math.floorDiv(n, ANGLES_PER_CROWD) * ANGLES_PER_CROWD;
            List<CardAngle> out = new ArrayList<>();
            for (int k = 0; k < ANGLES_PER_CROWD; k++) {
                out.add(all.get(Math.floorMod(first + k, all.size())));
            }
            return out;
        }

        /** Crowd {@code number}: found at its first frame, the same place and camera for the rest of its frames. */
        private @Nullable Crowd crowd(Loaded l, long number, List<CardAngle> angles) throws IOException {
            if (crowd != null && crowd.of() == l && crowd.number() == number) {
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
            CardBake bake = l.bake();
            CardCamera camera = CardCamera.ofCrowd(local, floor, (box[0] + box[2] + 1) / 2.0,
                    (box[1] + box[3] + 1) / 2.0 - base, angles, WIDTH, HEIGHT, (x, z) -> {
                        try {
                            return bake.standAt(floor, x, z);
                        } catch (IOException e) {
                            throw new IllegalStateException(e);
                        }
                    });
            crowd = new Crowd(l, number, seen.world(), camera);
            return crowd;
        }
    }

    /** The players, NPCs and ground items of {@code w} that the public map shows. */
    static List<CardComposer.Mob> mobs(FeedWorld w) {
        List<CardComposer.Mob> out = new ArrayList<>();
        synchronized (w) {
            for (String cls : WorldWire.MOBS) {
                CardComposer.Kind kind = switch (cls) {
                    case "players" -> CardComposer.Kind.PLAYER;
                    case "npcs" -> CardComposer.Kind.NPC;
                    default -> CardComposer.Kind.ITEM;
                };
                for (long k : w.keys(cls)) {
                    List<@Nullable Object> row = w.row(cls, k);
                    List<@Nullable Object> v = row == null ? null : ViewScope.PUBLIC.row(cls, row);
                    if (v == null || !(at(v, WorldWire.X) instanceof Long x) || !(at(v, WorldWire.Z) instanceof Long z)) {
                        continue;
                    }
                    int id = at(v, WorldWire.ID) instanceof Long i ? i.intValue() : 0;
                    int dir = at(v, WorldWire.DIR) instanceof Long d ? d.intValue() : -1;
                    boolean fighting = at(v, WorldWire.IN_COMBAT) instanceof Long c && c != 0;
                    String look = at(v, WorldWire.LOOK) instanceof String s ? s : null;
                    out.add(new CardComposer.Mob(kind, id, x.intValue(), z.intValue(), dir, look, fighting));
                }
            }
        }
        return out;
    }

    private static @Nullable Object at(List<@Nullable Object> row, int col) {
        return col < row.size() ? row.get(col) : null;
    }
}
