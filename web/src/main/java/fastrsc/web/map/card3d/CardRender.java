package fastrsc.web.map.card3d;

import com.openrsc.client.entityhandling.EntityHandler;
import fastrsc.server.GameServer;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Month;
import java.time.ZoneId;
import java.time.ZonedDateTime;
import java.util.List;
import java.util.Map;
import openrsc.bot.render.MobGait;
import openrsc.bot.render.Overhead;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.WorldProfile;
import openrsc.maprender.bake.RealmScene;
import org.jspecify.annotations.Nullable;
import orsc.Config;

/**
 * A realm's cards as the game client draws its world: the land, scenery and crowd round the camera ({@link RealmScene},
 * the client's own software renderer), with the definitions the realm's conf gives the client, seen from a {@link
 * CardAngle} with no perspective. Not safe for use by two threads at once.
 */
public final class CardRender implements AutoCloseable {

    /**
     * A player, NPC or ground item on tile {@code x, z} ({@code z} absolute), facing {@code dir}; {@code look} a player's
     * worn layers and colours. A player or NPC stands at world units {@code unitX, unitZ} ({@code unitZ} absolute; a
     * tile's centre is {@code tile * 128 + 64}), on its way between tiles while it walks, in the walk-cycle frame its
     * {@code stepFrame} picks ({@link MobGait}) moved on {@code phase} quarters of the cycle, in a stride while it is
     * {@code walking} ({@link #drawnStep}), with {@code over} drawn over it.
     */
    public record Mob(Kind kind, int id, int x, int z, int dir, @Nullable String look, int unitX, int unitZ, int stepFrame,
            Overhead over, int phase, boolean walking) {

        /** One in the walk-cycle frame its {@code stepFrame} picks, as the client draws it. */
        public Mob(Kind kind, int id, int x, int z, int dir, @Nullable String look, int unitX, int unitZ, int stepFrame,
                Overhead over) {
            this(kind, id, x, z, dir, look, unitX, unitZ, stepFrame, over, 0, false);
        }

        /** One standing at its tile's centre, in its first walk-cycle frame, with nothing over it. */
        public Mob(Kind kind, int id, int x, int z, int dir, @Nullable String look) {
            this(kind, id, x, z, dir, look, x * TILE + TILE / 2, z * TILE + TILE / 2, 0, Overhead.NONE);
        }
    }

    /**
     * The step frame a mob is drawn with, whose walk-cycle frame is {@code WALK[step / quarter % 4]} with {@code WALK}
     * {0, 1, 2, 1} (mudclient.java:398, 6404, 6656), {@code quarter} 6 for a player and an NPC's walk model: the client's
     * {@code stepFrame} moved on {@code phase} quarters, and a mob that is {@code walking} drawn in the cycle's third
     * quarter for its first, whose frame 0 is the one a mob that never walked stands in: a walker is in frame 1 or 2,
     * each half the time. The client draws every mob that set out on the same frame in the same stride, so a crowd
     * walking together reads as standing in a still; the cards spread the crowd's strides and never draw a walker in the
     * standing frame.
     */
    public static int drawnStep(int stepFrame, int quarter, int phase, boolean walking) {
        int q = Math.max(1, quarter);
        int at = Math.floorMod(stepFrame / q + phase, 4);
        if (walking && at == 0) {
            at = 2;
        }
        return at * q;
    }

    /**
     * A projectile of sprite {@code sprite} flying from world units {@code fromX, fromZ} to {@code toX, toZ} ({@code z}
     * absolute), {@code range} of its frames left, cast by NPC {@code casterNpcId} or by a player (0).
     */
    public record Shot(int fromX, int fromZ, int toX, int toZ, int casterNpcId, int sprite, int range) {}

    /** A teleport bubble of {@code kind} (0 a teleport, 1 a telegrab) on tile {@code x, z} ({@code z} absolute), {@code time} frames in. */
    public record Bubble(int x, int z, int kind, int time) {}

    /** A tile's world units. */
    static final int TILE = 128;

    public enum Kind {
        PLAYER,
        NPC,
        ITEM
    }

    /** What nothing is drawn at, beyond the realm's land. */
    static final int BACKDROP = 0x10101A;
    /**
     * How far back along the view the camera stands, in world units: in front of all a card shows, whose ground lies
     * within half a card's height of the look point.
     */
    static final int DISTANCE = 8000;

