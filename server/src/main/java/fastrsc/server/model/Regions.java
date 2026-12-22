package fastrsc.server.model;

import fastrsc.server.model.player.Player;
import fastrsc.world.map.WorldArea;
import java.util.ArrayList;
import java.util.List;

/**
 * Each region's entities in upstream's order. Upstream keeps a region's entities in a
 * {@code LinkedHashMultimap} keyed by tile, which iterates in the order entries were added; every move
 * takes the entry out and puts it back at the end (Entity.java:42-52, Region.java:173-196), so a move
 * within a region reorders it too. NPCs and players are intrusive doubly linked lists in that
 * last-move order; scenery and ground items, which never move, are lists in registration order. The
 * first NPC a tile lookup finds is the first in this order standing on it (Region.java:261-266).
 */
public final class Regions {

    private final Npc[] npcHead = new Npc[WorldArea.REGIONS];
    private final Npc[] npcTail = new Npc[WorldArea.REGIONS];
    /**
     * Per region, how many of its NPCs stand on each tile ({@code WorldArea.local}), made with the region's first NPC:
     * a tile with none needs no walk of the region's NPCs to find none there. Every write of an NPC's tile is followed
     * by {@link #moved(Npc)}, so the counts are the list's.
     */
    private final short[][] npcsOnTile = new short[WorldArea.REGIONS][];
    /**
     * Per region and tile ({@code WorldArea.local}), the players standing there, linked in the order of their last
     * move: each move appends a player to its tile's list as it does to its region's, so a tile's list is its region's
     * last-move order restricted to the tile, as upstream's multimap is read by tile (Region.java:269-276).
     */
    private final Player[][] tileHead = new Player[WorldArea.REGIONS][];
    private final Player[][] tileTail = new Player[WorldArea.REGIONS][];
    private final Player[] playerHead = new Player[WorldArea.REGIONS];
    private final Player[] playerTail = new Player[WorldArea.REGIONS];
    /** Each region's scenery and boundaries, null for none yet; changed only in {@link #add} and {@link #remove}. */
    private final RegionObjects[] objects = new RegionObjects[WorldArea.REGIONS];
    private final List<List<GroundItem>> items = new ArrayList<>(java.util.Collections.nCopies(WorldArea.REGIONS, null));
    /** Per region, how many scenery and boundary objects were ever added to it, each at the end of its list, and removed. */
    private final long[] objectsAdded = new long[WorldArea.REGIONS];
    private final long[] objectsRemoved = new long[WorldArea.REGIONS];
    /** Per region, how many ground items were ever placed in it: each goes at the end of its list. */
    private final long[] itemsPlaced = new long[WorldArea.REGIONS];
    /** Per region, its ground items' {@link #itemCell cells}, in its list's order; null for none yet. */
    private final long[][] itemCells = new long[WorldArea.REGIONS][];
    /** Per region, its ground items' spawn times, in its list's order; null for none yet. */
    private final long[][] itemTimes = new long[WorldArea.REGIONS][];

    /** Moves into a region list so far, NPCs' and players' together: each mob's {@link Mob#lastMove}. */
    private long moves;

    public Regions() {}

    /** The region of a tile, as upstream's {@code RegionManager.getRegion} divides (truncating). */
    public static int regionOf(int x, int y) {
        return WorldArea.region(x, y);
    }

    /**
     * The region at region coordinates, or -1 where the world has none. Upstream makes an empty region
     * for any coordinates it is asked for (RegionManager.java:185-196), which holds nothing.
     */
    public static int regionAt(int rx, int ry) {
        if (rx < 0 || ry < 0 || rx >= WorldArea.REGIONS_X || ry >= WorldArea.REGIONS_Y) {
            return -1;
        }
        return rx * WorldArea.REGIONS_Y + ry;
    }

    /**
     * Puts {@code n} at the end of its tile's region, taking it out of where it was first. An NPC is in its region
     * from its construction (Entity.java:127-130, Npc.java:129), so one made and never registered stands there too.
     */
    public void moved(Npc n) {
        remove(n);
        if (n.removed) {
            return;
        }
        n.lastMove = ++moves;
        int r = regionOf(n.x, n.y);
        n.region = r;
        // A tile off the map's corner (a negative coordinate) is not counted: a lookup there walks the region.
        int tile = n.x >= 0 && n.y >= 0 ? WorldArea.local(n.x, n.y) : -1;
        if (tile >= 0) {
            short[] counts = npcsOnTile[r];
            if (counts == null) {
                counts = new short[WorldArea.REGION_SIZE * WorldArea.REGION_SIZE];
                npcsOnTile[r] = counts;
            }
            counts[tile]++;
        }
        n.countedTile = tile;
        n.regionPrev = npcTail[r];
        n.regionNext = null;
        if (npcTail[r] != null) {
            npcTail[r].regionNext = n;
        } else {
            npcHead[r] = n;
        }
        npcTail[r] = n;
    }

