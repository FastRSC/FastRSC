package openrsc.maprender.bake;

import com.openrsc.client.entityhandling.EntityHandler;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.BitSet;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import openrsc.bot.render.Overhead;
import openrsc.bot.render.WorldRenderer;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.WorldProfile;
import openrsc.gamedata.defs.BoundaryLocs;
import openrsc.gamedata.defs.SceneryLocs;
import openrsc.gamedata.landscape.LandscapeSource;
import orsc.graphics.three.Buildings;
import orsc.graphics.three.RSModel;

/**
 * A realm as the client draws it, {@value #SPAN} by {@value #SPAN} sectors at a time: the land, walls and roofs of its
 * landscape, the scenery and boundaries of its locs as a caller says they stand now ({@link #change}), and the
 * players, NPCs, ground items, projectiles and teleport bubbles a caller adds. Positions are the server's
 * tiles, {@code z} within its floor ({@code 0} to {@code 943}); world units are 128 a tile, {@code y} up.
 *
 * <p>A building with a player or NPC indoors is drawn open, as the client draws it for a player inside
 * ({@link Buildings}); every other building keeps its roof.
 *
 * <p>Not safe for use by two threads at once.
 */
public final class RealmScene implements AutoCloseable {

    /** The sectors a side the scene holds at a time: the one {@link #show} names and those round it. */
    public static final int SPAN = 3;

    private static final int SECTOR = 48;
    private static final int TILE = 128;
    private static final int FLOOR_HEIGHT = 944;

    private final WorldRenderer renderer;
    private final LandscapeSource landscape;
    private final List<SceneryLocs.Loc> scenery = new ArrayList<>();
    private final List<BoundaryLocs.Loc> boundaries = new ArrayList<>();
    /** The locs' scenery placed, by tile, and their boundaries, by edge ({@link #key}). */
    private final Map<Long, Placed> booted = new HashMap<>();
    /** What {@link #change} placed, and the locs' models it took out. */
    private final List<RSModel> added = new ArrayList<>();

    private final List<RSModel> hidden = new ArrayList<>();
    /** The tiles whose items' lift the changes set, each with the lift it had before, in the order set. */
    private final List<Lift> lifted = new ArrayList<>();

    private List<Change> changes = List.of();
    /** The buildings the players and NPCs added stand in, by {@link Buildings}' ids. */
    private final BitSet occupied = new BitSet();

    private Buildings buildings;
    private int floor = -1;
    private int originX;
    private int originZ;

    /**
     * The realm {@code world} of {@code conf}, its own landscape and scenery, drawn with {@code defs} into images of
     * {@code width} by {@code height} pixels. {@code defs} may be shared with other scenes.
     */
    public RealmScene(EntityHandler defs, ServerConf conf, WorldProfile world, int width, int height)
            throws IOException {
        for (Path p : world.sceneryLocs(conf)) {
            scenery.addAll(SceneryLocs.load(p));
        }
        for (Path p : world.boundaryLocs(conf)) {
            boundaries.addAll(BoundaryLocs.load(p));
        }
        this.landscape = world.openLandscape(conf);
        try {
            this.renderer = new WorldRenderer(defs, width, height, SPAN);
            LandscapeSectorProvider provider = new LandscapeSectorProvider(landscape);
            provider.setStripping(false);
            renderer.setSectorProvider(provider);
            renderer.loadModels();
        } catch (RuntimeException e) {
            landscape.close();
            throw e;
        }
    }

    /**
     * A place whose scenery, or boundary, is not the one the realm's locs put there: {@code id} what stands there now,
     * facing {@code direction}, or -1 for the locs' one gone. {@code y} is the server's, its floor in it, as the locs'.
     */
    public record Change(boolean boundary, int id, int x, int y, int direction) {}