    /** What a realm's cards are drawn from: its data root, its conf there and the client's {@code Cache} folder. */
    public record Inputs(Path dataRoot, Path realmConf, Path clientCache) {

        /** These, each resolved; null where one is not given or not there. */
        public static @Nullable Inputs of(@Nullable Path dataRoot, @Nullable Path realmConf, @Nullable Path clientCache) {
            if (dataRoot == null || realmConf == null || clientCache == null) {
                return null;
            }
            Path conf = realmConf.isAbsolute() ? realmConf : dataRoot.resolve(realmConf);
            if (!Files.isDirectory(dataRoot.resolve("conf/server"))
                    || !Files.isRegularFile(conf)
                    || !Files.isRegularFile(clientCache.resolve("video/models.orsc"))) {
                return null;
            }
            return new Inputs(dataRoot, conf, clientCache);
        }

        /**
         * The client's definitions for the realm, its sprites among them: as the server's config packet sets every
         * flag the client reads them by from the realm's conf (ServerConfigs.frame, the pride month as of {@code now}),
         * and its members' items as a members' world's.
         */
        public EntityHandler defs(ZonedDateTime now) throws IOException {
            ServerConfig c = ConfigParser.parse(GameServer.confs(dataRoot, realmConf.toString(), Map.of()), dataRoot,
                    realmConf.getFileName().toString());
            Config k = new Config(clientCache.toString());
            k.S_WANT_CUSTOM_SPRITES = c.custom().wantCustomSprites();
            k.S_SPAWN_AUCTION_NPCS = c.custom().spawnAuctionNpcs();
            k.S_WANT_BANK_NOTES = c.bank().wantBankNotes();
            k.S_RIGHT_CLICK_BANK = c.bank().rightClickBank();
            k.S_RIGHT_CLICK_TRADE = c.bank().rightClickTrade();
            k.S_WANT_EQUIPMENT_TAB = c.custom().wantEquipmentTab();
            k.S_WANT_LEFTCLICK_WEBS = c.custom().wantLeftclickWebs();
            k.S_BATCH_PROGRESSION = c.custom().batchProgression();
            k.S_WANT_CUSTOM_LANDSCAPE = c.custom().wantCustomLandscape();
            k.S_SHOW_UNIDENTIFIED_HERB_NAMES = c.custom().showUnidentifiedHerbNames();
            k.S_IMPROVED_ITEM_OBJECT_NAMES = c.custom().improvedItemObjectNames();
            k.S_WANT_EXTENDED_CATS_BEHAVIOR = c.events().wantExtendedCatsBehavior();
            k.S_WANT_CERT_AS_NOTES = c.bank().wantCertAsNotes();
            k.S_WANT_OPENPK_POINTS = c.custom().wantOpenpkPoints();
            k.S_ALLOW_BEARDED_LADIES = c.client().allowBeardedLadies();
            k.S_PRIDE_MONTH = c.events().prideMonth() && now.getMonth() == Month.JUNE;
            k.S_WANT_FIXED_OVERHEAD_CHAT = c.custom().fixOverheadChat();
            return new EntityHandler(k, c.game().memberWorld());
        }

        /** {@link #defs(ZonedDateTime)} now, in the system's zone, as the server decides its pride month at boot. */
        public EntityHandler defs() throws IOException {
            return defs(ZonedDateTime.now(ZoneId.systemDefault()));
        }

        ServerConf serverConf() {
            return ServerConf.at(dataRoot.resolve("conf/server"));
        }

        WorldProfile world() throws IOException {
            return WorldProfile.fromConfFile(realmConf);
        }
    }

    private final RealmScene scene;
    private final EntityHandler defs;
    private final int width;
    private final int height;

    /** Cards of {@code w} by {@code h} px of the realm {@code in} names, drawn with {@code defs}. */
    public CardRender(Inputs in, EntityHandler defs, int w, int h) throws IOException {
        this.defs = defs;
        this.scene = new RealmScene(defs, in.serverConf(), in.world(), w, h);
        this.width = w;
        this.height = h;
    }

    /** The height things stand at on tile {@code x, z} of {@code floor}, in world units up. */
    public double standAt(int floor, int x, int z) {
        scene.show(floor, x, z);
        return scene.groundY(x * 128 + 64, z * 128 + 64);
    }

    /** {@link #draw(CardCamera, CardAngle, List, List, List, List, int)} with no projectile and no teleport bubble. */
    public BufferedImage draw(
            CardCamera cam, CardAngle angle, List<Mob> mobs, List<RealmScene.Change> scenery, int frameCounter) {
        return draw(cam, angle, mobs, scenery, List.of(), List.of(), frameCounter);
    }

