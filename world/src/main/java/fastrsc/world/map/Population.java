package fastrsc.world.map;

import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.BoundaryDef;
import fastrsc.world.defs.Definitions;
import fastrsc.world.defs.ItemDef;
import fastrsc.world.defs.NpcDef;
import fastrsc.world.defs.SceneryDef;
import fastrsc.world.spawn.ItemLoc;
import fastrsc.world.spawn.LocLoader;
import fastrsc.world.spawn.NpcLoc;
import fastrsc.world.spawn.SceneryIds;
import fastrsc.world.spawn.SceneryLoc;
import fastrsc.world.spawn.Spawns;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * {@code WorldPopulator.populateWorld} ({@code database/WorldPopulator.java:45-186}) over a loaded
 * landscape: each location registered as {@code World.registerGameObject} registers it, its collision
 * written to the tiles, through shared regions where upstream's region is collapsed.
 */
final class Population {

    /** {@code Constants.objectsProjectileClipAllowed} ({@code constants/Constants.java:93-96}). */
    private static final String[] PROJECTILE_CLIP_ALLOWED = {"gravestone", "sign", "broken pillar", "bone",
        "animalskull", "skull", "egg", "eggs", "ladder", "torch", "rock", "treestump", "railing",
        "railings", "gate", "fence", "table", "smashed chair", "smashed table", "longtable", "fence",
        "wooden gate", "metal gate", "chair"};
    /** An object id upstream registers without collision ({@code World.java:501-503}). */
    private static final int NO_COLLISION_ID = 1147;
    /** {@code World}'s NPC list capacity ({@code World.java:126}). */
    private static final int NPC_CAPACITY = 4000;
    private static final int RAT_LVL8 = 19;
    private static final int RAT_WITCHES_POTION = 29;
    private static final int RAT_LVL13 = 47;
    private static final int RAT_WMAZEKEY = 177;

    /** {@code Formulae.P2P_LOCS}: members areas, each repeated on every plane ({@code util/rsc/Formulae.java:83-89}). */
    private static final int[][] P2P_LOCS = {
        {436, 432, 719, 906}, {48, 96, 335, 142}, {343, 567, 457, 432}, {203, 3206, 233, 3265},
        {397, 525, 441, 579}, {431, 0, 1007, 1007}, {335, 734, 437, 894},
    };

    private final ServerConfig config;
    private final Definitions defs;
    private final TileStore tiles;
    private final List<String> brokenNpcs = new ArrayList<>();
    /** Registered objects in order; a replaced one is set to null. */
    private final List<SceneryLoc> registered = new ArrayList<>();
    private final Map<Integer, Integer> sceneryAt = new HashMap<>();
    private final Map<Long, Integer> boundaryAt = new HashMap<>();
    private final Map<Integer, Integer> sceneryIds = new HashMap<>();

    private Population(ServerConfig config, Definitions defs, TileStore tiles) {
        this.config = config;
        this.defs = defs;
        this.tiles = tiles;
    }

    record Result(Spawns spawns, List<String> brokenNpcs) {}

    static Result populate(ServerConfig config, Definitions defs, TileStore tiles, LocLoader.Locs locs) {
        Population p = new Population(config, defs, tiles);
        return new Result(p.run(locs), List.copyOf(p.brokenNpcs));
    }

    /**
     * {@code Formulae.isP2P(false, x, y)} ({@code Formulae.java:528-571}). The third area's y range is
     * empty, so it never matches.
     */
    static boolean isP2P(int x, int y) {
        for (int[] a : P2P_LOCS) {
            for (int ele = 0; ele < 4; ele++) {
                if (x >= a[0] && x <= a[2] && y >= a[1] + ele * 944 && y <= a[3] + ele * 944) {
                    return true;
                }
            }
        }
        return false;
    }