    /**
     * Holds the sectors round the one with tile {@code x, z} of {@code floor}, its locs' scenery and boundaries placed,
     * and none of the entities added before; nothing is loaded again while they are the ones held, and the {@link
     * #change}s made hold until another region is loaded.
     */
    public void show(int floor, int x, int z) {
        int ox = (Math.floorDiv(x, SECTOR) - 1) * SECTOR;
        int oz = (Math.floorDiv(z, SECTOR) - 1) * SECTOR;
        renderer.clearEntities();
        occupied.clear();
        if (floor == this.floor && ox == originX && oz == originZ) {
            return;
        }
        // Held only once whole: a show that throws leaves none held, and the next loads again.
        this.floor = -1;
        buildings = null;
        booted.clear();
        added.clear();
        hidden.clear();
        lifted.clear();
        changes = List.of();
        // The client numbers the sector at the server's tile 0, 0 as 48 across and 37 down, and loads from the sector
        // before the one nearest the tile it is given.
        renderer.loadRegion((ox / SECTOR + 49) * SECTOR + 23, (oz / SECTOR + 38) * SECTOR + 23, floor);
        for (SceneryLocs.Loc loc : scenery) {
            int y = loc.pos().y();
            if (Math.floorDiv(y, FLOOR_HEIGHT) != floor) {
                continue;
            }
            int lx = loc.pos().x() - ox;
            int lz = Math.floorMod(y, FLOOR_HEIGHT) - oz;
            if (inWindow(lx, lz)) {
                renderer.world().registerObjectDir(lx, lz, loc.direction());
                renderer.world().addGameObject_UpdateCollisionMap(lx, lz, loc.id(), false);
                put(
                        key(false, lx, lz, 0),
                        loc.id(),
                        loc.direction(),
                        renderer.placeObjectClient(loc.id(), lx, lz, loc.direction()));
            }
        }
        for (BoundaryLocs.Loc loc : boundaries) {
            int y = loc.pos().y();
            if (Math.floorDiv(y, FLOOR_HEIGHT) != floor) {
                continue;
            }
            int lx = loc.pos().x() - ox;
            int lz = Math.floorMod(y, FLOOR_HEIGHT) - oz;
            if (inWindow(lx, lz)) {
                put(
                        key(true, lx, lz, loc.direction()),
                        loc.id(),
                        loc.direction(),
                        renderer.placeBoundaryClient(loc.id(), lx, lz, loc.direction()));
            }
        }
        buildings = new Buildings(renderer.world(), floor);
        this.floor = floor;
        this.originX = ox;
        this.originZ = oz;
    }

    /**
     * Makes {@code now} the places that differ from the locs, read as the 3D map reads the live scenery
     * (viewer/src/sceneryOverlay.ts): any change on a tile takes the locs' object there away, and a boundary change the
     * locs' boundary on its edge; an object beats a removal, the first listed winning; one that names the locs' own
     * object, facing its way, changes nothing. What stands there now is put in as the client puts in an object it is
     * sent (PacketHandler.java:1741-1795 at 273e630b6). The changes made before are undone first.
     */
    public void change(List<Change> now) {
        if (now.equals(changes)) {
            return;
        }
        for (RSModel m : added) {
            renderer.removeModel(m);
        }
        added.clear();
        for (RSModel m : hidden) {
            renderer.addModel(m);
        }
        hidden.clear();
        for (Lift l : lifted.reversed()) {
            renderer.itemLift(l.lx(), l.lz(), l.before());
        }
        lifted.clear();
        changes = List.copyOf(now);
        if (floor < 0) {
            return;
        }
        Map<Long, Change> overrides = new LinkedHashMap<>();
        for (Change c : changes) {
            int lx = c.x() - originX;
            int lz = Math.floorMod(c.y(), FLOOR_HEIGHT) - originZ;
            if (Math.floorDiv(c.y(), FLOOR_HEIGHT) != floor || !inWindow(lx, lz)) {
                continue;
            }
            long k = key(c.boundary(), lx, lz, c.boundary() ? c.direction() : 0);
            Change held = overrides.get(k);
            if (held == null || (held.id() < 0 && c.id() >= 0)) {
                overrides.put(k, c);
            }
        }
        for (Map.Entry<Long, Change> e : overrides.entrySet()) {
            Change c = e.getValue();
            int dir = c.direction() & 7;
            Placed b = booted.get(e.getKey());
            if (b != null ? b.id() == c.id() && (c.boundary() || (b.direction() & 7) == dir) : c.id() < 0) {
                continue;
            }
            if (b != null) {
                renderer.removeModel(b.model());
                hidden.add(b.model());
            }
            if (c.id() >= 0) {
                int lx = c.x() - originX;
                int lz = Math.floorMod(c.y(), FLOOR_HEIGHT) - originZ;
                if (!c.boundary()) {
                    lifted.add(new Lift(lx, lz, renderer.itemLift(lx, lz)));
                }
                RSModel m = c.boundary()
                        ? renderer.placeBoundaryClient(c.id(), lx, lz, dir)
                        : renderer.placeObjectClient(c.id(), lx, lz, dir);
                if (m != null) {
                    added.add(m);
                }
                if (!c.boundary()) {
                    var def = renderer.defs().getObjectDef(c.id());
                    renderer.itemLift(lx, lz, def == null ? null : def.getGroundItemVar());
                }
            } else if (!c.boundary()) {
                int lx = c.x() - originX;
                int lz = Math.floorMod(c.y(), FLOOR_HEIGHT) - originZ;
                lifted.add(new Lift(lx, lz, renderer.itemLift(lx, lz)));
                renderer.itemLift(lx, lz, null);
            }
        }
    }