    /**
     * The card of {@code mobs}, {@code shots} and {@code bubbles} that {@code cam} sees from {@code angle}, the realm's
     * scenery and boundaries as {@code scenery} says they stand now ({@link RealmScene#change}), the client's frame
     * counter at {@code frameCounter}.
     */
    public BufferedImage draw(
            CardCamera cam,
            CardAngle angle,
            List<Mob> mobs,
            List<RealmScene.Change> scenery,
            List<Shot> shots,
            List<Bubble> bubbles,
            int frameCounter) {
        int floor = cam.floor();
        scene.show(floor, (int) Math.floor(cam.x()), (int) Math.floor(cam.z()));
        scene.change(scenery);
        scene.setFrameCounter(frameCounter);
        long base = (long) floor * CardCamera.FLOOR_HEIGHT;
        for (Mob m : mobs) {
            if (m.z() < base || m.z() >= base + CardCamera.FLOOR_HEIGHT) {
                continue;
            }
            int z = (int) (m.z() - base);
            int unitZ = (int) (m.unitZ() - base * TILE);
            int dir = m.dir() >= 0 && m.dir() <= 9 ? m.dir() : 0;
            switch (m.kind()) {
                case PLAYER -> player(m, unitZ, dir);
                case NPC -> scene.addNpc(m.unitX(), unitZ, dir, drawnStep(m.stepFrame(), npcQuarter(m.id()), m.phase(),
                        m.walking()), m.id(), m.over());
                case ITEM -> scene.addItem(m.x(), z, m.id());
            }
        }
        long baseUnits = base * TILE;
        for (Shot s : shots) {
            long fz = s.fromZ() - baseUnits;
            long tz = s.toZ() - baseUnits;
            if (fz >= 0 && fz < CardCamera.FLOOR_HEIGHT * TILE && tz >= 0 && tz < CardCamera.FLOOR_HEIGHT * TILE) {
                scene.addProjectile(s.fromX(), (int) fz, s.toX(), (int) tz, s.casterNpcId(), s.sprite(), s.range());
            }
        }
        for (Bubble b : bubbles) {
            if (b.z() >= base && b.z() < base + CardCamera.FLOOR_HEIGHT) {
                scene.addTeleportBubble(b.x(), (int) (b.z() - base), b.kind(), b.time());
            }
        }
        int scale = (int) Math.round(height * 256 / (cam.zoom() * 128));
        return scene.render((int) Math.round(cam.x() * 128), (int) Math.round(cam.y()),
                (int) Math.round(cam.z() * 128), angle.pitch1024(), angle.yaw1024(), DISTANCE, scale, BACKDROP);
    }

    public int width() {
        return width;
    }

    public int height() {
        return height;
    }

    /** A player of {@code look} {@code "<12 layers>|<hair>,<top>,<bottom>,<skin>"}; one without a look is not drawn. */
    private void player(Mob m, int unitZ, int dir) {
        if (m.look() == null || m.look().isEmpty()) {
            return;
        }
        String[] halves = m.look().split("\\|", -1);
        String[] ls = halves[0].split(",");
        int[] layers = new int[12];
        for (int i = 0; i < layers.length && i < ls.length; i++) {
            layers[i] = parse(ls[i]);
        }
        String[] cs = halves.length > 1 ? halves[1].split(",") : new String[0];
        int step = drawnStep(m.stepFrame(), PLAYER_QUARTER, m.phase(), m.walking());
        scene.addPlayer(m.unitX(), unitZ, dir, step, layers, colour(cs, 0), colour(cs, 1), colour(cs, 2),
                colour(cs, 3), m.over());
    }

    /** A player's client frames to each quarter of its walk cycle (mudclient.java:6656). */
    public static final int PLAYER_QUARTER = 6;

    /** An NPC's client frames to each quarter of its walk cycle: its walk model (mudclient.java:6404). */
    private int npcQuarter(int id) {
        var def = defs.getNpcDef(id);
        return def == null ? 1 : def.getWalkModel();
    }

    private static int colour(String[] cs, int i) {
        return i < cs.length ? parse(cs[i]) : 0;
    }

    private static int parse(String s) {
        try {
            return Integer.parseInt(s.trim());
        } catch (NumberFormatException e) {
            return 0;
        }
    }

    @Override
    public void close() {
        scene.close();
    }
}