    public void remove(Npc n) {
        if (n.region < 0) {
            return;
        }
        int r = n.region;
        if (n.countedTile >= 0) {
            npcsOnTile[r][n.countedTile]--;
        }
        n.countedTile = -1;
        if (n.regionPrev != null) {
            n.regionPrev.regionNext = n.regionNext;
        } else {
            npcHead[r] = n.regionNext;
        }
        if (n.regionNext != null) {
            n.regionNext.regionPrev = n.regionPrev;
        } else {
            npcTail[r] = n.regionPrev;
        }
        n.region = -1;
        n.regionPrev = null;
        n.regionNext = null;
    }

    /** Whether an NPC may stand on the tile: false only when none does. */
    public boolean npcMayStand(int x, int y) {
        if (x < 0 || y < 0) {
            return true;
        }
        short[] counts = npcsOnTile[regionOf(x, y)];
        return counts != null && counts[WorldArea.local(x, y)] > 0;
    }

    /** The first NPC in last-move order standing on the tile, or null. */
    public Npc npcAt(int x, int y) {
        if (!npcMayStand(x, y)) {
            return null;
        }
        for (Npc n = npcHead[regionOf(x, y)]; n != null; n = n.regionNext) {
            if (n.x == x && n.y == y) {
                return n;
            }
        }
        return null;
    }

    /** The first NPC in last-move order standing on the tile that {@code seen} accepts, or null. */
    public Npc npcAt(int x, int y, java.util.function.Predicate<Npc> seen) {
        if (!npcMayStand(x, y)) {
            return null;
        }
        for (Npc n = npcHead[regionOf(x, y)]; n != null; n = n.regionNext) {
            if (n.x == x && n.y == y && seen.test(n)) {
                return n;
            }
        }
        return null;
    }

    /** The region's first NPC in last-move order, null for none; {@link #next} walks on. */
    public Npc firstNpc(int region) {
        return npcHead[region];
    }

    public Npc next(Npc n) {
        return n.regionNext;
    }

    /** Puts {@code p} at the end of its tile's region, taking it out of where it was first. */
    public void moved(Player p) {
        remove(p);
        p.lastMove = ++moves;
        int r = regionOf(p.x, p.y);
        p.region = r;
        // A tile off the map's corner (a negative coordinate) is not listed: a lookup there walks the region.
        int tile = p.x >= 0 && p.y >= 0 ? WorldArea.local(p.x, p.y) : -1;
        if (tile >= 0) {
            if (tileHead[r] == null) {
                tileHead[r] = new Player[WorldArea.REGION_SIZE * WorldArea.REGION_SIZE];
                tileTail[r] = new Player[WorldArea.REGION_SIZE * WorldArea.REGION_SIZE];
            }
            Player last = tileTail[r][tile];
            p.tilePrev = last;
            p.tileNext = null;
            if (last != null) {
                last.tileNext = p;
            } else {
                tileHead[r][tile] = p;
            }
            tileTail[r][tile] = p;
        }
        p.countedTile = tile;
        p.regionPrev = playerTail[r];
        p.regionNext = null;
        if (playerTail[r] != null) {
            playerTail[r].regionNext = p;
        } else {
            playerHead[r] = p;
        }
        playerTail[r] = p;
    }

    public void remove(Player p) {
        if (p.region < 0) {
            return;
        }
        int r = p.region;
        int tile = p.countedTile;
        if (tile >= 0) {
            if (p.tilePrev != null) {
                p.tilePrev.tileNext = p.tileNext;
            } else {
                tileHead[r][tile] = p.tileNext;
            }
            if (p.tileNext != null) {
                p.tileNext.tilePrev = p.tilePrev;
            } else {
                tileTail[r][tile] = p.tilePrev;
            }
            p.tilePrev = null;
            p.tileNext = null;
        }
        p.countedTile = -1;
        if (p.regionPrev != null) {
            p.regionPrev.regionNext = p.regionNext;
        } else {
            playerHead[r] = p.regionNext;
        }
        if (p.regionNext != null) {
            p.regionNext.regionPrev = p.regionPrev;
        } else {
            playerTail[r] = p.regionPrev;
        }
        p.region = -1;
        p.regionPrev = null;
        p.regionNext = null;
        p.regionRemovals++;
    }