    /** A tile's items' lift before a change set it. */
    private record Lift(int lx, int lz, Integer before) {}

    /** A locs' object placed: its id, its direction and its model. */
    private record Placed(int id, int direction, RSModel model) {}

    private void put(long key, int id, int direction, RSModel model) {
        if (model != null) {
            booted.putIfAbsent(key, new Placed(id, direction, model));
        }
    }

    private static long key(boolean boundary, int lx, int lz, int direction) {
        return ((boundary ? 1L : 0L) << 40) | ((long) lx << 24) | ((long) lz << 8) | (direction & 0xFF);
    }

    /** Whether tile {@code x, z} is in the sectors held; false before the first {@link #show}. */
    public boolean holds(int x, int z) {
        return floor >= 0 && inWindow(x - originX, z - originZ);
    }

    /** The height of the ground at world units {@code x, z}, as the client has it; 0 outside the sectors held. */
    public int groundY(int x, int z) {
        int lx = x - originX * TILE;
        int lz = z - originZ * TILE;
        return holds(Math.floorDiv(x, TILE), Math.floorDiv(z, TILE)) ? renderer.elevation(lx, lz) : 0;
    }

    /** Adds a player standing on tile {@code x, z} as {@link WorldRenderer#addPlayer} does, when its tile is held. */
    public void addPlayer(int x, int z, int dir, int[] layers, int hair, int top, int bottom, int skin) {
        addPlayer(x * TILE + TILE / 2, z * TILE + TILE / 2, dir, 0, layers, hair, top, bottom, skin, Overhead.NONE);
    }

    /**
     * Adds a player at world units {@code x, z}, in the walk-cycle frame {@code stepFrame} picks and with {@code over}
     * over it, as {@link WorldRenderer#addPlayer} does, when the tile it stands on is held.
     */
    public void addPlayer(
            int x,
            int z,
            int dir,
            int stepFrame,
            int[] layers,
            int hair,
            int top,
            int bottom,
            int skin,
            Overhead over) {
        int tx = Math.floorDiv(x, TILE);
        int tz = Math.floorDiv(z, TILE);
        if (holds(tx, tz)) {
            renderer.addPlayer(
                    x - originX * TILE, z - originZ * TILE, dir, stepFrame, layers, hair, top, bottom, skin, over);
            occupy(tx - originX, tz - originZ);
        }
    }

