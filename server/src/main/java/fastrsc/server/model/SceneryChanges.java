package fastrsc.server.model;

import fastrsc.world.defs.BoundaryDef;
import fastrsc.world.defs.SceneryDef;
import fastrsc.world.spawn.SceneryLoc;
import java.util.List;
import java.util.Set;

/**
 * {@code World.registerGameObject} and {@code unregisterGameObject} (World.java:498-582, :783-847): an
 * object into or out of its region and the digest's ledger, and its collision onto or off the tiles.
 * The view sees an object leave through its {@code removed} flag.
 */
public final class SceneryChanges {

    /** {@code Constants.objectsProjectileClipAllowed} (constants/Constants.java:93-96). */
    private static final Set<String> CLIP_ALLOWED = Set.of("gravestone", "sign", "broken pillar", "bone", "animalskull", "skull",
            "egg", "eggs", "ladder", "torch", "rock", "treestump", "railing", "railings", "gate", "fence", "table", "smashed chair",
            "smashed table", "longtable", "wooden gate", "metal gate", "chair");
    /** {@code CollisionFlag}: walls by side, and the full blocks. */
    private static final int WALL_NORTH = 1;
    private static final int WALL_EAST = 2;
    private static final int WALL_SOUTH = 4;
    private static final int WALL_WEST = 8;
    private static final int FULL_BLOCK_A = 16;
    private static final int FULL_BLOCK_B = 32;
    private static final int FULL_BLOCK_C = 64;

    /**
     * What {@link Regions} and {@link WorldObject} take to add, remove or mark an object: only this class holds one, so a
     * region's objects change only here, through {@link #boot}, {@link #register} and {@link #unregister}.
     */
    static final class Hook {
        private Hook() {}
    }

    private static final Hook HOOK = new Hook();

    private final GameWorld world;
    /** The spawns booted, null until {@link #boot}. */
    private List<SceneryLoc> booted;
    /**
     * The tiles of the spawns booted, by {@link #tile}: an object registered on none is temporary,
     * a deliberate deviation (design §2, U257).
     */
    private final java.util.Set<Long> bootedTiles = new java.util.HashSet<>();
    /**
     * The objects registered or unregistered since the world feed last took them, in that order, an object once for
     * each; null while the world has no feed ({@code fastrsc.server.feed.FeedRecorder}). Game thread.
     */
    public java.util.List<WorldObject> journal;

    SceneryChanges(GameWorld world) {
        this.world = world;
    }

    /** {@code Region.getGameObject(location)}: the first object on the tile in registration order, of either kind. */
    public WorldObject at(int x, int y) {
        for (WorldObject o : world.regions.objects(Regions.regionOf(x, y))) {
            if (!o.removed() && o.x() == x && o.y() == y) {
                return o;
            }
        }
        return null;
    }

    /** {@code Region.getGameObject(location, entity)} (Region.java:194-210): the first scenery on the tile, no boundary. */
    public WorldObject sceneryAt(int x, int y) {
        return at(x, y, 0, 0);
    }

    /** The first boundary on the tile's side {@code direction}, in registration order. */
    public WorldObject boundaryAt(int x, int y, int direction) {
        return at(x, y, 1, direction);
    }

    private WorldObject at(int x, int y, int type, int direction) {
        for (WorldObject o : world.regions.objects(Regions.regionOf(x, y))) {
            if (!o.removed() && o.x() == x && o.y() == y && o.type() == type && (type == 0 || o.direction() == direction)) {
                return o;
            }
        }
        return null;
    }

    /**
     * The spawns as the world's population registers them (WorldPopulator.java:84-87), in order, into the digest's
     * ledger and their regions, with no collision written ({@link GameWorld#populate}, the landscape's) and no journal:
     * the boot the world feed counts changes against, {@link #booted}.
     */
    void boot(List<SceneryLoc> spawns) {
        if (booted != null) {
            throw new IllegalStateException("the world's scenery is booted already");
        }
        booted = List.copyOf(spawns);
        for (SceneryLoc o : spawns) {
            bootedTiles.add(tile(o));
            world.scenery.registered(o);
            world.regions.add(new WorldObject(o, false), HOOK);
        }
    }

    /** A spawn's tile and kind, a boundary's with its side. */
    private static long tile(SceneryLoc o) {
        return (long) o.x() << 32 | (long) (o.y() & 0xFFFF) << 8 | o.type() << 3 | (o.type() == 1 ? o.direction() & 7 : 0);
    }

    /** The spawns the world booted with, in their order; empty for a world not populated. */
    public List<SceneryLoc> booted() {
        return booted == null ? List.of() : booted;
    }

    /** {@code registerGameObject}: an object of the same kind on the tile (a wall: and side) goes first. */
    public WorldObject register(SceneryLoc loc) {
        WorldObject scenery = at(loc.x(), loc.y(), 0, 0);
        WorldObject wall = at(loc.x(), loc.y(), 1, loc.direction());
        if (scenery != null && loc.type() == 0) {
            unregister(scenery);
        }
        if (wall != null && loc.type() == 1) {
            unregister(wall);
        }
        WorldObject o = new WorldObject(loc, !bootedTiles.contains(tile(loc)));
        world.regions.add(o, HOOK);
        world.scenery.registered(loc);
        if (journal != null) {
            journal.add(o);
        }
        if (o.id() == 1147) {
            return o;
        }
        collide(o, true);
        return o;
    }

