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

    /**
     * What its client draws over the mobs in its lists, and the chat lines waiting for room; null until the first.
     * Deliberate deviations (design §2, U254, U255, U256).
     */
    Overheads overheads;

    Overheads overheads() {
        if (overheads == null) {
            overheads = new Overheads();
        }
        return overheads;
    }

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
     * Whether the last pass of each list held back what its client has no room for: such a view knows only the nearest,
     * and its next pass chooses again from everything in range, a deliberate deviation (design §2, U257).
     */
    boolean itemsHeld;
    boolean objectsHeld;
    boolean wallsHeld;

    /**
     * The client knows nothing around it, as a player that has just joined: every entity in range goes as new at the
     * next update, the region with them, and the player's own appearance. A bot channel's reattach (docs/bot-transport.md
     * §3.10), a deliberate deviation (design §2, D-bot-reattach).
     */
    public void reset() {
        npcs = new LocalNpcs();
        midpoint = null;
        overheads = null;
        keepNpcsOnly();
    }

    /**
     * All but its NPCs and its zone forgotten: the view of a player a hosted seat plays from now on, whose view moves as a
     * seat's (docs/hosted-engine.md §4). A deliberate deviation (design §2, D-attach).
     */
    public void keepNpcsOnly() {
        players = new LocalPlayers();
        objects = new LocalSet<>();
        walls = new LocalSet<>();
        items = new LocalSet<>();
        toClear = new int[16];
        clears = 0;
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
        itemsHeld = false;
        objectsHeld = false;
        wallsHeld = false;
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

    /** The players and the NPCs whose chat its updates carried since {@link #seen} last read them, when kept. */
    private int[] heardPlayers = new int[0];
    private int[] heardNpcs = new int[0];
    private int heardPlayerCount;
    private int heardNpcCount;

    void heardPlayer(int index) {
        if (heardPlayerCount == heardPlayers.length) {
            heardPlayers = java.util.Arrays.copyOf(heardPlayers, Math.max(8, heardPlayerCount * 2));
        }
        heardPlayers[heardPlayerCount++] = index;
    }

    void heardNpc(int index) {
        if (heardNpcCount == heardNpcs.length) {
            heardNpcs = java.util.Arrays.copyOf(heardNpcs, Math.max(8, heardNpcCount * 2));
        }
        heardNpcs[heardNpcCount++] = index;
    }

    /** None heard since: the viewer was given no view this tick. */
    public void heardRead() {
        heardPlayerCount = 0;
        heardNpcCount = 0;
    }

    /** Entries {@code from} on of list {@code list} of {@link #seen}, at most {@code most}, into {@code o}; their count. */
    private int list(int list, int from, int most, fastrsc.server.net.EngineFrames.Out o) {
        int n = 0;
        switch (list) {
            case 0 -> {
                for (int i = from; i < players.size() && n < most; i++, n++) {
                    o.u16(players.get(i).index);
                }
            }
            case 1 -> {
                for (int i = from; i < npcs.size() && n < most; i++, n++) {
                    o.u16(npcs.get(i).index);
                }
            }
            case 2, 3, 4 -> {
                LocalSet<?> l = list == 2 ? items : list == 3 ? objects : walls;
                // A set's places hold null for an entry removed since it was last compacted.
                for (int i = 0, e = 0; i < l.size() && n < most; i++) {
                    Object x = l.get(i);
                    if (x == null || e++ < from) {
                        continue;
                    }
                    if (x instanceof GroundItem g) {
                        o.u16(g.x).u16(g.y).u16(g.id);
                    } else {
                        WorldObject w = (WorldObject) x;
                        o.u16(w.x()).u16(w.y()).u16(w.id()).u8(w.direction());
                    }
                    n++;
                }
            }
            case 5 -> {
                for (int i = from; i < heardPlayerCount && n < most; i++, n++) {
                    o.u16(heardPlayers[i]);
                }
            }
            default -> {
                for (int i = from; i < heardNpcCount && n < most; i++, n++) {
                    o.u16(heardNpcs[i]);
                }
            }
        }
        return n;
    }

    /** The lists of {@link #seen}. */
    private static final int LISTS = 7;

    /**
     * What it holds, into {@code o} for the hosted engine's checks, each list a u16 count first: the players' and the
     * NPCs' server indices, in its order; the ground items' tiles and ids; the scenery's and the boundaries' tiles, ids
     * and directions; and the players and the NPCs whose chat its updates carried since the last call, in their order,
     * which it forgets.
     */
    public void seen(fastrsc.server.net.EngineFrames.Out o) {
        for (int k = 0; k < LISTS; k++) {
            int at = o.size();
            o.u16(0);
            o.putU16(at, list(k, 0, Integer.MAX_VALUE, o));
        }
        heardRead();
    }

    /**
     * {@link #seen} as a hosted seat's records of {@code kind} ({@code HostedGenerator.VIEW_CHECK}): each {@code u16}
     * length, the kind, {@code u8 list, u16 count} and the entries, a list over as many records as it takes.
     */
    public void check(fastrsc.server.net.EngineFrames.Out o, int kind) {
        for (int k = 0; k < LISTS; k++) {
            int from = 0;
            int n;
            do {
                int at = o.size();
                o.u16(0).u8(kind).u8(k).u16(0);
                n = list(k, from, CHECK_ENTRIES, o);
                o.putU16(at, o.size() - at);
                o.putU16(at + 4, n);
                from += n;
            } while (n == CHECK_ENTRIES);
        }
        heardRead();
    }

    /** The most entries a record of {@link #check} holds: a record's length is a u16. */
    private static final int CHECK_ENTRIES = 4096;
}