    /** Adds NPC {@code id} standing on tile {@code x, z} as {@link WorldRenderer#addNpc} does, when its tile is held. */
    public void addNpc(int x, int z, int dir, int id) {
        addNpc(x * TILE + TILE / 2, z * TILE + TILE / 2, dir, 0, id, Overhead.NONE);
    }

    /**
     * Adds NPC {@code id} at world units {@code x, z} as {@link #addPlayer(int, int, int, int, int[], int, int, int, int,
     * Overhead)} a player, when the tile it stands on is held and the NPC is defined.
     */
    public void addNpc(int x, int z, int dir, int stepFrame, int id, Overhead over) {
        int tx = Math.floorDiv(x, TILE);
        int tz = Math.floorDiv(z, TILE);
        if (holds(tx, tz) && renderer.defs().getNpcDef(id) != null) {
            renderer.addNpc(x - originX * TILE, z - originZ * TILE, dir, stepFrame, id, over);
            occupy(tx - originX, tz - originZ);
        }
    }

    /**
     * Adds projectile sprite {@code sprite} flying from world units {@code fromX, fromZ} to {@code toX, toZ}, {@code
     * range} of its frames left, cast by NPC {@code casterNpcId} or a player (0), as {@link WorldRenderer#addProjectile}
     * does, when both ends' tiles are held.
     */
    public void addProjectile(int fromX, int fromZ, int toX, int toZ, int casterNpcId, int sprite, int range) {
        if (holds(Math.floorDiv(fromX, TILE), Math.floorDiv(fromZ, TILE))
                && holds(Math.floorDiv(toX, TILE), Math.floorDiv(toZ, TILE))) {
            renderer.addProjectile(
                    fromX - originX * TILE,
                    fromZ - originZ * TILE,
                    toX - originX * TILE,
                    toZ - originZ * TILE,
                    casterNpcId,
                    sprite,
                    range);
        }
    }

    /**
     * Adds a teleport bubble of {@code kind} on tile {@code x, z}, {@code time} frames in, as {@link
     * WorldRenderer#addTeleportBubble} does, when its tile is held.
     */
    public void addTeleportBubble(int x, int z, int kind, int time) {
        if (holds(x, z)) {
            renderer.addTeleportBubble(x - originX, z - originZ, kind, time);
        }
    }

    /** Sets the client's frame counter, which picks a fighter's frame of its stance ({@link WorldRenderer#setFrameCounter}). */
    public void setFrameCounter(int frameCounter) {
        renderer.setFrameCounter(frameCounter);
    }

    /** Adds ground item {@code id} as {@link WorldRenderer#addItem} does, when its tile is held. */
    public void addItem(int x, int z, int id) {
        if (holds(x, z)) {
            renderer.addItem(x - originX, z - originZ, id);
        }
    }

    /**
     * The scene looking at world units {@code x, y, z} from {@code distance} along the view, at {@code pitch1024} and
     * {@code yaw1024} in 1024ths of a turn, {@code scale} 256ths of a pixel a world unit with no perspective (0 for
     * the client's perspective), what nothing drew filled with {@code background}.
     */
    public BufferedImage render(
            int x, int y, int z, int pitch1024, int yaw1024, int distance, int scale, int background) {
        renderer.setOrthographic(scale);
        renderer.setBackground(background);
        for (int b = occupied.nextSetBit(0); b >= 0; b = occupied.nextSetBit(b + 1)) {
            buildings.open(b);
        }
        try {
            return renderer.renderLookingAt(x - originX * TILE, y, z - originZ * TILE, pitch1024, yaw1024, distance);
        } finally {
            if (buildings != null) {
                buildings.closeAll();
            }
        }
    }

    private void occupy(int lx, int lz) {
        int b = buildings == null ? -1 : buildings.indoorsAt(lx, lz);
        if (b >= 0) {
            occupied.set(b);
        }
    }

    @Override
    public void close() {
        landscape.close();
    }

    private static boolean inWindow(int lx, int lz) {
        return lx >= 0 && lx < SPAN * SECTOR && lz >= 0 && lz < SPAN * SECTOR;
    }
}