    private Spawns run(LocLoader.Locs locs) {
        boolean member = config.game().memberWorld();
        for (SceneryLoc loc : locs.scenery()) {
            // The members check reads the scenery definition of the id, boundaries included
            // (WorldPopulator.java:79-83).
            if (isP2P(loc.x(), loc.y()) && !member && !sceneryDef(loc.id()).description().contains("members server")) {
                continue;
            }
            register(loc);
            if (loc.type() == 0) {
                sceneryIds.put(WorldArea.pack(loc.x(), loc.y()), loc.id());
            }
        }
        List<SceneryLoc> scenery = new ArrayList<>();
        for (SceneryLoc o : registered) {
            if (o != null) {
                scenery.add(o);
            }
        }

        List<NpcLoc> npcs = new ArrayList<>();
        for (NpcLoc n : locs.npcs()) {
            if (isP2P(n.startX(), n.startY()) && !member) {
                continue;
            }
            NpcDef def = npcDef(n.id());
            if (def.members() && def.attackable() && !member) {
                continue;
            }
            if (config.events().miceToMeetYouEvent() && config.events().wantMiceToMeetYouNoRats()
                    && (n.id() == RAT_LVL8 || n.id() == RAT_WITCHES_POTION || n.id() == RAT_LVL13 || n.id() == RAT_WMAZEKEY)) {
                continue;
            }
            int start = tiles.cellOrThrow(n.startX(), n.startY());
            if (n.startX() < n.minX() || n.startX() > n.maxX() || n.startY() < n.minY() || n.startY() > n.maxY()
                    || (tiles.overlay[start] & 64) != 0) {
                brokenNpcs.add("Broken Npc: <id>" + n.id() + "</id><startX>" + n.startX() + "</startX><startY>" + n.startY() + "</startY>");
            }
            if (npcs.size() >= NPC_CAPACITY) {
                throw new IllegalStateException("Attempt to add entity would exceed capacity of " + NPC_CAPACITY);
            }
            npcs.add(n);
        }

        int restrictItemId = config.game().restrictItemId();
        List<ItemLoc> items = new ArrayList<>();
        for (ItemLoc i : locs.items()) {
            if (!member && itemDef(i.id()).isMembersOnly()) {
                continue;
            }
            if (isP2P(i.x(), i.y()) && !member) {
                continue;
            }
            if (restrictItemId <= -1 || i.id() <= restrictItemId) {
                tiles.region(i.x(), i.y());
                items.add(i);
            }
        }

        return new Spawns(locs.scenery(), List.copyOf(scenery), SceneryIds.of(sceneryIds), locs.npcs(),
                List.copyOf(npcs), locs.items(), List.copyOf(items));
    }

    private SceneryDef sceneryDef(int id) {
        SceneryDef d = defs.scenery(id);
        if (d == null) {
            throw new IllegalStateException("no scenery definition " + id);
        }
        return d;
    }

    private BoundaryDef boundaryDef(int id) {
        BoundaryDef d = defs.boundary(id);
        if (d == null) {
            throw new IllegalStateException("no boundary definition " + id);
        }
        return d;
    }

    private NpcDef npcDef(int id) {
        NpcDef d = defs.npc(id);
        if (d == null) {
            throw new IllegalStateException("NPC definition is invalid for NPC ID: " + id);
        }
        return d;
    }

    private ItemDef itemDef(int id) {
        ItemDef d = defs.item(id);
        if (d == null) {
            throw new IllegalStateException("no item definition " + id);
        }
        return d;
    }

