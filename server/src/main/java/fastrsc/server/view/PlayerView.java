package fastrsc.server.view;

import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Npc;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Player;

/**
 * What a player's client has been told is around it, upstream's local sets on {@code Player}
 * (Player.java:123-130), in the order each entity was added.
 */
public final class PlayerView {

    LocalPlayers players = new LocalPlayers();
    LocalNpcs npcs = new LocalNpcs();
    LocalSet<WorldObject> objects = new LocalSet<>();
    LocalSet<WorldObject> walls = new LocalSet<>();
    LocalSet<GroundItem> items = new LocalSet<>();
    /**
     * The tiles to clear with SEND_REMOVE_WORLD_ENTITY, entities removed out of offset range, in order: x then y, one
     * pair an entity.
     */
    int[] toClear = new int[16];
    int clears;

    void clear(int x, int y) {
        if (clears * 2 == toClear.length) {
            toClear = java.util.Arrays.copyOf(toClear, toClear.length * 2);
        }
        toClear[clears * 2] = x;
        toClear[clears * 2 + 1] = y;
        clears++;
    }

    /** None left to clear; a buffer a crowd of entities grew goes back. */
    void cleared() {
        if (toClear.length > 256) {
            toClear = new int[16];
        }
        clears = 0;
    }
    /** {@code midpointRegion}: the tile the view was last loaded around, or null. */
    int[] midpoint;

    /**
     * The appearances the last player update had no room for, a deliberate deviation (design §2, U101), which go first
     * in the next: the viewer's own, and the players', in their order, with each one's index as its entry holds it.
     * Null until the first.
     */
    boolean ownAppearanceDeferred;
    Player[] deferred;
    int[] deferredIndex;
    int deferredCount;

    /** {@code p}, whose entry's index is {@code k}, waits for the next player update. */
    void defer(Player p, int k) {
        if (deferred == null) {
            deferred = new Player[LocalPlayers.CAPACITY];
            deferredIndex = new int[LocalPlayers.CAPACITY];
        }
        deferred[deferredCount] = p;
        deferredIndex[deferredCount++] = k;
    }

    /**
     * What the scenery and boundaries were last brought up to date against: the viewer's 8-tile cell (-1 for never), its
     * visible regions with how many objects each had had added then, and the removals from every region they and the
     * cells in grid range touch. While the cell and the regions stand, a pass need only add the objects added since, and
     * remove what was removed, if any was.
     */
    int objectsCell = -1;
    final int[] objectsRegions = new int[4];
    final long[] objectsAdded = new long[4];
    int objectsRegionCount;
    long objectsRemoved;
    /** The world's {@code Regions.objectRemovals} then. */
    long objectRemovals;

    /**
     * What the ground items were last brought up to date against: the viewer's 8-tile cell (-1 for never), its visible
     * regions with how many items each had had placed in it then, its iron man mode and client profile, whether it shared
     * a party's loot, the game time of that pass, and the soonest an item it passed over turns visible as its owner's time
     * runs out. While the cell, the mode and the profile stand and the viewer shares no loot then or now, only an item's
     * removal takes a known one out; with the regions too, the add pass need only test the items placed since, and, once
     * that time has come, the ones young enough to have turned visible since.
     */
    int itemsCell = -1;
    final int[] itemsRegions = new int[4];
    final long[] itemsPlaced = new long[4];
    int itemsRegionCount;
    int itemsIronMan;
    /** {@code ::setversion} gives the player a new profile, whose item ids may stop short of the old one's. */
    fastrsc.server.protocol.ClientProfile itemsProfile;
    boolean itemsSharedLoot;
    long itemsAt;
    long itemsUntil;
    /** The world's {@code Regions.itemRemovals} then. */
    long itemRemovals;

    /**
     * The client knows nothing around it, as a player that has just joined: every entity in range goes as new at the
     * next update, the region with them, and the player's own appearance. A bot channel's reattach (docs/bot-transport.md
     * §3.10), a deliberate deviation (design §2, D-bot-reattach).
     */
    public void reset() {
        writesBefore = writes() + 1;
        players = new LocalPlayers();
        npcs = new LocalNpcs();
        objects = new LocalSet<>();
        walls = new LocalSet<>();
        items = new LocalSet<>();
        toClear = new int[16];
        clears = 0;
        midpoint = null;
        ownAppearanceDeferred = true;
        deferred = null;
        deferredIndex = null;
        deferredCount = 0;
        objectsCell = -1;
        java.util.Arrays.fill(objectsRegions, 0);
        java.util.Arrays.fill(objectsAdded, 0);
        objectsRegionCount = 0;
        objectsRemoved = 0;
        objectRemovals = 0;
        itemsCell = -1;
        java.util.Arrays.fill(itemsRegions, 0);
        java.util.Arrays.fill(itemsPlaced, 0);
        itemsRegionCount = 0;
        itemsIronMan = 0;
        itemsProfile = null;
        itemsSharedLoot = false;
        itemsAt = 0;
        itemsUntil = 0;
        itemRemovals = 0;
    }

    /** What {@link #writes} counted before the sets in use were made: it never goes back. */
    private long writesBefore;

    /**
     * A count that moves whenever a player, an NPC or a ground item enters or leaves the view: a reader that copies the
     * view need copy it again only when this moved.
     */
    public long writes() {
        return writesBefore + players.writes + npcs.writes + items.writes;
    }

    /** The indexes of the players in view, ascending. */
    public int[] playerIndexes() {
        int[] out = new int[players.size()];
        int n = 0;
        for (int i = 0; i < players.size(); i++) {
            if (players.get(i) != null) {
                out[n++] = players.indexAt(i);
            }
        }
        out = java.util.Arrays.copyOf(out, n);
        java.util.Arrays.sort(out);
        return out;
    }

    /** The indexes of the NPCs in view, ascending. */
    public int[] npcIndexes() {
        int[] out = new int[npcs.size()];
        int n = 0;
        for (int i = 0; i < npcs.size(); i++) {
            Npc npc = npcs.get(i);
            if (npc != null) {
                out[n++] = npc.index;
            }
        }
        out = java.util.Arrays.copyOf(out, n);
        java.util.Arrays.sort(out);
        return out;
    }

    /** The ground items in view, in the order the client was told of them. */
    public Iterable<GroundItem> items() {
        return items;
    }

    public boolean sees(Npc n) {
        return npcs.contains(n);
    }

    public boolean sees(GroundItem g) {
        return items.contains(g);
    }

    public Iterable<Npc> npcs() {
        return npcs;
    }

    public Iterable<Player> players() {
        return players;
    }
}