    public Player firstPlayer(int region) {
        return playerHead[region];
    }

    /**
     * {@code Region.getPlayers} (Region.java:102-104): the {@code LinkedHashMultimap}'s values, every player
     * in the region in last-move order.
     */
    public List<Player> players(int region) {
        List<Player> out = new ArrayList<>();
        for (Player p = playerHead[region]; p != null; p = p.regionNext) {
            out.add(p);
        }
        return out;
    }

    /** How many players a tile lookup has read: the ones on its tile, or its region's off the map's corner. */
    long playersRead;

    /** The first player in last-move order on the tile, null for none; {@link Player#tileNext} walks the tile on. */
    private Player firstOnTile(int x, int y) {
        int r = regionOf(x, y);
        if (x < 0 || y < 0) {
            return playerHead[r];
        }
        Player[] heads = tileHead[r];
        return heads == null ? null : heads[WorldArea.local(x, y)];
    }

    /** Whether a player may stand on the tile: false only when none does. */
    public boolean playerMayStand(int x, int y) {
        return firstOnTile(x, y) != null;
    }

    /**
     * {@code Region.getPlayer(x, y, observer, false)} (Region.java:228-235): the first player on the tile that
     * the observer can see.
     */
    public Player playerAt(int x, int y, java.util.function.Predicate<Player> visible) {
        boolean byTile = x >= 0 && y >= 0;
        for (Player p = firstOnTile(x, y); p != null; p = byTile ? p.tileNext : p.regionNext) {
            playersRead++;
            if (p.x == x && p.y == y && visible.test(p)) {
                return p;
            }
        }
        return null;
    }

    /** The first player in last-move order standing on the tile, or null. */
    public Player playerAt(int x, int y) {
        boolean byTile = x >= 0 && y >= 0;
        for (Player p = firstOnTile(x, y); p != null; p = byTile ? p.tileNext : p.regionNext) {
            playersRead++;
            if (p.x == x && p.y == y) {
                return p;
            }
        }
        return null;
    }

    /**
     * {@code o} into its region's list: only {@link SceneryChanges}, which holds the {@code hook}, registers an object, so
     * every scenery and boundary the world adds, removes or replaces passes its journal (the world feed's).
     */
    void add(WorldObject o, SceneryChanges.Hook hook) {
        java.util.Objects.requireNonNull(hook);
        int r = regionOf(o.x(), o.y());
        if (objects[r] == null) {
            objects[r] = new RegionObjects(new ArrayList<>(4));
        }
        objects[r].changeable().add(o);
        objectsAdded[r]++;
    }

    /** {@code o} out of its region's list: only {@link SceneryChanges}, as {@link #add(WorldObject, SceneryChanges.Hook)}. */
    void remove(WorldObject o, SceneryChanges.Hook hook) {
        java.util.Objects.requireNonNull(hook);
        int r = regionOf(o.x(), o.y());
        if (objects[r] != null) {
            objects[r].changeable().remove(o);
        }
        objectsRemoved[r]++;
        removedObjects[(int) (objectRemovals & (REMOVALS_KEPT - 1))] = o;
        objectRemovals++;
    }

    /** How many of the last removals {@link #removedObject} still holds. */
    public static final int REMOVALS_KEPT = 4096;
    /** The last {@link #REMOVALS_KEPT} objects removed, removal n at n modulo it. */
    private final WorldObject[] removedObjects = new WorldObject[REMOVALS_KEPT];
    private long objectRemovals;

    /** How many times a scenery or a boundary was removed from any region, which only grows. */
    public long objectRemovals() {
        return objectRemovals;
    }

    /** The object of removal {@code n}, counted from 0, one of the last {@link #REMOVALS_KEPT}. */
    public WorldObject removedObject(long n) {
        if (n < objectRemovals - REMOVALS_KEPT || n >= objectRemovals) {
            throw new IllegalArgumentException("removal " + n + " of " + objectRemovals + " is not kept");
        }
        return removedObjects[(int) (n & (REMOVALS_KEPT - 1))];
    }

    /** How many objects were ever added to the region, which only grows: the last ones added end its list. */
    public long objectsAdded(int region) {
        return objectsAdded[region];
    }

