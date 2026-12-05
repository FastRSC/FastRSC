package openrsc.maprender.bake;

import com.openrsc.client.entityhandling.EntityHandler;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.BitSet;
import java.util.List;
import openrsc.bot.render.WorldRenderer;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.WorldProfile;
import openrsc.gamedata.defs.SceneryLocs;
import openrsc.gamedata.landscape.LandscapeSource;
import orsc.graphics.three.Buildings;

/**
 * A realm as the client draws it, {@value #SPAN} by {@value #SPAN} sectors at a time: the land, walls and roofs of its
 * landscape, the scenery of its locs, and the players, NPCs and ground items a caller adds. Positions are the server's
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
     * Holds the sectors round the one with tile {@code x, z} of {@code floor}, its scenery placed, and none of the
     * entities added before; nothing is loaded again while they are the ones held.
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
                renderer.placeObjectClient(loc.id(), lx, lz, loc.direction());
            }
        }
        buildings = new Buildings(renderer.world(), floor);
        this.floor = floor;
        this.originX = ox;
        this.originZ = oz;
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

    /** Adds a player as {@link WorldRenderer#addPlayer} does, when its tile is held. */
    public void addPlayer(int x, int z, int dir, int[] layers, int hair, int top, int bottom, int skin) {
        if (holds(x, z)) {
            renderer.addPlayer(x - originX, z - originZ, dir, layers, hair, top, bottom, skin);
            occupy(x - originX, z - originZ);
        }
    }

    /** Adds NPC {@code id} as {@link WorldRenderer#addNpc} does, when its tile is held and the NPC is defined. */
    public void addNpc(int x, int z, int dir, int id) {
        if (holds(x, z) && renderer.defs().getNpcDef(id) != null) {
            renderer.addNpc(x - originX, z - originZ, dir, id);
            occupy(x - originX, z - originZ);
        }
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