    /** {@code World.registerGameObject} ({@code World.java:489-570}). */
    private void register(SceneryLoc o) {
        int x0 = o.x();
        int y0 = o.y();
        tiles.region(x0, y0);
        int tile = WorldArea.pack(x0, y0);
        long wallKey = (long) tile << 32 | (o.direction() & 0xFFFFFFFFL);
        if (o.type() == 0) {
            Integer colliding = sceneryAt.get(tile);
            if (colliding != null) {
                unregister(colliding);
            }
        } else {
            Integer colliding = boundaryAt.get(wallKey);
            if (colliding != null) {
                unregister(colliding);
            }
        }
        int index = registered.size();
        registered.add(o);
        if (o.type() == 0) {
            sceneryAt.put(tile, index);
        } else {
            boundaryAt.put(wallKey, index);
        }

        int dir = o.direction();
        if (o.id() == NO_COLLISION_ID) {
            return;
        }
        if (o.type() == 0) {
            SceneryDef def = sceneryDef(o.id());
            if (def.type() != 1 && def.type() != 2) {
                return;
            }
            int width;
            int height;
            if (dir == 0 || dir == 4) {
                width = def.width();
                height = def.height();
            } else {
                height = def.width();
                width = def.height();
            }
            boolean clip = projectileClipAllowed(o);
            for (int x = x0; x < x0 + width; ++x) {
                for (int y = y0; y < y0 + height; ++y) {
                    if (clip) {
                        allowProjectile(x, y, dir, 0, def.type(), -1);
                    }
                    if (def.type() == 1) {
                        tiles.orMask(tiles.cellOrThrow(x, y), 0x40);
                    } else if (dir == 0) {
                        tiles.orMask(tiles.cellOrThrow(x, y), 2);
                        orIfTile(x - 1, y, 8);
                    } else if (dir == 2) {
                        tiles.orMask(tiles.cellOrThrow(x, y), 4);
                        orIfTile(x, y + 1, 1);
                    } else if (dir == 4) {
                        tiles.orMask(tiles.cellOrThrow(x, y), 8);
                        orIfTile(x + 1, y, 2);
                    } else if (dir == 6) {
                        tiles.orMask(tiles.cellOrThrow(x, y), 1);
                        orIfTile(x, y - 1, 4);
                    }
                }
            }
        } else {
            BoundaryDef def = boundaryDef(o.id());
            if (def.doorType() != 1) {
                return;
            }
            if (projectileClipAllowed(o)) {
                allowProjectile(x0, y0, dir, 1, -1, def.doorType());
            }
            if (dir == 0) {
                tiles.orMask(tiles.cellOrThrow(x0, y0), 1);
                orIfTile(x0, y0 - 1, 4);
            } else if (dir == 1) {
                tiles.orMask(tiles.cellOrThrow(x0, y0), 2);
                orIfTile(x0 - 1, y0, 8);
            } else if (dir == 2) {
                tiles.orMask(tiles.cellOrThrow(x0, y0), 0x10);
            } else if (dir == 3) {
                tiles.orMask(tiles.cellOrThrow(x0, y0), 0x20);
            }
        }
    }

    private void orIfTile(int x, int y, int bits) {
        int c = tiles.cell(x, y);
        if (c >= 0) {
            tiles.orMask(c, bits);
        }
    }

    /**
     * {@code World.unregisterGameObject} ({@code World.java:771-831}). It clears the bits it would have
     * set whatever set them, the landscape's included, does not skip id 1147, and reads neighbours with
     * no null check.
     */
    private void unregister(int index) {
        SceneryLoc o = registered.get(index);
        registered.set(index, null);
        int x0 = o.x();
        int y0 = o.y();
        int dir = o.direction();
        if (o.type() == 0) {
            SceneryDef def = sceneryDef(o.id());
            if (def.type() != 1 && def.type() != 2) {
                return;
            }
            int width;
            int height;
            if (dir == 0 || dir == 4) {
                width = def.width();
                height = def.height();
            } else {
                height = def.width();
                width = def.height();
            }
            boolean clip = projectileClipAllowed(o);
            for (int x = x0; x < x0 + width; ++x) {
                for (int y = y0; y < y0 + height; ++y) {
                    if (clip) {
                        resetProjectile(x, y, dir, 0, def.type(), -1);
                    }
                    if (def.type() == 1) {
                        tiles.andMask(tiles.cellOrThrow(x, y), 0xffbf);
                    } else if (dir == 0) {
                        tiles.andMask(tiles.cellOrThrow(x, y), 0xfffd);
                        tiles.andMask(tiles.cellOrThrow(x - 1, y), 65535 - 8);
                    } else if (dir == 2) {
                        tiles.andMask(tiles.cellOrThrow(x, y), 0xfffb);
                        tiles.andMask(tiles.cellOrThrow(x, y + 1), 65535 - 1);
                    } else if (dir == 4) {
                        tiles.andMask(tiles.cellOrThrow(x, y), 0xfff7);
                        tiles.andMask(tiles.cellOrThrow(x + 1, y), 65535 - 2);
                    } else if (dir == 6) {
                        tiles.andMask(tiles.cellOrThrow(x, y), 0xfffe);
                        tiles.andMask(tiles.cellOrThrow(x, y - 1), 65535 - 4);
                    }
                }
            }
        } else {
            BoundaryDef def = boundaryDef(o.id());
            if (def.doorType() != 1) {
                return;
            }
            if (projectileClipAllowed(o)) {
                resetProjectile(x0, y0, dir, 1, -1, def.doorType());
            }
            if (dir == 0) {
                tiles.andMask(tiles.cellOrThrow(x0, y0), 0xfffe);
                tiles.andMask(tiles.cellOrThrow(x0, y0 - 1), 65535 - 4);
            } else if (dir == 1) {
                tiles.andMask(tiles.cellOrThrow(x0, y0), 0xfffd);
                tiles.andMask(tiles.cellOrThrow(x0 - 1, y0), 65535 - 8);
            } else if (dir == 2) {
                tiles.andMask(tiles.cellOrThrow(x0, y0), 0xffef);
            } else if (dir == 3) {
                tiles.andMask(tiles.cellOrThrow(x0, y0), 0xffdf);
            }
        }
    }