    /**
     * Each scenery and boundary in the world, in its region's registration order, writes its collision again as its
     * registration did, onto tiles a reload has taken back to the map's ({@link GameWorld#reloadLandscape}).
     */
    void collideAll() {
        for (int r = 0; r < fastrsc.world.map.WorldArea.REGIONS; r++) {
            for (WorldObject o : world.regions.objects(r)) {
                if (!o.removed() && o.id() != 1147) {
                    collide(o, true);
                }
            }
        }
    }

    /** {@code unregisterGameObject}. */
    public void unregister(WorldObject o) {
        o.unregistered(HOOK);
        world.regions.remove(o, HOOK);
        world.scenery.unregistered(o.loc);
        if (journal != null) {
            journal.add(o);
        }
        collide(o, false);
    }

    private void collide(WorldObject o, boolean add) {
        Collision c = world.collision;
        int dir = o.direction();
        int x = o.x();
        int y = o.y();
        if (o.type() == 0) {
            SceneryDef d = world.image.definitions().scenery(o.id());
            if (d.type() != 1 && d.type() != 2) {
                return;
            }
            int width = dir == 0 || dir == 4 ? d.width() : d.height();
            int height = dir == 0 || dir == 4 ? d.height() : d.width();
            boolean clip = clipAllowed(o);
            for (int tx = x; tx < x + width; ++tx) {
                for (int ty = y; ty < y + height; ++ty) {
                    if (clip) {
                        projectiles(tx, ty, dir, 0, d.type(), -1, add);
                    }
                    if (d.type() == 1) {
                        wall(c, tx, ty, FULL_BLOCK_C, add);
                    } else if (dir == 0) {
                        wall(c, tx, ty, WALL_EAST, add);
                        wall(c, tx - 1, ty, WALL_WEST, add);
                    } else if (dir == 2) {
                        wall(c, tx, ty, WALL_SOUTH, add);
                        wall(c, tx, ty + 1, WALL_NORTH, add);
                    } else if (dir == 4) {
                        wall(c, tx, ty, WALL_WEST, add);
                        wall(c, tx + 1, ty, WALL_EAST, add);
                    } else if (dir == 6) {
                        wall(c, tx, ty, WALL_NORTH, add);
                        wall(c, tx, ty - 1, WALL_SOUTH, add);
                    }
                }
            }
        } else {
            BoundaryDef d = world.image.definitions().boundary(o.id());
            if (d.doorType() != 1) {
                return;
            }
            if (clipAllowed(o)) {
                projectiles(x, y, dir, 1, -1, d.doorType(), add);
            }
            if (dir == 0) {
                wall(c, x, y, WALL_NORTH, add);
                wall(c, x, y - 1, WALL_SOUTH, add);
            } else if (dir == 1) {
                wall(c, x, y, WALL_EAST, add);
                wall(c, x - 1, y, WALL_WEST, add);
            } else if (dir == 2) {
                wall(c, x, y, FULL_BLOCK_A, add);
            } else if (dir == 3) {
                wall(c, x, y, FULL_BLOCK_B, add);
            }
        }
    }

    /**
     * Set or clear bits. Registering skips a neighbour outside the world ({@code getTile} null, World.java:
     * 539-552); unregistering does not check, and upstream's dereference throws there.
     */
    private void wall(Collision c, int x, int y, int bits, boolean add) {
        if (!fastrsc.world.map.WorldArea.withinWorld(x, y)) {
            if (add) {
                return;
            }
            throw new GameWorld.OutsideWorld(x, y);
        }
        if (add) {
            c.set(x, y, bits);
        } else {
            c.keep(x, y, 0xFFFF - bits);
        }
    }

    /** {@code isProjectileClipAllowed} (World.java:584-602). */
    private boolean clipAllowed(WorldObject o) {
        if (o.type() == 0) {
            SceneryDef d = world.image.definitions().scenery(o.id());
            String name = d.name().toLowerCase();
            if (!d.name().equalsIgnoreCase("tree") && d.height() == 1 && d.width() == 1 && !name.equals("chest")) {
                return true;
            }
            return CLIP_ALLOWED.contains(name);
        }
        return CLIP_ALLOWED.contains(world.image.definitions().boundary(o.id()).name().toLowerCase());
    }

    /** {@code handleProjectileClipAllowance} and {@code resetProjectileAllowance} (World.java:604-651). */
    private void projectiles(int x, int y, int dir, int type, int objectType, int doorType, boolean add) {
        Collision c = world.collision;
        if (add) {
            c.allowProjectiles(x, y);
        } else {
            c.restoreProjectiles(x, y);
        }
        if ((type == 0 && objectType == 1) || (type == 1 && doorType != 1)) {
            return;
        }
        int nx = x;
        int ny = y;
        if (dir == 0) {
            nx = x - 1;
        } else if (dir == 2) {
            ny = y + 1;
        } else if (dir == 4) {
            nx = x + 1;
        } else if (dir == 6) {
            ny = y - 1;
        } else {
            // Resetting with no side resets the object's own tile again (World.java:630-650).
            if (!add) {
                c.restoreProjectiles(x, y);
            }
            return;
        }
        if (!fastrsc.world.map.WorldArea.withinWorld(nx, ny)) {
            if (!add) {
                c.restoreProjectiles(x, y);
            }
            return;
        }
        if (add) {
            c.allowProjectiles(nx, ny);
        } else {
            c.restoreProjectiles(nx, ny);
        }
    }
}