    /** How many times an object was removed from the region, which only grows. */
    public long objectsRemoved(int region) {
        return objectsRemoved[region];
    }

    /** The region's scenery and boundaries in registration order, read only; empty for none. */
    public RegionObjects objects(int region) {
        RegionObjects l = objects[region];
        return l == null ? RegionObjects.NONE : l;
    }

    public void add(GroundItem item) {
        int r = regionOf(item.x, item.y);
        if (items.get(r) == null) {
            items.set(r, new ArrayList<>(4));
            itemCells[r] = new long[4];
            itemTimes[r] = new long[4];
        }
        List<GroundItem> l = items.get(r);
        if (itemCells[r].length == l.size()) {
            itemCells[r] = java.util.Arrays.copyOf(itemCells[r], l.size() * 2);
            itemTimes[r] = java.util.Arrays.copyOf(itemTimes[r], l.size() * 2);
        }
        itemCells[r][l.size()] = itemCell(item.x, item.y);
        itemTimes[r][l.size()] = item.spawnedTime;
        l.add(item);
        item.placed = itemsPlaced[r]++;
    }

    /** A tile's 8 by 8 cell, x's in the high half and y's in the low, as the view's grid ranges compare them. */
    public static long itemCell(int x, int y) {
        return (long) (x >> 3) << 32 | (y >> 3) & 0xFFFFFFFFL;
    }

    /**
     * The region's ground items' cells, the i-th that of {@link #items}' i-th; the array runs past them. A pass that tests
     * the cell first leaves the items out of its range untouched.
     */
    public long[] itemCells(int region) {
        long[] c = itemCells[region];
        return c == null ? NO_CELLS : c;
    }

    private static final long[] NO_CELLS = new long[0];

    /** The region's ground items' spawn times, the i-th that of {@link #items}' i-th; the array runs past them. */
    public long[] itemTimes(int region) {
        long[] t = itemTimes[region];
        return t == null ? NO_CELLS : t;
    }

    /** How many ground items were ever placed in the region, which only grows: the last ones placed end its list. */
    public long itemsPlaced(int region) {
        return itemsPlaced[region];
    }

    public void remove(GroundItem item) {
        int r = regionOf(item.x, item.y);
        List<GroundItem> l = items.get(r);
        if (l != null) {
            int i = l.indexOf(item);
            if (i >= 0) {
                l.remove(i);
                System.arraycopy(itemCells[r], i + 1, itemCells[r], i, l.size() - i);
                System.arraycopy(itemTimes[r], i + 1, itemTimes[r], i, l.size() - i);
            }
        }
        int at = (int) (itemRemovals & (REMOVALS_KEPT - 1));
        removedItems[at] = item;
        removedItemCells[at] = itemCell(item.x, item.y);
        removedItemIds[at] = System.identityHashCode(item);
        itemRemovals++;
    }

    /** The last {@link #REMOVALS_KEPT} ground items removed, removal n at n modulo it. */
    private final GroundItem[] removedItems = new GroundItem[REMOVALS_KEPT];
    /** Beside each logged removal, its item's {@link #itemCell cell} and identity hash, read without reading the item. */
    private final long[] removedItemCells = new long[REMOVALS_KEPT];
    private final int[] removedItemIds = new int[REMOVALS_KEPT];
    private long itemRemovals;

    /** How many times a ground item was removed from its region, which only grows; an item is removed once. */
    public long itemRemovals() {
        return itemRemovals;
    }

    /** The item of removal {@code n}, counted from 0, one of the last {@link #REMOVALS_KEPT}. */
    public GroundItem removedItem(long n) {
        if (n < itemRemovals - REMOVALS_KEPT || n >= itemRemovals) {
            throw new IllegalArgumentException("removal " + n + " of " + itemRemovals + " is not kept");
        }
        return removedItems[(int) (n & (REMOVALS_KEPT - 1))];
    }

    /** The cell of removal {@code n}'s item, as {@link #removedItem} keeps it. */
    public long removedItemCell(long n) {
        removedItem(n);
        return removedItemCells[(int) (n & (REMOVALS_KEPT - 1))];
    }

    /** The identity hash of removal {@code n}'s item, as {@link #removedItem} keeps it. */
    public int removedItemId(long n) {
        removedItem(n);
        return removedItemIds[(int) (n & (REMOVALS_KEPT - 1))];
    }

    /** The region's ground items in placement order; empty for none. */
    public List<GroundItem> items(int region) {
        List<GroundItem> l = items.get(region);
        return l == null ? List.of() : l;
    }
}