    /** {@link #clipAllowed}'s answers by definition, scenery's and boundaries': 0 not yet asked, 1 no, 2 yes. */
    private byte[] sceneryClip = new byte[0];
    private byte[] boundaryClip = new byte[0];

    /** {@link #clipAllowed}, which reads only the type and the definition, once a definition. */
    private boolean projectileClipAllowed(SceneryLoc o) {
        if (o.id() < 0 || (o.type() != 0 && o.type() != 1)) {
            return clipAllowed(o);
        }
        byte[] known = o.type() == 0 ? sceneryClip : boundaryClip;
        if (o.id() >= known.length) {
            known = java.util.Arrays.copyOf(known, Math.max(o.id() + 1, known.length * 2));
            if (o.type() == 0) {
                sceneryClip = known;
            } else {
                boundaryClip = known;
            }
        }
        if (known[o.id()] == 0) {
            known[o.id()] = clipAllowed(o) ? (byte) 2 : (byte) 1;
        }
        return known[o.id()] == 2;
    }

    /**
     * {@code World.isProjectileClipAllowed} ({@code World.java:573-593}): a scenery that is one tile, not
     * a tree or a chest, or any object named in the list.
     */
    private boolean clipAllowed(SceneryLoc o) {
        for (String s : PROJECTILE_CLIP_ALLOWED) {
            if (o.type() == 0) {
                SceneryDef def = sceneryDef(o.id());
                if (!def.name().equalsIgnoreCase("tree")) {
                    if (def.height() == 1 && def.width() == 1 && !def.name().toLowerCase().equalsIgnoreCase("chest")) {
                        return true;
                    }
                }
                if (def.name().toLowerCase().equalsIgnoreCase(s)) {
                    return true;
                }
            } else if (o.type() == 1) {
                if (boundaryDef(o.id()).name().toLowerCase().equalsIgnoreCase(s)) {
                    return true;
                }
            }
        }
        return false;
    }

    /**
     * {@code World.handleProjectileClipAllowance} ({@code World.java:595-615}). A boundary takes the
     * neighbour by scenery directions, so one facing north (0) opens the tile to its west.
     */
    private void allowProjectile(int x, int y, int dir, int type, int objectType, int doorType) {
        tiles.setFlag(tiles.cellOrThrow(x, y), TileStore.PROJECTILE_ALLOWED, true);
        if ((type == 0 && objectType == 1) || (type == 1 && doorType != 1)) {
            return;
        }
        int c = -1;
        if (dir == 0) {
            c = tiles.cell(x - 1, y);
        } else if (dir == 2) {
            c = tiles.cell(x, y + 1);
        } else if (dir == 4) {
            c = tiles.cell(x + 1, y);
        } else if (dir == 6) {
            c = tiles.cell(x, y - 1);
        }
        if (c >= 0) {
            tiles.setFlag(c, TileStore.PROJECTILE_ALLOWED, true);
        }
    }

    /** {@code World.resetProjectileAllowance} ({@code World.java:617-640}). */
    private void resetProjectile(int x, int y, int dir, int type, int objectType, int doorType) {
        int c = tiles.cellOrThrow(x, y);
        tiles.setFlag(c, TileStore.PROJECTILE_ALLOWED, tiles.flag(c, TileStore.ORIGINAL_PROJECTILE_ALLOWED));
        if ((type == 0 && objectType == 1) || (type == 1 && doorType != 1)) {
            return;
        }
        int n = -1;
        if (dir == 0) {
            n = tiles.cell(x - 1, y);
        } else if (dir == 2) {
            n = tiles.cell(x, y + 1);
        } else if (dir == 4) {
            n = tiles.cell(x + 1, y);
        } else if (dir == 6) {
            n = tiles.cell(x, y - 1);
        }
        if (n >= 0) {
            c = n;
        }
        tiles.setFlag(c, TileStore.PROJECTILE_ALLOWED, tiles.flag(c, TileStore.ORIGINAL_PROJECTILE_ALLOWED));
    }
}
