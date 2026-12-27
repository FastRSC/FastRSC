package fastrsc.server.view;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.Regions;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.protocol.ViewGenerator;
import fastrsc.server.protocol.ViewGenerators;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.ItemDef;
import java.util.ArrayList;
import java.util.List;

/**
 * {@code GameStateUpdater.sendUpdatePackets} (GameStateUpdater.java:60-91): the player's own position and the
 * players it sees, appearances, NPCs, scenery, boundaries, ground items, then the locations to clear. NPCs'
 * skulls, wields and bubbles are never set upstream, so no update carries them.
 *
 * <p>What is in view, and what changed, is decided here for every client alike, its range and NPC indices by its
 * profile, but for a retro view's mobs ({@code ClientProfile.retroView}), which upstream decides by rules of their own;
 * each packet's bytes are its family's {@link ViewGenerator}'s, written into the player's outbox.
 */
public final class ViewUpdater {

    /** {@code NpcId.NED_BOAT}. */
    private static final int NED_BOAT = 194;
    /** {@code NpcId.BIGGUM_FLODROT}, {@code NpcId.ASH}, {@code ItemId.BIGGUM_FLODROT}. */
    private static final int BIGGUM_NPC = 826;
    private static final int ASH = 835;
    private static final int BIGGUM_ITEM = 1553;
    /** {@code ItemId.CHEESE}. */
    private static final int CHEESE = 319;

    private final GameWorld world;
    private final ServerConfig config;
    /**
     * Each view keeps the players and the NPCs whose chat its updates carried ({@link PlayerView#seen}), for the hosted
     * engine's checks. A deliberate deviation (design §2, D-hosted-engine).
     */
    public boolean keepHeard;

    private boolean keepsHeard(Player p) {
        return !attachedView && (keepHeard || p.viewChecked);
    }
    private final int viewDistance;
    private final ViewGenerators generators;
    /** One viewer's lists and regions, each cleared before its use and never kept past it. Game thread. */
    private final ViewGenerator.PlayerUpdates updates = new ViewGenerator.PlayerUpdates();
    private final List<Npc> npcChats = new ArrayList<>();
    private final List<Npc> npcDamages = new ArrayList<>();
    private final List<Npc> npcProjectiles = new ArrayList<>();
    /** The NPC lines of {@link #npcChats} that waited, by position (U256). */
    private final List<Mob.ChatLine> npcWaited = new ArrayList<>();
    /**
     * The overheads' scratch (U254, U255, U256): a list's entries kept, its new ones by distance then position, the chat
     * lines said now, and by index the speakers shown or still waiting in the update in hand.
     */
    private boolean[] kept = new boolean[256];
    private int[] byDistance = new int[256];
    private final List<Player> chatsNow = new ArrayList<>();
    private final List<Npc> npcChatsNow = new ArrayList<>();
    private final Overheads.Stamps shownPlayers = new Overheads.Stamps();
    private final Overheads.Stamps heldPlayers = new Overheads.Stamps();
    private final Overheads.Stamps shownNpcs = new Overheads.Stamps();
    private final Overheads.Stamps heldNpcs = new Overheads.Stamps();
    private long stamp;
    private final int[] regions = new int[4];
    private int regionCount;
    /** A retro view's mobs shown this tick, in order, and the indices it drops: at most a view's 255, and one past it. */
    private final List<Player> retroPlayers = new ArrayList<>();
    private final List<Npc> retroNpcs = new ArrayList<>();
    /** A retro view's players dropped and not cleared this pass, by their known appearance ids (U81). */
    private final java.util.IdentityHashMap<Player, Long> retroKnown = new java.util.IdentityHashMap<>();
    private final int[] clearedIndices = new int[LocalPlayers.CAPACITY + 1];

    /** A view written nowhere: a hosted bot's NPCs kept, of which nothing is sent. */
    private static final ViewGenerator NO_VIEW = new ViewGenerator() {
        public void appearanceKeepalive(Outbox o) {}

        public void playersBegin(Outbox o, int x, int y, int sprite, int known) {}

        public void playerAdded(Outbox o, Player viewer, int index, int dx, int dy, int sprite) {}

        public void npcsBegin(Outbox o, int known) {}

        public void npcAdded(Outbox o, int index, int dx, int dy, int sprite, int id) {}

        public void kept(Outbox o) {}

        public void moved(Outbox o, int sprite) {}

        public void turned(Outbox o, int sprite) {}

        public void removed(Outbox o) {}

        public void mobsEnd(Outbox o) {}

        public void playerUpdates(Outbox o, Player viewer, ViewGenerator.PlayerUpdates u) {}

        public void npcUpdates(Outbox o, Player viewer, List<Npc> chats, List<Mob.ChatLine> waited, List<Npc> damaged,
                List<Npc> projectiles) {}

        public void sceneryBegin(Outbox o) {}

        public void sceneryAdded(Outbox o, int id, int dx, int dy, int direction) {}

        public void sceneryRemoved(Outbox o, int dx, int dy, int direction) {}

        public void boundariesBegin(Outbox o) {}

        public void boundaryAdded(Outbox o, int id, int dx, int dy, int direction) {}

        public boolean boundaryRemoved(Outbox o, int dx, int dy, int direction) {
            return false;
        }

        public void itemsBegin(Outbox o) {}

        public void itemAdded(Outbox o, int id, int dx, int dy, boolean noted) {}

        public void itemRemoved(Outbox o, int id, int dx, int dy, boolean noted) {}

        public void itemOutOfRange(Outbox o, int id, int dx, int dy, boolean noted) {}

        public void handlerEnd(Outbox o, boolean changed) {}

        public void clearsBegin(Outbox o) {}

        public void clear(Outbox o, int dx, int dy) {}

        public void clearsEnd(Outbox o) {}
    };

    public ViewUpdater(GameWorld world) {
        this.world = world;
        this.config = world.config;
        this.viewDistance = config.client().viewDistance();
        this.generators = new ViewGenerators(world);
    }

    /**
     * Before a run of {@link #sendUpdatePackets} calls with no game logic between them but what bumps the epoch itself:
     * whatever a generator encoded before may be stale.
     */
    public void startUpdates() {
        world.viewEpoch++;
    }

    /**
     * The outbox and the view the update in hand writes and keeps: the player's own, or a session's attached beside its
     * first ({@link Player#attached}), whose update moves nothing the game reads (D-attach).
     */
    private Outbox writing;
    private PlayerView viewing;
    private boolean attachedView;

    /**
     * {@code sendUpdatePackets}' view (GameStateUpdater.java:63-87): for a 233 to 235 client changing its appearance, the
     * keepalive alone (:64-65). Then each session attached beside the first its own view, as a socket player's.
     */
    public void sendUpdatePackets(Player p) {
        own(p);
        ViewGenerator g = generators.of(p.profile);
        if (p.hosted) {
            // A hosted bot is sent no view: a deliberate deviation (design §2, D-hosted-engine). Its view moves as a
            // socket's where content reads it, its NPCs (the cannon's targets) and its zone (the zone change); the rest
            // its engine makes from the world's feed. One whose views are checked keeps the whole, what it writes dropped.
            if (p.viewNpcsOnly) {
                zone(p);
                updateNpcs(p, NO_VIEW);
            } else if (p.viewOut != null) {
                hostedView(p, () -> update(p, g));
            } else {
                fastrsc.server.protocol.Outbox.Mark mark = p.out.mark();
                update(p, g);
                p.out.rollBack(mark);
            }
        } else if (p.profile.appearanceKeepalive() && p.changingAppearance) {
            g.appearanceKeepalive(p.out);
        } else {
            update(p, g);
        }
        if (!p.attached.isEmpty()) {
            attachedUpdates(p, g);
        }
    }

    /**
     * A hosted-family channel's view update: {@code update} writes its custom client's frames, which then go to the seat
     * as VIEW records (D-hosted-family).
     */
    private void hostedView(Player p, Runnable update) {
        writing = p.viewOut;
        try {
            update.run();
        } finally {
            writing = p.out;
        }
        int interests = p.out.generator() instanceof fastrsc.server.protocol.HostedGenerator h ? h.interests()
                : fastrsc.server.protocol.HostedGenerator.ALL;
        fastrsc.server.protocol.HostedView.write(p.viewOut.take(), p.out, interests, p.index, world.config.bank().wantBankNotes());
    }

    private void own(Player p) {
        writing = p.out;
        viewing = p.view;
        attachedView = false;
    }

    /**
     * The view of each session attached beside the first that has one, as a socket player's: written to that session
     * alone, its zone change and the chat it heard read by no one. A deliberate deviation (design §2, D-attach).
     */
    private void attachedUpdates(Player p, ViewGenerator g) {
        try {
            for (Player.Attached a : p.attached) {
                if (a.view == null) {
                    continue;
                }
                writing = a.out;
                viewing = a.view;
                attachedView = true;
                if (p.profile.appearanceKeepalive() && p.changingAppearance) {
                    g.appearanceKeepalive(a.out);
                } else {
                    update(p, g);
                }
            }
        } finally {
            own(p);
        }
    }

    /** {@code work} for each session attached beside the first that has a view, its outbox and view the update's. */
    private void eachAttached(Player p, java.util.function.Consumer<Player> work) {
        try {
            for (Player.Attached a : p.attached) {
                if (a.view != null) {
                    writing = a.out;
                    viewing = a.view;
                    attachedView = true;
                    work.accept(p);
                }
            }
        } finally {
            own(p);
        }
    }

    /**
     * {@code updatePlayerAppearances(player)} on its own, as content calls it mid-tick (Admins.java:2236-2243): the update
     * flags as they stand now. What a generator encoded before for this epoch may be stale, so the epoch moves first.
     */
    public void playerAppearancesNow(Player p) {
        world.viewEpoch++;
        ViewGenerator g = generators.of(p.profile);
        own(p);
        if (p.viewOut != null) {
            hostedView(p, () -> updatePlayerAppearances(p, g));
        } else if (!p.viewNpcsOnly) {
            fastrsc.server.protocol.Outbox.Mark mark = p.hosted ? p.out.mark() : null;
            updatePlayerAppearances(p, g);
            // A hosted bot's view moves as a socket's, what it writes dropped (D-hosted-engine).
            if (mark != null) {
                p.out.rollBack(mark);
            }
        }
        if (!p.attached.isEmpty()) {
            eachAttached(p, q -> updatePlayerAppearances(q, g));
        }
    }

    /** {@code updateNpcAppearances(player)} on its own, as content calls it mid-tick (Admins.java:2571-2576). */
    public void npcAppearancesNow(Player p) {
        world.viewEpoch++;
        ViewGenerator g = generators.of(p.profile);
        own(p);
        if (p.viewOut != null) {
            hostedView(p, () -> updateNpcAppearances(p, g));
        } else if (!p.viewNpcsOnly) {
            fastrsc.server.protocol.Outbox.Mark mark = p.hosted ? p.out.mark() : null;
            updateNpcAppearances(p, g);
            if (mark != null) {
                p.out.rollBack(mark);
            }
        }
        if (!p.attached.isEmpty()) {
            eachAttached(p, q -> updateNpcAppearances(q, g));
        }
    }

    private void update(Player p, ViewGenerator g) {
        updatePlayers(p, g);
        updatePlayerAppearances(p, g);
        updateNpcs(p, g);
        updateNpcAppearances(p, g);
        planScenery(p);
        updateGameObjects(p, g);
        updateWallObjects(p, g);
        updateGroundItems(p, g);
        sendClearLocations(p, g);
    }

    /** {@link #visibleRegions} around ({@code x}, {@code y}) into {@link #regions}. */
    private void loadRegions(int x, int y) {
        regionCount = visibleRegions(viewDistance, x, y, regions);
    }

    /**
     * {@code RegionManager.getVisibleRegions} (RegionManager.java:119-160): the player's region, then
     * the one beside it on each axis whose edge is within the view distance (in eighths), then the
     * corner: (0,0), (0,dy), (dx,0), (dx,dy).
     */
    public static int[] visibleRegions(int viewDistance, int x, int y) {
        int[] a = new int[4];
        int n = visibleRegions(viewDistance, x, y, a);
        return n == 4 ? a : java.util.Arrays.copyOf(a, n);
    }

    /** The visible regions into {@code a}; how many. */
    private static int visibleRegions(int viewDistance, int x, int y, int[] a) {
        int view = viewDistance << 3;
        int rx = x / 48;
        int ry = y / 48;
        int ox = x % 48;
        int oy = y % 48;
        int dx = ox <= view ? -1 : 48 - ox <= view ? 1 : 0;
        int dy = oy <= view ? -1 : 48 - oy <= view ? 1 : 0;
        // Upstream's set keeps the first of each region, but distinct offsets are distinct regions, so it never drops one.
        int n = 0;
        n = addRegion(a, n, rx, ry);
        if (dy != 0) {
            n = addRegion(a, n, rx, ry + dy);
        }
        if (dx != 0) {
            n = addRegion(a, n, rx + dx, ry);
            if (dy != 0) {
                n = addRegion(a, n, rx + dx, ry + dy);
            }
        }
        return n;
    }

    private static int addRegion(int[] a, int n, int rx, int ry) {
        int r = Regions.regionAt(rx, ry);
        if (r >= 0) {
            a[n++] = r;
        }
        return n;
    }

    /**
     * {@code Point.withinRange}: the truncated Euclidean distance (Point.java:210-217, :408-410), in integers: the floor of
     * the square root of {@code s} is at most {@code radius} exactly when {@code s < (radius + 1)²} ({@code ViewUpdaterTest}
     * checks it against upstream's doubles).
     */
    static boolean withinRange(int x1, int y1, int x2, int y2, int radius) {
        if (radius < 0) {
            return false;
        }
        long dx = x1 - x2;
        long dy = y1 - y2;
        long r = radius + 1L;
        return dx * dx + dy * dy < r * r;
    }

    /** {@code Mob.withinRange(Entity)}: within {@code VIEW_DISTANCE * 8 - 1} (Mob.java:367-372). */
    private boolean mobInRange(int x1, int y1, int x2, int y2) {
        return withinRange(x1, y1, x2, y2, viewDistance * 8 - 1);
    }

    /** {@code Point.withinGridRange}: the 8-tile cells within the view distance (Point.java:219-225). */
    private boolean withinGrid(int x1, int y1, int x2, int y2) {
        return withinGrid(x1, y1, x2, y2, viewDistance);
    }

    private static boolean withinGrid(int x1, int y1, int x2, int y2, int radius) {
        int dx = (x1 >> 3) - (x2 >> 3);
        int dy = (y1 >> 3) - (y2 >> 3);
        return dx <= radius && dx >= -radius && dy <= radius && dy >= -radius;
    }

    /**
     * {@code Mob.withinAuthenticRangeAdditionally} (Mob.java:377-385): an authentic client takes mobs within 15 tiles
     * only, its offsets being 5 bits, unless the view distance is 2 or less.
     */
    private boolean withinAuthenticRange(fastrsc.server.model.Mob m, Player p) {
        int radius = p.profile.maxViewRadius();
        return radius < 0 || viewDistance <= 2 || withinRange(m.x, m.y, p.x, p.y, radius);
    }

    // ---- players (GameStateUpdater.java:289-458) ----

    /** The view's midpoint, and the zone change past it (GameStateUpdater.java:292-301). */
    private void zone(Player p) {
        int[] mid = viewing.midpoint;
        if (mid != null) {
            if (!p.inBounds(mid[0] - 32, mid[1] - 32, mid[0] + 32, mid[1] + 32)) {
                setNextRegionLoad(p);
                // An attached session's view changes no zone the game reads (D-attach).
                if (!attachedView) {
                    changeZone(p);
                }
            }
        } else {
            setNextRegionLoad(p);
        }
    }

    private void updatePlayers(Player p, ViewGenerator g) {
        zone(p);
        if (p.profile.retroView()) {
            updatePlayersRetro(p, g);
            return;
        }
        Outbox o = writing;
        PlayerView v = viewing;
        Overheads ov = overheads(p);
        g.playersBegin(o, p.x, p.y, p.sprite, v.players.size());
        if (p.loggedIn) {
            int[] pk = packed;
            LocalPlayers local = v.players;
            for (int i = 0, n = local.size(); i < n; i++) {
                Player other = local.get(i);
                int k = local.indexAt(i);
                int b = pack(other, k);
                pk = packed;
                int ox = pk[b];
                int oy = pk[b + 1];
                int f = pk[b + 2];
                if (!withinAuthenticRange(ox, oy, p) || !mobInRange(p.x, p.y, ox, oy) || (f & LOGGED_IN) == 0 || k < 0
                        || (f & TELEPORTING) != 0 || invisibleTo(other, pk[b + 4], p) || (f & IN_COMBAT) != 0 || (f & MOVED) != 0) {
                    g.removed(o);
                    local.drop(i);
                } else if ((f & (MOVED | SPRITE_CHANGED)) == 0) {
                    g.kept(o);
                } else if ((f & SPRITE_CHANGED) != 0) {
                    g.turned(o, pk[b + 3]);
                }
            }
            local.compact();
            // playersInView's regions and order, without its list: its range test is mobInRange's, which the loop repeats.
            loadRegions(p.x, p.y);
            adding:
            for (int r = 0; r < regionCount; r++) {
                RegionPlayers in = regionPlayers(regions[r]);
                Player[] who = in.players;
                int[] at = in.indices;
                int[] fields = in.fields;
                for (int j = 0, n = in.size; j < n; j++) {
                    int b = j << STRIDE_SHIFT;
                    int ox = fields[b];
                    int oy = fields[b + 1];
                    if (!mobInRange(ox, oy, p.x, p.y)) {
                        continue;
                    }
                    Player other = who[j];
                    int k = at[j];
                    int f = fields[b + 2];
                    if (v.players.contains(other, k) || other == p || !withinAuthenticRange(ox, oy, p)
                            || (f & LOGGED_IN) == 0 || k < 0 || invisibleTo(other, fields[b + 4], p)
                            || ((f & TELEPORTING) != 0 && (f & IN_COMBAT) == 0)) {
                        continue;
                    }
                    // A deliberate deviation (design §2, U45): the view holds at most the client's own count, 251 for an
                    // authentic client as Jagex's server held it.
                    if (v.players.size() >= p.profile.maxPlayersInView()) {
                        break adding;
                    }
                    // Deliberate deviations (design §2, U254, U255, U256): one whose held overheads find no room stays out.
                    if (ov != null && !ov.mayAddPlayer(k, fights(p, other), p.profile)) {
                        continue;
                    }
                    g.playerAdded(o, p, k, ox - p.x, oy - p.y, fields[b + 3]);
                    v.players.add(other, k);
                }
            }
        }
        g.mobsEnd(o);
    }

    // ---- what the players' tests read, packed once an epoch ----

    /** The flags of a packed entry. */
    private static final int LOGGED_IN = 1;
    private static final int TELEPORTING = 2;
    private static final int IN_COMBAT = 4;
    private static final int MOVED = 8;
    private static final int SPRITE_CHANGED = 16;
    /** Any of a bubble, a projectile, a chat line, damage or a hits update. */
    private static final int UPDATES = 32;
    /** Ints a packed entry takes: x, y, the flags, the sprite, the group, the appearance id, two unused. */
    private static final int STRIDE_SHIFT = 3;

    /**
     * By server index, what the view's tests read of each player, as it stood when packed in the current view epoch.
     * Nothing in the update phase changes it but content's appearance update of its own, which bumps the epoch first
     * (playerAppearancesNow); the triggers the phase fires only queue their plugins' events (PlayerEvents.updateTimeouts).
     * So a player is read once an epoch, not once a viewer. Each entry
     * is checked against the player it was packed from: a view may still hold a player gone whose index another has
     * taken. The last entry is scratch, for a player with no index.
     */
    private int[] packed = new int[65 << STRIDE_SHIFT];
    private Player[] packedFrom = new Player[64];
    private int[] packedEpoch = new int[64];
    /** Under the test capability, every packed read is checked against the player's fields. */
    private boolean checkPacked;

    /** The view's own reads of each player are checked against its fields (the test capability). */
    public void checkPacked(boolean check) {
        this.checkPacked = check;
    }

    /** The offset in {@link #packed} of {@code p}'s entry, whose index is {@code k}; packed first if it is not this epoch's. */
    private int pack(Player p, int k) {
        if (k < 0) {
            int scratch = packedFrom.length << STRIDE_SHIFT;
            fill(scratch, p);
            return scratch;
        }
        if (k >= packedFrom.length) {
            int n = Math.max(packedFrom.length * 2, k + 1);
            packed = java.util.Arrays.copyOf(packed, (n + 1) << STRIDE_SHIFT);
            packedFrom = java.util.Arrays.copyOf(packedFrom, n);
            packedEpoch = java.util.Arrays.copyOf(packedEpoch, n);
        }
        int b = k << STRIDE_SHIFT;
        if (packedFrom[k] != p || packedEpoch[k] != world.viewEpoch) {
            fill(b, p);
            packedFrom[k] = p;
            packedEpoch[k] = world.viewEpoch;
        } else if (checkPacked) {
            int[] now = new int[1 << STRIDE_SHIFT];
            int[] was = java.util.Arrays.copyOfRange(packed, b, b + (1 << STRIDE_SHIFT));
            int[] keep = packed;
            packed = now;
            fill(0, p);
            packed = keep;
            if (!java.util.Arrays.equals(now, was)) {
                throw new IllegalStateException(p.username + " changed within view epoch " + world.viewEpoch + ": packed "
                        + java.util.Arrays.toString(was) + ", now " + java.util.Arrays.toString(now));
            }
        }
        return b;
    }

    private void fill(int b, Player p) {
        int[] pk = packed;
        pk[b] = p.x;
        pk[b + 1] = p.y;
        pk[b + 2] = (p.loggedIn ? LOGGED_IN : 0) | (p.teleporting ? TELEPORTING : 0) | (p.inCombat() ? IN_COMBAT : 0)
                | (p.hasMoved ? MOVED : 0) | (p.spriteChanged ? SPRITE_CHANGED : 0)
                | (p.actionBubble >= 0 || p.projectile != null || p.chat != null || p.damageUpdate != Mob.NO_DAMAGE || p.hpUpdate >= 0
                        ? UPDATES : 0);
        pk[b + 3] = p.sprite;
        pk[b + 4] = p.groupId;
        pk[b + 5] = p.appearanceId;
    }

    /** {@link #invisibleTo} for {@code p}, whose group is {@code group}, and a player viewer. */
    private static boolean invisibleTo(Player p, int group, Player viewer) {
        return group < viewer.groupId && p.cacheBool("invisible", false);
    }

    /** {@link #withinAuthenticRange} for a mob at ({@code x}, {@code y}). */
    private boolean withinAuthenticRange(int x, int y, Player p) {
        int radius = p.profile.maxViewRadius();
        return radius < 0 || viewDistance <= 2 || withinRange(x, y, p.x, p.y, radius);
    }

    /**
     * A region's players in last-move order, with their indices and their {@link #packed} entries, as they stood when
     * listed in the current view epoch.
     */
    private static final class RegionPlayers {
        Player[] players = new Player[8];
        int[] indices = new int[8];
        int[] fields = new int[8 << STRIDE_SHIFT];
        int size;
        int epoch = -1;
    }

    private final RegionPlayers[] regionPlayers = new RegionPlayers[fastrsc.world.map.WorldArea.REGIONS];

    /**
     * The region's players, listed once an epoch: the update phase moves no player ({@link #packed}). Each one listed is
     * packed too, and its entry kept with it, which a later {@link #pack} of it gives again within the epoch.
     */
    private RegionPlayers regionPlayers(int region) {
        RegionPlayers in = regionPlayers[region];
        if (in == null) {
            in = new RegionPlayers();
            regionPlayers[region] = in;
        }
        int e = world.viewEpoch;
        if (in.epoch == e && !checkPacked) {
            return in;
        }
        int n = 0;
        for (Player q = world.regions.firstPlayer(region); q != null; q = q.regionNext) {
            if (n == in.players.length) {
                in.players = java.util.Arrays.copyOf(in.players, n * 2);
                in.indices = java.util.Arrays.copyOf(in.indices, n * 2);
                in.fields = java.util.Arrays.copyOf(in.fields, (n * 2) << STRIDE_SHIFT);
            }
            if (in.epoch == e && (n >= in.size || in.players[n] != q || in.indices[n] != q.index)) {
                throw new IllegalStateException("region " + region + " changed within view epoch " + e + " at " + q.username);
            }
            in.players[n] = q;
            in.indices[n] = q.index;
            int b = pack(q, q.index);
            if (in.epoch == e && !java.util.Arrays.equals(packed, b, b + (1 << STRIDE_SHIFT), in.fields, n << STRIDE_SHIFT,
                    (n + 1) << STRIDE_SHIFT)) {
                throw new IllegalStateException("region " + region + " changed within view epoch " + e + " at " + q.username + "'s entry");
            }
            System.arraycopy(packed, b, in.fields, n << STRIDE_SHIFT, 1 << STRIDE_SHIFT);
            n++;
        }
        if (in.epoch == e && n != in.size) {
            throw new IllegalStateException("region " + region + " changed within view epoch " + e + ": " + in.size + " then " + n);
        }
        if (n < in.size) {
            java.util.Arrays.fill(in.players, n, in.size, null);
        }
        in.size = n;
        in.epoch = e;
        return in;
    }

    /**
     * {@code updatePlayers}' branch for 38 to 40 (GameStateUpdater.java:306-382). Every player shown is sent whole each
     * tick, and a known one that moved, fought, teleported or is logging out leaves the view (:320-328), to be shown anew
     * by the adding loop the same tick unless it is out of reach. Each one dropped is cleared by its index, but one that
     * fights or moved within range (:323-326), in a packet before the positions (:454-457). The viewer's own entry
     * (:335-339, :363-367) never comes: the view never holds its own player.
     *
     * <p>One dropped but not cleared and shown anew in the same pass keeps its known appearance, a
     * deliberate deviation (design §2, U81), so the appearance of a player who moves is not sent again every tick. The 38
     * client keeps such a player by its index (mudclient38-deob mudclient.java:2042-2064).
     */
    private void updatePlayersRetro(Player p, ViewGenerator g) {
        Outbox o = writing;
        PlayerView v = viewing;
        List<Player> sent = retroPlayers;
        sent.clear();
        retroKnown.clear();
        Overheads ov = overheads(p);
        int cleared = 0;
        if (p.loggedIn) {
            LocalPlayers local = v.players;
            for (int i = 0, n = local.size(); i < n; i++) {
                Player other = local.get(i);
                boolean inRange = withinAuthenticRange(other, p) && mobInRange(p.x, p.y, other.x, other.y);
                if (!inRange || !other.loggedIn || other.index < 0 || other.teleporting || invisibleTo(other, p) || other.inCombat()
                        || other.hasMoved || other.unregistering) {
                    if ((!other.hasMoved || !inRange) && !other.inCombat()) {
                        clearedIndices[cleared++] = other.index;
                    } else {
                        retroKnown.put(other, local.knownAt(i));
                    }
                    local.drop(i);
                } else {
                    sent.add(other);
                }
            }
            local.compact();
            loadRegions(p.x, p.y);
            adding:
            for (int k = 0; k < regionCount; k++) {
                for (Player other = world.regions.firstPlayer(regions[k]); other != null; other = other.regionNext) {
                    if (!mobInRange(other.x, other.y, p.x, p.y) || v.players.contains(other) || other == p
                            || !withinAuthenticRange(other, p) || !other.loggedIn || other.unregistering || other.index < 0
                            || invisibleTo(other, p) || (other.teleporting && !other.inCombat())) {
                        continue;
                    }
                    // The cap tested before the add, as in updatePlayers, a deliberate deviation (design §2, U45).
                    if (v.players.size() >= p.profile.maxPlayersInView()) {
                        break adding;
                    }
                    // Deliberate deviations (design §2, U254, U255, U256): one whose held overheads find no room stays out.
                    if (ov != null && !ov.mayAddPlayer(other.index, fights(p, other), p.profile)) {
                        continue;
                    }
                    sent.add(other);
                    v.players.add(other);
                    Long known = retroKnown.get(other);
                    if (known != null) {
                        v.players.known(other, known);
                    }
                }
            }
        }
        if (cleared > 0) {
            g.mobsCleared(o, false, clearedIndices, cleared);
        }
        g.retroPlayersBegin(o, p.index, p.x, p.y, p.sprite);
        for (Player other : sent) {
            g.playerAdded(o, p, other.index, other.x - p.x, other.y - p.y, other.sprite);
        }
        g.mobsEnd(o);
    }

    /** {@code Player.setNextRegionLoad} (Player.java:653-667). */
    private void setNextRegionLoad(Player p) {
        int lx = p.x + 2304;
        int ly = p.y + 1776;
        int sx = (lx + 24) / 48;
        int sy = (ly + 24) / 48;
        viewing.midpoint = new int[] {sx * 48 - 2304, sy * 48 - 1776};
    }

    /** {@code Player.changeZone} (Player.java:1974-1979): the wine fermentation's plugin, on the retro wine worlds. */
    private void changeZone(Player p) {
        int restrict = config.game().restrictItemId();
        if (config.retro().fermentedWine() || (restrict >= 0 && restrict < CHEESE)) {
            world.changeZone.accept(p);
        }
    }

    /** {@code RegionManager.getLocalPlayers} (RegionManager.java:50-60), around a mob at ({@code x}, {@code y}). */
    public static List<Player> playersInView(GameWorld world, int x, int y) {
        List<Player> out = new ArrayList<>();
        addPlayersInView(world, x, y, new int[4], out);
        return out;
    }

    /** {@link #playersInView} added to {@code out}, in its order; {@code regions}, four ints, is scratch. */
    public static void addPlayersInView(GameWorld world, int x, int y, int[] regions, List<Player> out) {
        int viewDistance = world.config.client().viewDistance();
        int n = visibleRegions(viewDistance, x, y, regions);
        for (int k = 0; k < n; k++) {
            for (Player q = world.regions.firstPlayer(regions[k]); q != null; q = q.regionNext) {
                if (withinRange(q.x, q.y, x, y, viewDistance * 8 - 1)) {
                    out.add(q);
                }
            }
        }
    }

    /**
     * {@code Player.isInvisibleTo}: invisible and of higher rank (Player.java:3667-3696); to anything but a
     * player, any invisible player is.
     */
    public static boolean invisibleTo(Player p, fastrsc.server.model.Mob observer) {
        // Both tests are pure and never throw, so the cheap one goes first.
        return higherRankThan(p, observer) && p.cacheBool("invisible", false);
    }

    /** {@code Player.isInvulnerableTo} (Player.java:3704-3713). */
    public static boolean invulnerableTo(Player p, fastrsc.server.model.Mob observer) {
        return higherRankThan(p, observer) && p.cacheBool("invulnerable", false);
    }

    /** {@code Player.hasHigherRankThan} (Player.java:3667-3677): above any non-player, else a lower group id. */
    private static boolean higherRankThan(Player p, fastrsc.server.model.Mob observer) {
        return !(observer instanceof Player obs) || p.groupId < obs.groupId;
    }

    // ---- appearances (GameStateUpdater.java:580-1046) ----

    /**
     * Per appearance of {@link #updates}, in its order: the position of its player's entry in the view, -1 for the
     * viewer's own, and the appearance id the entry knew before, to put back if it is not sent.
     */
    private int[] appearanceSlot = new int[16];
    private long[] appearanceWas = new long[16];

    /**
     * {@code updatePlayerAppearances} (GameStateUpdater.java:580-670), but for the appearances the client's buffer has no
     * room for, a deliberate deviation (design §2, U101). Each one left out stays not
     * sent, its entry knowing the appearance it knew before, and goes first in the next update, after the viewer's own,
     * in its order; one that has left the view meanwhile is forgotten. The viewer's own, and the first of a player with
     * a chat line or a bubble this tick, are never left out ({@code PlayerUpdates.pinned}).
     */
    private void updatePlayerAppearances(Player p, ViewGenerator g) {
        ViewGenerator.PlayerUpdates u = updates.clear();
        PlayerView v = viewing;
        Overheads ov = overheads(p);
        if (ov != null) {
            ov.tickPlayers(v.players, world.tick());
        }
        // A bubble of an item the client lacks is not sent, a deliberate deviation (design §2, U260).
        if (p.actionBubble >= 0 && p.profile.hasItem(p.actionBubble)) {
            u.bubbles.add(p);
        }
        if (p.projectile != null && p.index >= 0 && p.projectile.victim().index() != -1) {
            u.projectiles.add(p);
        }
        // The player's own line, unless muted, and unless its client echoes its own public chat and no plugin said it
        // (GameStateUpdater.java:599-616).
        if (p.chat != null && (!p.chat.muted() || p.hasElevatedPrivileges())) {
            boolean echoed = p.profile.echoesOwnChat() && (p.chat.recipient() == null || p.chat.recipient().isPlayer());
            if (!echoed || p.pluginChat) {
                u.chats.add(p);
            }
        }
        if (p.damageUpdate != Mob.NO_DAMAGE) {
            u.damages.add(p);
        }
        if (p.appearanceChanged || v.ownAppearanceDeferred) {
            appearance(u, p, -1, 0);
        }
        v.ownAppearanceDeferred = false;
        if (p.hpUpdate >= 0) {
            u.hpUpdates.add(p);
        }
        LocalPlayers local = v.players;
        for (int j = 0; j < v.deferredCount; j++) {
            Player d = v.deferred[j];
            v.deferred[j] = null;
            int i = local.positionOf(d, v.deferredIndex[j]);
            if (i < 0) {
                continue;
            }
            int b = pack(d, local.indexAt(i));
            long was = local.knownAt(i);
            if (local.appearanceChanged(i, packed[b + 5])) {
                appearance(u, d, i, was);
                if (was == LocalPlayers.UNKNOWN) {
                    u.firstAppearances.add(d);
                }
            }
        }
        v.deferredCount = 0;
        // PRIVACY_BLOCK_CHAT_MESSAGES (GameStateUpdater.java:632-635): 0 none, 1 non-friends, 2 all.
        boolean blockAll = p.privacySetting(0) == 2;
        boolean blockNone = p.privacySetting(0) == 0;
        for (int i = 0, n = local.size(); i < n; i++) {
            Player other = local.get(i);
            int b = pack(other, local.indexAt(i));
            int[] pk = packed;
            if ((pk[b + 2] & UPDATES) != 0) {
                if (other.actionBubble >= 0 && p.profile.hasItem(other.actionBubble)) {
                    u.bubbles.add(other);
                }
                if (other.projectile != null) {
                    u.projectiles.add(other);
                }
                if (other.chat != null && chatShown(p, other, blockAll, blockNone)) {
                    if (!other.chat.muted() || p.hasElevatedPrivileges()) {
                        u.chats.add(other);
                        if (world.feed != null && !p.hosted && !attachedView) {
                            world.feed.heardPublic(p, other);
                        }
                    }
                }
                if (other.damageUpdate != Mob.NO_DAMAGE) {
                    u.damages.add(other);
                }
                if (other.hpUpdate >= 0) {
                    u.hpUpdates.add(other);
                }
            }
            long was = local.knownAt(i);
            if (local.appearanceChanged(i, pk[b + 5])) {
                appearance(u, other, i, was);
                if (was == LocalPlayers.UNKNOWN) {
                    u.firstAppearances.add(other);
                }
            }
        }
        if (ov != null) {
            // Deliberate deviations (design §2, U254, U255, U256): each kind stays within the client's overhead slots.
            int slots = p.profile.overheadSlots();
            capPlayers(p, ov, Overheads.BUBBLES, u.bubbles, slots);
            capPlayers(p, ov, Overheads.BARS, u.damages, slots);
            capPlayerChats(p, ov, u, slots);
            // A deliberate deviation (design §2, U261): the projectiles in flight stay within the client's slots for them.
            capShots(p, ov, u.projectiles, p.profile.projectileSlots());
        }
        if (keepsHeard(p)) {
            for (int i = 0, n = u.chats.size(); i < n; i++) {
                v.heardPlayer(u.chats.get(i).index);
            }
        }
        if (!p.loggedIn || u.count() == 0) {
            return;
        }
        g.playerUpdates(writing, p, u);
        if (!u.deferred.isEmpty()) {
            defer(v, u, appearanceSlot, appearanceWas);
        }
    }

    /**
     * Whether {@code viewer} is shown {@code speaker}'s chat line by the privacy test (GameStateUpdater.java:646-650):
     * {@code (friend && !blockAll || !friend && blockNone) && !ignoring}, or either is a moderator, or the line has a
     * recipient. Every term is pure, so they are taken cheapest first, and the friend and ignore lists only when the
     * outcome turns on them: with every line blocked the first clause is false, with none it is {@code !ignoring}. The
     * speaker's hash is read only for a friend list that is not empty.
     */
    static boolean chatShown(Player viewer, Player speaker, boolean blockAll, boolean blockNone) {
        if (viewer.isMod() || speaker.isMod() || speaker.chat.recipient() != null) {
            return true;
        }
        if (blockAll) {
            return false;
        }
        if (!blockNone && (viewer.friends.isEmpty() || !viewer.friends.containsKey(speaker.usernameHash))) {
            return false;
        }
        return !viewer.ignores.contains(speaker.usernameHash);
    }

    /**
     * The overheads of {@code viewing}, which a trusted seat's has none of: no client draws them. A hosted-family
     * channel's has its custom client's, as its VIEW is that client's (D-hosted-family). Null for none.
     */
    private Overheads overheads(Player p) {
        return p.hosted && p.viewOut == null ? null : viewing.overheads();
    }

    /** Whether {@code m} fights {@code viewer}: its opponent, or the one whose opponent it is. */
    private static boolean fights(Player viewer, Mob m) {
        return m == viewer.opponent || m.opponent == viewer;
    }

    private static int distance(Player viewer, Mob m) {
        return Math.min(0x7FFF, Math.max(Math.abs(m.x - viewer.x), Math.abs(m.y - viewer.y)));
    }

    private boolean[] kept(int n) {
        if (kept.length < n) {
            kept = new boolean[n];
            byDistance = new int[n];
        }
        return kept;
    }

    /**
     * Of {@code list}'s {@code kind}, bars or bubbles, those the viewer's client has room for: the viewer's own, those
     * shown already, then a bar of the viewer's fight, then the rest nearest first, the view's order between those as
     * near, as far as the slots go. The rest are not sent: deliberate deviations (design §2, U254, U255).
     */
    private void capPlayers(Player p, Overheads ov, int kind, List<Player> list, int slots) {
        int n = list.size();
        boolean[] keep = kept(n);
        int fresh = 0;
        for (int i = 0; i < n; i++) {
            Player q = list.get(i);
            if (q == p) {
                keep[i] = true;
            } else if (ov.isLivePlayer(kind, q.index) || kind == Overheads.BARS && fights(p, q)) {
                keep[i] = ov.showPlayer(kind, q.index, true, slots);
            } else {
                keep[i] = false;
                byDistance[fresh++] = distance(p, q) << 16 | i;
            }
        }
        if (fresh > ov.room(kind, slots)) {
            java.util.Arrays.sort(byDistance, 0, fresh);
        }
        for (int j = 0; j < fresh; j++) {
            int i = byDistance[j] & 0xFFFF;
            keep[i] = ov.showPlayer(kind, list.get(i).index, false, slots);
        }
        int w = 0;
        for (int i = 0; i < n; i++) {
            if (keep[i]) {
                list.set(w++, list.get(i));
            }
        }
        while (list.size() > w) {
            list.removeLast();
        }
    }

    /**
     * Of {@code list}'s casters, those whose projectile the viewer's client has room for in its scene: the viewer's own;
     * a caster whose last is in flight still, the new one taking its sprite; then those aimed at the viewer; then the rest
     * nearest first, the view's order between those as near, as far as the slots go. The rest are not sent, and only what
     * the viewer is shown changes: a deliberate deviation (design §2, U261).
     */
    private <M extends Mob> void capShots(Player p, Overheads ov, List<M> list, int slots) {
        int n = list.size();
        boolean[] keep = kept(n);
        int fresh = 0;
        for (int i = 0; i < n; i++) {
            M q = list.get(i);
            if (q == p) {
                keep[i] = true;
            } else if (liveShot(ov, q) || q.projectile.victim() == p) {
                keep[i] = showShot(ov, q, true, slots);
            } else {
                keep[i] = false;
                byDistance[fresh++] = distance(p, q) << 16 | i;
            }
        }
        if (fresh > ov.room(Overheads.PROJECTILES, slots)) {
            java.util.Arrays.sort(byDistance, 0, fresh);
        }
        for (int j = 0; j < fresh; j++) {
            int i = byDistance[j] & 0xFFFF;
            keep[i] = showShot(ov, list.get(i), false, slots);
        }
        int w = 0;
        for (int i = 0; i < n; i++) {
            if (keep[i]) {
                list.set(w++, list.get(i));
            }
        }
        while (list.size() > w) {
            list.removeLast();
        }
    }

    private static boolean liveShot(Overheads ov, Mob q) {
        return q instanceof Npc n ? ov.isLiveNpc(Overheads.PROJECTILES, n) : ov.isLivePlayer(Overheads.PROJECTILES, q.index());
    }

    private static boolean showShot(Overheads ov, Mob q, boolean pinned, int slots) {
        return q instanceof Npc n ? ov.showNpc(Overheads.PROJECTILES, n, pinned, slots)
                : ov.showPlayer(Overheads.PROJECTILES, q.index(), pinned, slots);
    }

    /** {@link #capPlayers} of the NPCs' bars, a deliberate deviation (design §2, U254). */
    private void capNpcBars(Player p, Overheads ov, List<Npc> list, int slots) {
        int n = list.size();
        boolean[] keep = kept(n);
        int fresh = 0;
        for (int i = 0; i < n; i++) {
            Npc q = list.get(i);
            if (ov.isLiveNpc(Overheads.BARS, q) || fights(p, q)) {
                keep[i] = ov.showNpc(Overheads.BARS, q, true, slots);
            } else {
                keep[i] = false;
                byDistance[fresh++] = distance(p, q) << 16 | i;
            }
        }
        if (fresh > ov.room(Overheads.BARS, slots)) {
            java.util.Arrays.sort(byDistance, 0, fresh);
        }
        for (int j = 0; j < fresh; j++) {
            int i = byDistance[j] & 0xFFFF;
            keep[i] = ov.showNpc(Overheads.BARS, list.get(i), false, slots);
        }
        int w = 0;
        for (int i = 0; i < n; i++) {
            if (keep[i]) {
                list.set(w++, list.get(i));
            }
        }
        while (list.size() > w) {
            list.removeLast();
        }
    }

    /**
     * The players' chat lines of {@code u} within the client's slots, a deliberate deviation (design §2, U256): the
     * viewer's own; then those that waited and now find room, in their order, each speaker's oldest; then the lines said
     * now in the view's order, each that finds its speaker shown already or a slot free, and whose speaker has none
     * waiting. Every other line waits in the viewer's queue, in order. A line said to the viewer takes the pinned slots.
     */
    private void capPlayerChats(Player p, Overheads ov, ViewGenerator.PlayerUpdates u, int slots) {
        List<Player> now = chatsNow;
        now.clear();
        for (int i = 0, n = u.chats.size(); i < n; i++) {
            now.add(u.chats.get(i));
        }
        u.chats.clear();
        u.chatLines.clear();
        int from = 0;
        if (!now.isEmpty() && now.getFirst() == p) {
            u.chats.add(p);
            u.chatLines.add(null);
            from = 1;
        }
        long st = ++stamp;
        if (ov.waiting() > 0) {
            ov.showWaitingPlayers(p, viewing.players, slots, u.chats, u.chatLines, shownPlayers, heldPlayers, st);
        }
        for (int i = from, n = now.size(); i < n; i++) {
            Player q = now.get(i);
            int k = q.index;
            Mob.ChatLine line = q.chat;
            if (shownPlayers.get(k) == st && waitedLine(u, q) == line) {
                continue;
            }
            if (shownPlayers.get(k) == st || heldPlayers.get(k) == st || !ov.showPlayer(Overheads.CHAT, k, line.recipient() == p, slots)) {
                ov.hold(q, k, line, slots);
                heldPlayers.set(k, st);
            } else {
                u.chats.add(q);
                u.chatLines.add(null);
            }
        }
        now.clear();
    }

    /** The line that waited which {@code u} shows {@code q}, or null. */
    private static Mob.ChatLine waitedLine(ViewGenerator.PlayerUpdates u, Player q) {
        for (int i = 0, n = u.chats.size(); i < n; i++) {
            if (u.chats.get(i) == q) {
                return u.chatLines.get(i);
            }
        }
        return null;
    }

    /** {@link #capPlayerChats} of the NPCs' lines in {@code chats}, those that waited marked in {@code waited}. */
    private void capNpcChats(Player p, Overheads ov, List<Npc> chats, List<Mob.ChatLine> waited, int slots) {
        List<Npc> now = npcChatsNow;
        now.clear();
        for (int i = 0, n = chats.size(); i < n; i++) {
            now.add(chats.get(i));
        }
        chats.clear();
        long st = ++stamp;
        if (ov.waiting() > 0) {
            ov.showWaitingNpcs(p, viewing.npcs, slots, chats, waited, shownNpcs, heldNpcs, st);
        }
        for (int i = 0, n = now.size(); i < n; i++) {
            Npc q = now.get(i);
            int k = q.index;
            Mob.ChatLine line = q.chat;
            if (shownNpcs.get(k) == st && waitedNpcLine(chats, waited, q) == line) {
                continue;
            }
            if (shownNpcs.get(k) == st || heldNpcs.get(k) == st || !ov.showNpc(Overheads.CHAT, q, line.recipient() == p, slots)) {
                ov.hold(q, k, line, slots);
                heldNpcs.set(k, st);
            } else {
                chats.add(q);
                waited.add(null);
            }
        }
        now.clear();
    }

    private static Mob.ChatLine waitedNpcLine(List<Npc> chats, List<Mob.ChatLine> waited, Npc q) {
        for (int i = 0, n = chats.size(); i < n; i++) {
            if (chats.get(i) == q) {
                return waited.get(i);
            }
        }
        return null;
    }

    /** {@code a}'s appearance into {@code u}, its entry at {@code slot} having known {@code was}. */
    private void appearance(ViewGenerator.PlayerUpdates u, Player a, int slot, long was) {
        int n = u.appearances.size();
        if (n == appearanceSlot.length) {
            appearanceSlot = java.util.Arrays.copyOf(appearanceSlot, n * 2);
            appearanceWas = java.util.Arrays.copyOf(appearanceWas, n * 2);
        }
        appearanceSlot[n] = slot;
        appearanceWas[n] = was;
        u.appearances.add(a);
    }

    /** The appearances the generator left out, {@code u.deferred} in {@code u.appearances}' order, not sent and kept. */
    private static void defer(PlayerView v, ViewGenerator.PlayerUpdates u, int[] slots, long[] was) {
        LocalPlayers local = v.players;
        List<Player> left = u.deferred;
        int j = 0;
        for (int n = 0, size = u.appearances.size(); n < size && j < left.size(); n++) {
            Player a = u.appearances.get(n);
            if (a != left.get(j)) {
                continue;
            }
            j++;
            int slot = slots[n];
            if (slot < 0) {
                v.ownAppearanceDeferred = true;
            } else {
                local.setKnownAt(slot, was[n]);
                v.defer(a, local.indexAt(slot));
            }
        }
        if (j != left.size()) {
            throw new IllegalStateException("deferred appearances out of the update's order: " + left);
        }
    }

    /** {@code Player.getIcon} (Player.java:3519-3554): an admin's chosen icon, else the rank's. */
    public static int icon(GameWorld world, Player p) {
        if (p.preferredIcon != -1 && p.isAdmin()) {
            return p.preferredIcon;
        }
        ServerConfig config = world.config;
        if (config.custom().wantCustomRankDisplay()) {
            if (p.isAdmin()) {
                return 0x0100FF00;
            }
            if (p.isMod()) {
                return 0x010000FF;
            }
            if (p.groupId == 5) {
                return 0x01FF0000;
            }
            if (p.groupId == 7) {
                return 0x014D33BD;
            }
            if (p.isPlayerMod()) {
                return 0x03FFFFFF;
            }
            return 0;
        }
        if (p.isAdmin()) {
            return 0x02FFFFFF;
        }
        if (p.isMod() || p.isPlayerMod()) {
            return 0x03FFFFFF;
        }
        return 0;
    }

    /**
     * {@code Player.getIconAuthentic} (Player.java:3557-3587): the icon an admin, a moderator, a developer or an event
     * runner chose, or one a player moderator chose that is not the admin's crown, as a byte; else the crown (2) for the
     * first four, the player moderator's (1), else none.
     */
    public static int iconAuthentic(Player p) {
        int g = p.groupId;
        boolean staff = g >= 0 && g <= 3 || g == 5 || g == 7;
        if (p.preferredIcon != -1) {
            byte chosen = (byte) (p.preferredIcon & 0xFF);
            if (staff || g == 8 && chosen != 2) {
                return chosen;
            }
        }
        if (staff) {
            return 2;
        }
        return g == 8 ? 1 : 0;
    }

    /**
     * {@code Formulae.getCombatlevel} on the max levels, not special (Formulae.java:400-443), with the
     * world's non-melee mask.
     */
    public int combatLevel(Player p) {
        return combatLevel(world, p);
    }

    public static int combatLevel(GameWorld world, Player p) {
        return combatLevel(world, p.maxLevel);
    }

    /** {@code Formulae.getCombatlevel(mob, maxStats, false)} on any mob's maxima: an NPC's are its {@code maxStatsMob}. */
    public static int combatLevel(GameWorld world, int[] s) {
        ServerConfig config = world.config;
        if (config.retro().dividedGoodEvil()) {
            throw new UnsupportedOperationException("divided good and evil skills are not modelled");
        }
        return combatLevel(s, config.game().combatLevelNonMeleeMask());
    }

    /**
     * {@code Formulae.getCombatlevel} on max levels {@code s} in the authentic skill order, not special, with the
     * conf's {@code combat_level_non_melee_mask} (ranged 1, magic 2, prayer 4) (Formulae.java:400-443). The staff
     * pages sort by it in SQL (backbone's {@code Users.combatLevelSql}, held equal to this by its {@code
     * CombatLevelSqlTest}): a change here is made there too.
     */
    public static int combatLevel(int[] s, int mask) {
        int ranged = mask & 1;
        int magic = (mask & 2) >> 1;
        int prayer = (mask & 4) >> 2;
        double attack = s[0] + s[2];
        double defense = s[1] + s[3];
        double mage = s[5] * prayer + s[6] * magic;
        mage /= 8D;
        double range = s[4] * ranged;
        double level;
        if (attack < range * 1.5D) {
            level = (2 * defense + 3 * range) / 8D + mage;
        } else {
            level = (attack + defense) / 4D + mage;
        }
        return (int) Math.floor(level);
    }

    // ---- NPCs (GameStateUpdater.java:144-287) ----

    private void updateNpcs(Player p, ViewGenerator g) {
        if (p.profile.retroView()) {
            updateNpcsRetro(p, g);
            return;
        }
        PlayerView v = viewing;
        Outbox o = writing;
        LocalNpcs local = v.npcs;
        Overheads ov = overheads(p);
        local.compact();
        g.npcsBegin(o, local.size());
        for (int i = 0, size = local.size(); i < size; i++) {
            Npc n = local.get(i);
            // An invisible NPC is removed, and then also gets the entry below for whatever else it did this tick
            // (GameStateUpdater.java:211-235).
            boolean invisible = npcInvisibleTo(n, p);
            if (invisible) {
                local.remove(i);
                g.removed(o);
            }
            // A fighting NPC is sent anew every tick: its sprite past 7 fits no movement update (GameStateUpdater.java:218-223).
            if (!withinAuthenticRange(n, p) || !mobInRange(p.x, p.y, n.x, n.y) || n.removed || n.teleporting || n.inCombat()
                    || n.respawning) {
                // An invisible one is removed once, a deliberate deviation (design §2, U19).
                if (!invisible) {
                    local.remove(i);
                    g.removed(o);
                }
            } else if (n.hasMoved) {
                g.moved(o, n.sprite);
            } else if (n.spriteChanged) {
                g.turned(o, n.sprite);
            } else {
                g.kept(o);
            }
        }
        local.compact();
        // npcsInView's regions and order, without its list.
        loadRegions(p.x, p.y);
        adding:
        for (int k = 0; k < regionCount; k++) {
            RegionNpcs in = regionNpcs(regions[k]);
            Npc[] npcs = in.npcs;
            int[] tiles = in.tiles;
            for (int j = 0, size = in.size; j < size; j++) {
                int nx = tiles[2 * j];
                int ny = tiles[2 * j + 1];
                if (!mobInRange(nx, ny, p.x, p.y)) {
                    continue;
                }
                Npc n = npcs[j];
                // One the client has no id for is never added, a deliberate deviation (design §2, U260).
                if (npcInvisibleTo(n, p) || !p.profile.hasNpc(n.id)) {
                    continue;
                }
                if (n.id == NED_BOAT && !p.cache.containsKey("ned_hired")) {
                    continue;
                }
                if (v.npcs.contains(n) || n.removed || n.respawning || !withinAuthenticRange(nx, ny, p)) {
                    continue;
                } else if (v.npcs.size() >= 255) {
                    break adding;
                }
                // Deliberate deviations (design §2, U254, U256): one whose held overheads find no room stays out.
                if (ov != null && !ov.mayAddNpc(n, fights(p, n), p.profile)) {
                    continue;
                }
                g.npcAdded(o, p.profile.npcIndex(n.index), nx - p.x, ny - p.y, n.sprite, n.id);
                if (!config.game().breakNpcLocationCache()) {
                    v.npcs.add(n);
                }
            }
        }
        g.mobsEnd(o);
    }

    /** A region's NPCs in last-move order, with their tiles, as they stood when listed in the current view epoch. */
    private static final class RegionNpcs {
        Npc[] npcs = new Npc[8];
        /** Each one's x and y. */
        int[] tiles = new int[16];
        int size;
        int epoch = -1;
    }

    private final RegionNpcs[] regionNpcs = new RegionNpcs[fastrsc.world.map.WorldArea.REGIONS];

    /**
     * The region's NPCs, listed once an epoch, as {@link #regionPlayers} lists its players: nothing in the update phase
     * moves an NPC but a plugin, which bumps the epoch first. Under the test capability each listing is made again and
     * checked against the one it stands for.
     */
    private RegionNpcs regionNpcs(int region) {
        RegionNpcs in = regionNpcs[region];
        if (in == null) {
            in = new RegionNpcs();
            regionNpcs[region] = in;
        }
        int e = world.viewEpoch;
        if (in.epoch == e && !checkPacked) {
            return in;
        }
        int n = 0;
        for (Npc q = world.regions.firstNpc(region); q != null; q = world.regions.next(q)) {
            if (n == in.npcs.length) {
                in.npcs = java.util.Arrays.copyOf(in.npcs, n * 2);
                in.tiles = java.util.Arrays.copyOf(in.tiles, n * 4);
            }
            if (in.epoch == e && (n >= in.size || in.npcs[n] != q || in.tiles[2 * n] != q.x || in.tiles[2 * n + 1] != q.y)) {
                throw new IllegalStateException("region " + region + "'s NPCs changed within view epoch " + e + " at NPC " + q.index);
            }
            in.npcs[n] = q;
            in.tiles[2 * n] = q.x;
            in.tiles[2 * n + 1] = q.y;
            n++;
        }
        if (in.epoch == e && n != in.size) {
            throw new IllegalStateException("region " + region + "'s NPCs changed within view epoch " + e + ": " + in.size + " then " + n);
        }
        if (n < in.size) {
            java.util.Arrays.fill(in.npcs, n, in.size, null);
        }
        in.size = n;
        in.epoch = e;
        return in;
    }

    /**
     * {@code updateNpcs}' branch for 38 to 40 (GameStateUpdater.java:148-198). Every NPC shown is sent whole each tick.
     * A known one out of reach, removed, respawning, teleporting or fighting leaves the view, and is cleared unless it
     * fights the viewer (:156-161), in a packet before the positions (:283-285); a fighting one is shown anew by the
     * adding loop, which passes over a teleporting NPC that is not fighting (:176-178).
     *
     * <p>Two deliberate deviations (design §2, U53, U82). An NPC is named by its index modulo the client's, as its chat and
     * its damage are (:513, :527; U53). And an NPC invisible to the viewer leaves the view and is not shown, as in the
     * modern loop (:211, U82).
     */
    private void updateNpcsRetro(Player p, ViewGenerator g) {
        PlayerView v = viewing;
        Outbox o = writing;
        List<Npc> sent = retroNpcs;
        sent.clear();
        int cleared = 0;
        Overheads ov = overheads(p);
        LocalNpcs local = v.npcs;
        local.compact();
        for (int i = 0, size = local.size(); i < size; i++) {
            Npc n = local.get(i);
            if (!withinAuthenticRange(n, p) || !mobInRange(p.x, p.y, n.x, n.y) || n.removed || n.respawning || n.teleporting
                    || n.inCombat() || npcInvisibleTo(n, p)) {
                if (!n.inCombat() || n.opponent != p) {
                    clearedIndices[cleared++] = p.profile.npcIndex(n.index);
                }
                local.remove(i);
            } else {
                sent.add(n);
            }
        }
        local.compact();
        loadRegions(p.x, p.y);
        adding:
        for (int k = 0; k < regionCount; k++) {
            for (Npc n = world.regions.firstNpc(regions[k]), next; n != null; n = next) {
                next = world.regions.next(n);
                if (!mobInRange(n.x, n.y, p.x, p.y)) {
                    continue;
                }
                if (v.npcs.contains(n) || n.removed || n.respawning || n.id == NED_BOAT && !p.cache.containsKey("ned_hired")
                        || !withinAuthenticRange(n, p) || (n.teleporting && !n.inCombat()) || npcInvisibleTo(n, p)
                        // One the client has no id for is never added, a deliberate deviation (design §2, U260).
                        || !p.profile.hasNpc(n.id)) {
                    continue;
                } else if (v.npcs.size() >= 255) {
                    break adding;
                }
                // Deliberate deviations (design §2, U254, U256): one whose held overheads find no room stays out.
                if (ov != null && !ov.mayAddNpc(n, fights(p, n), p.profile)) {
                    continue;
                }
                sent.add(n);
                if (!config.game().breakNpcLocationCache()) {
                    v.npcs.add(n);
                }
            }
        }
        if (cleared > 0) {
            g.mobsCleared(o, true, clearedIndices, cleared);
        }
        g.npcsBegin(o, 0);
        for (Npc n : sent) {
            g.npcAdded(o, p.profile.npcIndex(n.index), n.x - p.x, n.y - p.y, n.sprite, n.id);
        }
        g.mobsEnd(o);
    }

    /**
     * {@code updateNpcAppearances} (GameStateUpdater.java:460-578) for what is modelled: each known NPC's chat line, its
     * damage this tick, and the projectiles it fired.
     */
    private void updateNpcAppearances(Player p, ViewGenerator g) {
        List<Npc> chats = npcChats;
        List<Npc> damaged = npcDamages;
        List<Npc> projectiles = npcProjectiles;
        List<Mob.ChatLine> waited = npcWaited;
        chats.clear();
        damaged.clear();
        projectiles.clear();
        waited.clear();
        LocalNpcs local = viewing.npcs;
        local.compact();
        Overheads ov = overheads(p);
        if (ov != null) {
            ov.tickNpcs(local, world.tick());
        }
        for (int i = 0, size = local.size(); i < size; i++) {
            Npc n = local.get(i);
            if (n.chat != null) {
                chats.add(n);
            }
            if (n.damageUpdate != Mob.NO_DAMAGE) {
                damaged.add(n);
            }
            if (n.projectile != null && n.projectile.victim().index() != -1) {
                projectiles.add(n);
            }
        }
        if (ov != null) {
            // Deliberate deviations (design §2, U254, U256): the bars and the lines stay within the client's overhead slots.
            int slots = p.profile.overheadSlots();
            capNpcBars(p, ov, damaged, slots);
            capNpcChats(p, ov, chats, waited, slots);
            // A deliberate deviation (design §2, U261): only the custom client is shown an NPC's projectile.
            if (p.profile.customClient()) {
                capShots(p, ov, projectiles, p.profile.projectileSlots());
            }
        }
        if (keepsHeard(p)) {
            for (int i = 0, n = chats.size(); i < n; i++) {
                viewing.heardNpc(chats.get(i).index);
            }
        }
        g.npcUpdates(writing, p, chats, waited, damaged, projectiles);
    }

    /** {@code RegionManager.getLocalNpcs} (RegionManager.java:68-78). */
    public List<Npc> npcsInView(Player p) {
        List<Npc> out = new ArrayList<>();
        for (int r : visibleRegions(viewDistance, p.x, p.y)) {
            for (Npc n = world.regions.firstNpc(r); n != null; n = world.regions.next(n)) {
                if (mobInRange(n.x, n.y, p.x, p.y)) {
                    out.add(n);
                }
            }
        }
        return out;
    }

    private boolean npcInvisibleTo(Npc n, Player p) {
        return npcInvisibleTo(world, n, p);
    }

    /** Whether the world may hide an NPC of {@code id} from some players ({@link #npcHidden}). */
    public static boolean mayHide(int id) {
        return id == NED_BOAT || id == BIGGUM_NPC || id == ASH;
    }

    /** {@link #npcHidden}'s answers: not hidden; kept from the view; not added to it, kept where it holds it already. */
    public static final int SHOWN = 0;
    public static final int HIDDEN = 1;
    public static final int NOT_ADDED = 2;

    /**
     * Whether {@code n} is kept from {@code p}'s view though in range ({@link #updateNpcs}): invisible to it, or the Ned
     * boat it has not hired, which is not added. For the hosted engine's seats, whose view the engine makes itself.
     */
    public static int npcHidden(GameWorld world, Npc n, Player p) {
        if (npcInvisibleTo(world, n, p)) {
            return HIDDEN;
        }
        return n.id == NED_BOAT && !p.cache.containsKey("ned_hired") ? NOT_ADDED : SHOWN;
    }

    /** {@code Npc.isInvisibleTo} (Npc.java:867-893). */
    public static boolean npcInvisibleTo(GameWorld world, Npc n, Player p) {
        ServerConfig config = world.config;
        if (!config.custom().wantInvisibleNpcs() || p.isAdmin()) {
            return false;
        }
        if (config.custom().wantCombatOdyssey() && n.id == BIGGUM_NPC) {
            int prestige = p.cacheInt("co_prestige", 0);
            boolean has = p.inventory.stream().anyMatch(i -> i.id == BIGGUM_ITEM)
                    || java.util.Arrays.stream(p.equipment).anyMatch(i -> i != null && i.id == BIGGUM_ITEM)
                    || p.bank.stream().anyMatch(i -> i.id == BIGGUM_ITEM);
            return !(prestige >= 1 && !has);
        }
        if (config.events().armyOfObscurity() && n.id == ASH) {
            return p.cacheInt("army_of_obscurity", 0) == -1;
        }
        return false;
    }

    // ---- scenery and boundaries (GameStateUpdater.java:1048-1105, :1173-1253) ----

    /**
     * {@code ViewArea.getVisibleGroundItem(id, tile, player)} (ViewArea.java:76-83) of {@code viewer}'s view
     * ({@code RegionManager.getLocalGroundItems}, RegionManager.java:102-112): over its visible regions, in
     * their order, the first item of the id on the tile that {@code p} can see, or with {@code p} null that every
     * player can ({@link #itemVisibleFrom}).
     */
    public static GroundItem visibleGroundItem(GameWorld world, fastrsc.server.model.Mob viewer, Player p, int id, int x, int y) {
        int viewDistance = world.config.client().viewDistance();
        int dx = (x >> 3) - (viewer.x >> 3);
        int dy = (y >> 3) - (viewer.y >> 3);
        if (dx > viewDistance || dx < -viewDistance || dy > viewDistance || dy < -viewDistance) {
            return null;
        }
        int[] at = new int[4];
        int n = visibleRegions(viewDistance, viewer.x, viewer.y, at);
        int region = Regions.regionOf(x, y);
        boolean inView = false;
        for (int k = 0; k < n; k++) {
            inView |= at[k] == region;
        }
        if (!inView) {
            return null;
        }
        // Every item on the tile lies in the tile's region, so the walk of the regions finds the first of the tile's own
        // items, in the order of placing, that passes.
        for (GroundItem g : world.ground.at(x, y)) {
            if (g.x == x && g.y == y && g.id == id && !itemInvisibleTo(world, g, p)) {
                return g;
            }
        }
        return null;
    }

    /**
     * The first object of {@link #objectsInView}, in its order, on the tile: a boundary with direction {@code dir} when
     * {@code boundary}, else one that is not a boundary; null for none. No list is made.
     */
    public static WorldObject objectInView(GameWorld world, fastrsc.server.model.Mob p, int x, int y, boolean boundary, int dir) {
        int viewDistance = world.config.client().viewDistance();
        int[] at = new int[4];
        int n = visibleRegions(viewDistance, p.x, p.y, at);
        for (int k = 0; k < n; k++) {
            for (WorldObject w : world.regions.objects(at[k])) {
                if (w.x() != x || w.y() != y || (boundary ? w.direction() != dir || w.type() == 0 : w.type() == 1)) {
                    continue;
                }
                int dx = (w.x() >> 3) - (p.x >> 3);
                int dy = (w.y() >> 3) - (p.y >> 3);
                if (dx <= viewDistance && dx >= -viewDistance && dy <= viewDistance && dy >= -viewDistance) {
                    return w;
                }
            }
        }
        return null;
    }

    /** The first object of {@link #objectsInView}, in its order, of the id on the tile; null for none. No list is made. */
    public static WorldObject objectOfIdInView(GameWorld world, fastrsc.server.model.Mob p, int id, int x, int y) {
        int viewDistance = world.config.client().viewDistance();
        int[] at = new int[4];
        int n = visibleRegions(viewDistance, p.x, p.y, at);
        for (int k = 0; k < n; k++) {
            fastrsc.server.model.RegionObjects in = world.regions.objects(at[k]);
            for (int i = 0, size = in.size(); i < size; i++) {
                WorldObject w = in.get(i);
                if (w.id() != id || w.x() != x || w.y() != y) {
                    continue;
                }
                int dx = (w.x() >> 3) - (p.x >> 3);
                int dy = (w.y() >> 3) - (p.y >> 3);
                if (dx <= viewDistance && dx >= -viewDistance && dy <= viewDistance && dy >= -viewDistance) {
                    return w;
                }
            }
        }
        return null;
    }

    /** {@code RegionManager.getLocalObjects} (RegionManager.java:80-100). */
    public static List<WorldObject> objectsInView(GameWorld world, fastrsc.server.model.Mob p) {
        int viewDistance = world.config.client().viewDistance();
        List<WorldObject> out = new ArrayList<>();
        for (int r : visibleRegions(viewDistance, p.x, p.y)) {
            for (WorldObject w : world.regions.objects(r)) {
                int dx = (w.x() >> 3) - (p.x >> 3);
                int dy = (w.y() >> 3) - (p.y >> 3);
                if (dx <= viewDistance && dx >= -viewDistance && dy <= viewDistance && dy >= -viewDistance) {
                    out.add(w);
                }
            }
        }
        return out;
    }

    /** This viewer's scenery passes: none, the objects added since the last and the removals if any, or in full. */
    private static final int SCENERY_SETTLED = 0;
    private static final int SCENERY_SINCE = 1;
    private static final int SCENERY_FULL = 2;
    private int sceneryPlan;
    /** In a {@link #SCENERY_SINCE} plan: whether any object was removed, and where each visible region's new objects start. */
    private boolean sceneryRemovals;
    private final int[] sceneryFrom = new int[4];
    /** The world's object removals since the viewer's last plan: from the first, up to the second. */
    private long removalsFrom;
    private long removalsTo;
    /** The positions in the view's set of the objects a pass removes, ascending ({@link #removals}). */
    private int[] removing = new int[16];

    /**
     * Plans the viewer's scenery and boundary passes from what they were last brought up to date against. In the same
     * 8-tile cell, so the same grid range, and the same visible regions, every known object is within the grid range,
     * and every object a pass could add was added but those added since, which end their regions' lists: a pass need
     * only test those, and remove only if an object was removed from a region the view's objects can lie in. With
     * neither, it would do nothing. In another cell or with other regions, the passes run in full. The key is taken.
     */
    private void planScenery(Player p) {
        PlayerView v = viewing;
        int cx = p.x >> 3;
        int cy = p.y >> 3;
        int cell = cx << 16 | cy;
        loadRegions(p.x, p.y);
        int rx = p.x / 48;
        int ry = p.y / 48;
        int x0 = Math.min(rx - 1, ((cx - viewDistance) << 3) / 48);
        int x1 = Math.max(rx + 1, (((cx + viewDistance) << 3) + 7) / 48);
        int y0 = Math.min(ry - 1, ((cy - viewDistance) << 3) / 48);
        int y1 = Math.max(ry + 1, (((cy + viewDistance) << 3) + 7) / 48);
        long removed = 0;
        for (int x = x0; x <= x1; x++) {
            for (int y = y0; y <= y1; y++) {
                int r = Regions.regionAt(x, y);
                if (r >= 0) {
                    removed += world.regions.objectsRemoved(r);
                }
            }
        }
        boolean sameRegions = v.objectsRegionCount == regionCount;
        for (int k = 0; sameRegions && k < regionCount; k++) {
            sameRegions = v.objectsRegions[k] == regions[k];
        }
        boolean added = false;
        for (int k = 0; k < regionCount; k++) {
            long now = world.regions.objectsAdded(regions[k]);
            int size = world.regions.objects(regions[k]).size();
            sceneryFrom[k] = sameRegions ? (int) (size - Math.min(size, now - v.objectsAdded[k])) : 0;
            added |= sceneryFrom[k] < size;
            v.objectsAdded[k] = now;
        }
        if (v.objectsCell != cell || !sameRegions) {
            sceneryPlan = SCENERY_FULL;
            sceneryCounts[v.objectsCell != cell ? 1 : 2]++;
        } else if (v.objectsRemoved != removed || added) {
            sceneryPlan = SCENERY_SINCE;
            sceneryRemovals = v.objectsRemoved != removed;
            sceneryCounts[3]++;
        } else {
            sceneryPlan = SCENERY_SETTLED;
            sceneryCounts[0]++;
        }
        v.objectsCell = cell;
        v.objectsRemoved = removed;
        v.objectsRegionCount = regionCount;
        System.arraycopy(regions, 0, v.objectsRegions, 0, regionCount);
        removalsFrom = v.objectRemovals;
        removalsTo = world.regions.objectRemovals();
        v.objectRemovals = removalsTo;
    }

    /**
     * Into {@link #removing}, ascending, the positions in {@code known} of the objects the pass removes: those out of
     * grid range or removed, which the set's walk meets in its order; how many.
     *
     * <p>In a {@link #SCENERY_SINCE} plan the viewer is in the cell of its last plan, within grid range of which every
     * object the set holds lies, and the set held no removed object after that plan's passes. So the set's removed
     * objects are the ones removed since that plan that it holds, which the world's log of removals gives without the
     * walk, while the log still holds them all and they are fewer than the set's entries.
     */
    private int removals(Player p, LocalSet<WorldObject> known, boolean full) {
        if (!full && sceneryPlan == SCENERY_SINCE && !sceneryRemovals) {
            return 0;
        }
        long logged = removalsTo - removalsFrom;
        if (full || sceneryPlan == SCENERY_FULL || logged > Regions.REMOVALS_KEPT || logged > known.count()) {
            return walkRemovals(p, known);
        }
        int n = 0;
        for (long r = removalsFrom; r < removalsTo; r++) {
            WorldObject w = world.regions.removedObject(r);
            // Every object the set holds lies in grid range: one outside it is not there to find.
            if (withinGrid(p.x, p.y, w.x(), w.y())) {
                int at = known.positionOf(w);
                if (at >= 0) {
                    n = removing(n, at);
                }
            }
        }
        java.util.Arrays.sort(removing, 0, n);
        // An object removed twice is logged twice.
        int distinct = 0;
        for (int j = 0; j < n; j++) {
            if (distinct == 0 || removing[distinct - 1] != removing[j]) {
                removing[distinct++] = removing[j];
            }
        }
        if (checkPacked) {
            int[] logs = java.util.Arrays.copyOf(removing, distinct);
            int walked = walkRemovals(p, known);
            if (!java.util.Arrays.equals(logs, java.util.Arrays.copyOf(removing, walked))) {
                throw new IllegalStateException(p.username + "'s scenery removals from the log, at " + java.util.Arrays.toString(logs)
                        + ", are not the walk's, at " + java.util.Arrays.toString(java.util.Arrays.copyOf(removing, walked)));
            }
        }
        return distinct;
    }

    private int walkRemovals(Player p, LocalSet<WorldObject> known) {
        int n = 0;
        for (int i = 0, size = known.size(); i < size; i++) {
            WorldObject w = known.get(i);
            if (w != null && (!withinGrid(p.x, p.y, w.x(), w.y()) || w.removed())) {
                n = removing(n, i);
            }
        }
        return n;
    }

    private int removing(int n, int at) {
        if (n == removing.length) {
            removing = java.util.Arrays.copyOf(removing, n * 2);
        }
        removing[n] = at;
        return n + 1;
    }

    /**
     * Scenery (GameStateUpdater.java:1048-1108). An authentic client is sent additions within its profile's grid range
     * only (:1084-1090). Each object leaving the view is removed at its tile, or past 128 tiles by a location clear
     * (catalogue P1).
     */
    private void updateGameObjects(Player p, ViewGenerator g) {
        if (sceneryPlan == SCENERY_SETTLED) {
            return;
        }
        int addRadius = p.profile.sceneryGridRange() < 0 ? viewDistance : p.profile.sceneryGridRange();
        boolean held = viewing.objectsHeld;
        if (checkPacked && sceneryPlan == SCENERY_SINCE && !held) {
            checkScenery(p, viewing.objects, 0, addRadius);
        }
        boolean changed = false;
        Outbox o = writing;
        g.sceneryBegin(o);
        LocalSet<WorldObject> known = viewing.objects;
        int removed = removals(p, known, held);
        for (int j = 0, n = removed; j < n; j++) {
            int i = removing[j];
            WorldObject w = known.get(i);
            int ox = w.x() - p.x;
            int oy = w.y() - p.y;
            if (ox > -128 && oy > -128 && ox < 128 && oy < 128) {
                int at = o.position();
                g.sceneryRemoved(o, ox, oy, w.direction());
                o.entry(at, p.profile.maxPacketLength());
            } else {
                viewing.clear(w.x(), w.y());
            }
            known.remove(i);
            changed = true;
        }
        known.tidy();
        // objectsInView's regions and order, without its list: its grid test is withinGrid's.
        loadRegions(p.x, p.y);
        List<WorldObject> adding = objectsAdding;
        adding.clear();
        for (int k = 0; k < regionCount; k++) {
            fastrsc.server.model.RegionObjects in = world.regions.objects(regions[k]);
            for (int i = sceneryPlan == SCENERY_FULL || held ? 0 : sceneryFrom[k], n = in.size(); i < n; i++) {
                WorldObject w = in.get(i);
                // Scenery the client has no id for is not sent, a deliberate deviation (design §2, U260).
                if (!withinGrid(p.x, p.y, w.x(), w.y()) || w.removed() || w.type() != 0 || viewing.objects.contains(w)
                        || !withinGrid(p.x, p.y, w.x(), w.y(), addRadius) || !p.profile.hasScenery(retroRock(p, w))) {
                    continue;
                }
                adding.add(w);
            }
        }
        // Past the client's list: a deliberate deviation (design §2, U257).
        if (held ? removed > 0 || !adding.isEmpty() : known.count() + adding.size() > p.profile.maxScenery()) {
            viewing.objectsHeld = holdObjects(p, g, o, known, adding, p.profile.maxScenery(), false);
            changed |= evicted;
        }
        for (WorldObject w : adding) {
            // A list past the client's buffer goes on in another packet, a deliberate deviation (design §2, U258).
            int at = o.position();
            g.sceneryAdded(o, retroRock(p, w), w.x() - p.x, w.y() - p.y, w.direction());
            o.entry(at, p.profile.maxPacketLength());
            known.add(w);
            changed = true;
        }
        adding.clear();
        g.handlerEnd(o, changed);
    }

    /**
     * Under the test capability, a pass planned on the objects added since against the full one it stands for: it removes
     * the same, nothing when nothing was removed, and adds the same in the same order. {@code type} 0 is scenery, 1 the
     * boundaries; {@code addRadius} the grid range additions are taken within.
     */
    private void checkScenery(Player p, LocalSet<WorldObject> known, int type, int addRadius) {
        List<WorldObject> fullRemoves = new ArrayList<>();
        for (WorldObject w : known) {
            if (!withinGrid(p.x, p.y, w.x(), w.y()) || w.removed()) {
                fullRemoves.add(w);
            }
        }
        if (!sceneryRemovals && !fullRemoves.isEmpty()) {
            throw new IllegalStateException(p.username + "'s view holds removed objects no removal was counted for: " + fullRemoves);
        }
        loadRegions(p.x, p.y);
        List<WorldObject> fullAdds = new ArrayList<>();
        List<WorldObject> sinceAdds = new ArrayList<>();
        for (int k = 0; k < regionCount; k++) {
            fastrsc.server.model.RegionObjects in = world.regions.objects(regions[k]);
            for (int i = 0; i < in.size(); i++) {
                WorldObject w = in.get(i);
                if (!withinGrid(p.x, p.y, w.x(), w.y()) || w.removed() || w.type() != type || known.contains(w)
                        || !withinGrid(p.x, p.y, w.x(), w.y(), addRadius) || !shows(p, w)) {
                    continue;
                }
                fullAdds.add(w);
                if (i >= sceneryFrom[k]) {
                    sinceAdds.add(w);
                }
            }
        }
        if (!fullAdds.equals(sinceAdds)) {
            throw new IllegalStateException(p.username + "'s scenery pass on the objects added since adds " + sinceAdds
                    + ", the full pass " + fullAdds);
        }
    }

    /** Whether {@code p}'s client has the id {@code w} is sent by, scenery's or a boundary's. */
    private static boolean shows(Player p, WorldObject w) {
        return w.type() == 0 ? p.profile.hasScenery(retroRock(p, w)) : p.profile.hasBoundary(w.id());
    }

    /** {@code retroRockConverter} (GameStateUpdater.java:1110-1122): before 157 a depleted rock shows as the rock it was. */
    static int retroRock(Player p, WorldObject w) {
        if (w.id() == DEPLETED_ROCK && w.permId != DEPLETED_ROCK && !p.profile.depletedRockScenery()) {
            return w.permId;
        }
        return w.id();
    }

    /** {@code SceneryId.ROCK_GENERIC}. */
    private static final int DEPLETED_ROCK = 98;

    /** Boundaries (GameStateUpdater.java:1173-1253): past 128 tiles a removal is a location clear. */
    private void updateWallObjects(Player p, ViewGenerator g) {
        if (sceneryPlan == SCENERY_SETTLED) {
            return;
        }
        boolean held = viewing.wallsHeld;
        if (checkPacked && sceneryPlan == SCENERY_SINCE && !held) {
            checkScenery(p, viewing.walls, 1, viewDistance);
        }
        boolean changed = false;
        Outbox o = writing;
        g.boundariesBegin(o);
        LocalSet<WorldObject> known = viewing.walls;
        int removed = removals(p, known, held);
        for (int j = 0, n = removed; j < n; j++) {
            int i = removing[j];
            WorldObject w = known.get(i);
            int ox = w.x() - p.x;
            int oy = w.y() - p.y;
            if (ox > -128 && oy > -128 && ox < 128 && oy < 128) {
                int at = o.position();
                changed |= g.boundaryRemoved(o, ox, oy, w.direction());
                o.entry(at, p.profile.maxPacketLength());
            } else {
                viewing.clear(w.x(), w.y());
                changed = true;
            }
            known.remove(i);
        }
        known.tidy();
        loadRegions(p.x, p.y);
        List<WorldObject> adding = objectsAdding;
        adding.clear();
        for (int k = 0; k < regionCount; k++) {
            fastrsc.server.model.RegionObjects in = world.regions.objects(regions[k]);
            for (int i = sceneryPlan == SCENERY_FULL || held ? 0 : sceneryFrom[k], n = in.size(); i < n; i++) {
                WorldObject w = in.get(i);
                // A boundary the client has no id for is not sent, a deliberate deviation (design §2, U260).
                if (!withinGrid(p.x, p.y, w.x(), w.y()) || w.removed() || w.type() != 1 || viewing.walls.contains(w)
                        || !p.profile.hasBoundary(w.id())) {
                    continue;
                }
                adding.add(w);
            }
        }
        // Past the client's list: a deliberate deviation (design §2, U257).
        if (held ? removed > 0 || !adding.isEmpty() : known.count() + adding.size() > p.profile.maxBoundaries()) {
            viewing.wallsHeld = holdObjects(p, g, o, known, adding, p.profile.maxBoundaries(), true);
            changed |= evicted;
        }
        for (WorldObject w : adding) {
            int at = o.position();
            g.boundaryAdded(o, w.id(), w.x() - p.x, w.y() - p.y, w.direction());
            o.entry(at, p.profile.maxPacketLength());
            known.add(w);
            changed = true;
        }
        adding.clear();
        g.handlerEnd(o, changed);
    }

    // ---- what a client has room for, a deliberate deviation (design §2, U257) ----

    private final List<WorldObject> objectsAdding = new ArrayList<>();
    /** The candidates of a choice: the known first, in the set's order, then those to add, in theirs; and each one's rank. */
    private Object[] shown = new Object[64];
    private int[] shownRank = new int[64];
    private int[] rankCounts = new int[0];
    /** Whether the last choice took a known one out. */
    private boolean evicted;

    /** The ranks a choice orders by: two classes, each by the distance in tiles of a tile in grid range. */
    private int ranks() {
        return 2 * (8 * viewDistance + 8);
    }

    /** The rank of a candidate at ({@code x}, {@code y}) of class 0 or 1: the class first, then the nearer. */
    private int rank(Player p, int x, int y, boolean last) {
        int most = 8 * viewDistance + 7;
        int d = Math.min(most, Math.max(Math.abs(x - p.x), Math.abs(y - p.y)));
        return (last ? most + 1 : 0) + d;
    }

    private int candidate(int n, Object c, int rank) {
        if (n == shown.length) {
            shown = java.util.Arrays.copyOf(shown, n * 2);
            shownRank = java.util.Arrays.copyOf(shownRank, n * 2);
        }
        shown[n] = c;
        shownRank[n] = rank;
        return n + 1;
    }

    /**
     * Of the {@code n} candidates, at most {@code cap} stay: every one of a rank below that at which the count passes it,
     * and of that rank the first in the candidates' order. Each that goes is marked rank -1.
     */
    private void choose(int n, int cap) {
        int ranks = ranks();
        if (rankCounts.length < ranks) {
            rankCounts = new int[ranks];
        }
        java.util.Arrays.fill(rankCounts, 0, ranks, 0);
        for (int i = 0; i < n; i++) {
            rankCounts[shownRank[i]]++;
        }
        int at = 0;
        int below = 0;
        while (at < ranks && below + rankCounts[at] <= cap) {
            below += rankCounts[at++];
        }
        int room = cap - below;
        for (int i = 0; i < n; i++) {
            int r = shownRank[i];
            if (r > at || r == at && room-- <= 0) {
                shownRank[i] = -1;
            }
        }
    }

    /**
     * A scenery or boundary list past the client's: of the objects {@code known} and those {@code adding}, at most
     * {@code cap}, the map's before those placed since the boot, each the nearest first. The known ones that go are removed
     * at their tiles, and {@code adding} keeps the rest in its order. Whether any was held back.
     */
    private boolean holdObjects(Player p, ViewGenerator g, Outbox o, LocalSet<WorldObject> known, List<WorldObject> adding,
            int cap, boolean boundaries) {
        int n = 0;
        for (int i = 0, size = known.size(); i < size; i++) {
            WorldObject w = known.get(i);
            if (w != null) {
                n = candidate(n, w, rank(p, w.x(), w.y(), w.temporary));
            }
        }
        for (WorldObject w : adding) {
            n = candidate(n, w, rank(p, w.x(), w.y(), w.temporary));
        }
        choose(n, cap);
        evicted = false;
        int c = 0;
        for (int i = 0, size = known.size(); i < size; i++) {
            WorldObject w = known.get(i);
            if (w == null || shownRank[c++] >= 0) {
                continue;
            }
            // A list past the client's buffer goes on in another packet, a deliberate deviation (design §2, U258).
            int at = o.position();
            if (boundaries) {
                evicted |= g.boundaryRemoved(o, w.x() - p.x, w.y() - p.y, w.direction());
            } else {
                g.sceneryRemoved(o, w.x() - p.x, w.y() - p.y, w.direction());
                evicted = true;
            }
            o.entry(at, p.profile.maxPacketLength());
            known.remove(i);
        }
        known.tidy();
        int kept = 0;
        for (int j = 0, size = adding.size(); j < size; j++) {
            if (shownRank[c++] >= 0) {
                adding.set(kept++, adding.get(j));
            }
        }
        adding.subList(kept, adding.size()).clear();
        java.util.Arrays.fill(shown, 0, n, null);
        return n > cap;
    }

    /**
     * The ground items past the client's room: of those {@code known} and those {@code adding}, at most the profile's
     * {@code maxGroundItems}, the viewer's own before the rest, each the nearest first. The known ones that go are removed
     * at their tiles, and {@code adding} keeps the rest in its order. Whether any was held back.
     */
    private boolean holdItems(Player p, ViewGenerator g, Outbox o, LocalSet<GroundItem> known, List<GroundItem> adding) {
        int n = 0;
        for (int i = 0, size = known.size(); i < size; i++) {
            GroundItem gi = known.get(i);
            if (gi != null) {
                n = candidate(n, gi, rank(p, gi.x, gi.y, !owns(p, gi)));
            }
        }
        for (GroundItem gi : adding) {
            n = candidate(n, gi, rank(p, gi.x, gi.y, !owns(p, gi)));
        }
        int cap = p.profile.maxGroundItems();
        choose(n, cap);
        evicted = false;
        int c = 0;
        for (int i = 0, size = known.size(); i < size; i++) {
            GroundItem gi = known.get(i);
            if (gi == null || shownRank[c++] >= 0) {
                continue;
            }
            // A list past the client's buffer goes on in another packet, a deliberate deviation (design §2, U258).
            int at = o.position();
            g.itemRemoved(o, gi.id, gi.x - p.x, gi.y - p.y, gi.noted);
            o.entry(at, p.profile.maxPacketLength());
            known.remove(i);
            evicted = true;
        }
        known.tidy();
        int kept = 0;
        for (int j = 0, size = adding.size(); j < size; j++) {
            if (shownRank[c++] >= 0) {
                adding.set(kept++, adding.get(j));
            }
        }
        adding.subList(kept, adding.size()).clear();
        java.util.Arrays.fill(shown, 0, n, null);
        return n > cap;
    }

    /** An item someone owns that is the viewer's: its owner's, or shared with its party. */
    private boolean owns(Player p, GroundItem gi) {
        return gi.owner != 0 && gi.belongsTo(world, p);
    }

    // ---- ground items (GameStateUpdater.java:1124-1171) ----

    private void updateGroundItems(Player p, ViewGenerator g) {
        boolean changed = false;
        Outbox o = writing;
        g.itemsBegin(o);
        PlayerView v = viewing;
        int cell = (p.x >> 3) << 16 | (p.y >> 3);
        long now = world.gameTime();
        // A member of a loot-sharing party is shared an item while its owner is online and in the party, which no time
        // in the item tells, so such a viewer, now or at the last pass, never stands in place.
        boolean sharedLoot = GroundItem.sharesLoot(p);
        boolean sameMode = v.itemsIronMan == p.ironMan && v.itemsProfile == p.profile && !sharedLoot && !v.itemsSharedLoot;
        // A view whose last pass held items back, a deliberate deviation (design §2, U257), knows only the nearest: its
        // passes take what changed in place, in the cell and regions of the last, and test everything in range elsewhere.
        boolean held = v.itemsHeld;
        loadRegions(p.x, p.y);
        if (held && !(v.itemsCell == cell && sameItemRegions(v))) {
            sameMode = false;
        }
        itemsHeldPass = held && sameMode;
        boolean inPlace = v.itemsCell == cell && sameMode;
        LocalSet<GroundItem> known = v.items;
        long removalsNow = world.regions.itemRemovals();
        int removed = itemRemovals(p, known, sameMode, v.itemsCell, v.itemRemovals, removalsNow);
        for (int j = 0, n = removed; j < n; j++) {
            int i = removing[j];
            GroundItem gi = known.get(i);
            int ox = gi.x - p.x;
            int oy = gi.y - p.y;
            int at = o.position();
            if (!withinGrid(p.x, p.y, gi.x, gi.y)) {
                if (ox > -128 && oy > -128 && ox < 128 && oy < 128) {
                    g.itemOutOfRange(o, gi.id, ox, oy, gi.noted);
                } else {
                    v.clear(gi.x, gi.y);
                }
            } else {
                g.itemRemoved(o, gi.id, ox, oy, gi.noted);
            }
            o.entry(at, p.profile.maxPacketLength());
            known.remove(i);
            changed = true;
        }
        known.tidy();
        v.itemRemovals = removalsNow;
        loadRegions(p.x, p.y);
        boolean keptRegions = sameMode && v.itemsRegionCount == regionCount;
        for (int k = 0; keptRegions && k < regionCount; k++) {
            keptRegions = v.itemsRegions[k] == regions[k];
        }
        int lastCount = v.itemsRegionCount;
        System.arraycopy(v.itemsRegions, 0, lastRegions, 0, lastCount);
        System.arraycopy(v.itemsPlaced, 0, lastPlaced, 0, lastCount);
        boolean sameRegions = inPlace && keptRegions;
        boolean settled = sameRegions && now < v.itemsUntil;
        int knownX = (v.itemsCell >> 16) << 3;
        int knownY = (v.itemsCell & 0xFFFF) << 3;
        // Past that time, an item passed over turns visible only as its owner's time runs out (itemVisibleFrom), which
        // is its placing's time plus a fixed span, and a region's list is in the order of placing: so the ones that can
        // have turned visible since the last pass are those placed after the last pass's time less the span and not
        // after this one's, a run of the list found by its times.
        long span = world.scaledGameMs(64000);
        long youngAfter = v.itemsAt - span - 1;
        long hiddenAfter = now - span - 1;
        long until = settled ? v.itemsUntil : Long.MAX_VALUE;
        List<GroundItem> adding = itemsAdding;
        adding.clear();
        for (int k = 0; k < regionCount; k++) {
            List<GroundItem> in = world.regions.items(regions[k]);
            long[] cells = world.regions.itemCells(regions[k]);
            long[] times = world.regions.itemTimes(regions[k]);
            if (checkPacked) {
                for (int i = 0; i < in.size(); i++) {
                    if (times[i] != in.get(i).spawnedTime) {
                        throw new IllegalStateException("ground item " + i + " of its region, " + in.get(i) + ", has the time of another");
                    }
                }
            }
            long placed = world.regions.itemsPlaced(regions[k]);
            // In the mode of the last pass, a region it did not list holds no item it knew: that pass's grid range lies in
            // its regions, which holds only up to a view distance of 2 (visibleRegions picks one neighbour per axis).
            long listedBefore = -1;
            for (int j = 0; sameMode && listedBefore < 0 && j <= lastCount; j++) {
                listedBefore = j == lastCount
                        ? (viewDistance <= 2 ? 0 : -1)
                        : lastRegions[j] == regions[k] ? lastPlaced[j] : -1;
            }
            int from = 0;
            if (!sameRegions && listedBefore > 0) {
                // Moved: of the items placed before the last pass and too old to have turned visible since, that pass knew
                // every one in its grid range that shows at all, so only those outside it need testing.
                int before = (int) Math.max(0, in.size() - Math.min(in.size(), placed - listedBefore));
                int young = placedAfter(times, 0, before, youngAfter);
                until = itemsToAdd(p, in, cells, 0, young, now, until, adding, listedBefore, knownX, knownY, v.itemsAt, true);
                from = young;
            } else if (sameRegions) {
                // Every item placed before the last pass that this pass could add was added by it, and items are placed at
                // the end of a region's list, so only the last ones need testing, in the list's order.
                from = (int) Math.max(0, in.size() - Math.min(in.size(), placed - v.itemsPlaced[k]));
                if (!settled) {
                    int young = placedAfter(times, 0, from, youngAfter);
                    int hidden = placedAfter(times, young, from, hiddenAfter);
                    until = itemsToAdd(p, in, cells, young, hidden, now, until, adding, listedBefore, knownX, knownY, v.itemsAt, false);
                    // The rest before the last ones stay hidden past now, none sooner than the first of them turns visible.
                    if (hidden < from) {
                        until = Math.min(until, times[hidden] + span + 1);
                    }
                }
            }
            until = itemsToAdd(p, in, cells, from, in.size(), now, until, adding, listedBefore, knownX, knownY, v.itemsAt, false);
            v.itemsPlaced[k] = placed;
        }
        if (checkPacked && sameMode && !held) {
            List<GroundItem> full = new ArrayList<>();
            long tested = itemsTested;
            for (int k = 0; k < regionCount; k++) {
                List<GroundItem> in = world.regions.items(regions[k]);
                itemsToAdd(p, in, world.regions.itemCells(regions[k]), 0, in.size(), now, Long.MAX_VALUE, full, -1, 0, 0, 0, false);
            }
            itemsTested = tested;
            if (!full.equals(adding)) {
                throw new IllegalStateException("the ground items added to " + p.username
                        + (settled ? " settled" : sameRegions ? " in place" : " moved")
                        + ", " + adding + ", are not the full pass's, " + full);
            }
        }
        if (held ? removed > 0 || !adding.isEmpty() : known.count() + adding.size() > p.profile.maxGroundItems()) {
            if (itemsHeldPass) {
                // In place the pass found what changed; the choice is from every item in range.
                adding.clear();
                until = Long.MAX_VALUE;
                for (int k = 0; k < regionCount; k++) {
                    List<GroundItem> in = world.regions.items(regions[k]);
                    until = itemsToAdd(p, in, world.regions.itemCells(regions[k]), 0, in.size(), now, until, adding, -1, 0, 0, 0, false);
                }
            }
            v.itemsHeld = holdItems(p, g, o, known, adding);
            changed |= evicted;
        }
        itemsHeldPass = false;
        if (!adding.isEmpty()) {
            known.reserve(adding.size());
        }
        for (GroundItem gi : adding) {
            int at = o.position();
            g.itemAdded(o, gi.id, gi.x - p.x, gi.y - p.y, gi.noted);
            o.entry(at, p.profile.maxPacketLength());
            known.add(gi, (gi.x >> 3) << 16 | (gi.y >> 3));
            changed = true;
        }
        adding.clear();
        v.itemsCell = cell;
        v.itemsRegionCount = regionCount;
        System.arraycopy(regions, 0, v.itemsRegions, 0, regionCount);
        v.itemsIronMan = p.ironMan;
        v.itemsProfile = p.profile;
        v.itemsSharedLoot = sharedLoot;
        v.itemsAt = now;
        v.itemsUntil = until;
        g.handlerEnd(o, changed);
    }

    /**
     * Into {@link #removing}, ascending, the positions in {@code known} of the items the pass removes: those out of grid
     * range, removed, or not visible to {@code p}, which the set's walk meets in its order; how many.
     *
     * <p>In the last pass's mode ({@code sameMode}: its iron man mode and profile, no shared loot then or now), every known
     * item lies in the grid range of that pass's cell, {@code lastCell}, and stays visible, since only an owner's time makes
     * an item visible and none takes one back; and the set held no removed item after that pass. So the set's items to
     * remove are those its entries' cells put out of grid range now, and of the rest the ones removed since, removals
     * {@code from} to {@code to}, that it holds, which the world's log gives while it still holds them all, from the cells
     * and identity hashes it keeps beside them, without reading an item, unless the walk is cheaper.
     */
    private int itemRemovals(Player p, LocalSet<GroundItem> known, boolean sameMode, int lastCell, long from, long to) {
        // A logged removal costs a cell's read, a known item's walk a read of the item: some 64 cells' worth, cold.
        if (!sameMode || to - from > Regions.REMOVALS_KEPT || to - from > 64L * known.count()) {
            return walkItemRemovals(p, known);
        }
        int n = 0;
        int px = p.x >> 3;
        int py = p.y >> 3;
        int lx = lastCell >> 16;
        int ly = lastCell & 0xFFFF;
        boolean moved = lx != px || ly != py;
        if (moved) {
            for (int i = 0, size = known.size(); i < size; i++) {
                // The entry's cell, as the pass that added it tagged it.
                int c = known.tag(i);
                int dx = (c >> 16) - px;
                int dy = (c & 0xFFFF) - py;
                if (known.get(i) != null && (dx > viewDistance || dx < -viewDistance || dy > viewDistance || dy < -viewDistance)) {
                    n = removing(n, i);
                }
            }
        }
        for (long r = from; r < to; r++) {
            // Every known item lies in the last pass's grid range: one outside it is not there to find. One out of range
            // now is taken already.
            long c = world.regions.removedItemCell(r);
            if (inGrid(c, lx, ly) && (!moved || inGrid(c, px, py))) {
                int at = known.positionOf(world.regions.removedItem(r), world.regions.removedItemId(r));
                if (at >= 0) {
                    n = removing(n, at);
                }
            }
        }
        java.util.Arrays.sort(removing, 0, n);
        if (checkPacked) {
            int[] logs = java.util.Arrays.copyOf(removing, n);
            int walked = walkItemRemovals(p, known);
            if (!java.util.Arrays.equals(logs, java.util.Arrays.copyOf(removing, walked))) {
                throw new IllegalStateException(p.username + "'s ground item removals from the log, at " + java.util.Arrays.toString(logs)
                        + ", are not the walk's, at " + java.util.Arrays.toString(java.util.Arrays.copyOf(removing, walked)));
            }
        }
        return n;
    }

    /** {@link #withinGrid} of a tile in {@code cell} and the viewer's, whose cell is ({@code px}, {@code py}), either way. */
    private boolean inGrid(long cell, int px, int py) {
        int dx = (int) (cell >> 32) - px;
        int dy = (int) cell - py;
        return dx <= viewDistance && dx >= -viewDistance && dy <= viewDistance && dy >= -viewDistance;
    }

    private int walkItemRemovals(Player p, LocalSet<GroundItem> known) {
        int n = 0;
        for (int i = 0, size = known.size(); i < size; i++) {
            GroundItem gi = known.get(i);
            if (gi != null && (!withinGrid(p.x, p.y, gi.x, gi.y) || gi.removed || itemInvisibleTo(gi, p))) {
                n = removing(n, i);
            }
        }
        return n;
    }

    private final List<GroundItem> itemsAdding = new ArrayList<>();
    /** The pass is in place for a view that held items back: an item it takes to be known may be one held back. */
    private boolean itemsHeldPass;

    /** Whether the regions loaded are those of the view's last ground items pass. */
    private boolean sameItemRegions(PlayerView v) {
        boolean same = v.itemsRegionCount == regionCount;
        for (int k = 0; same && k < regionCount; k++) {
            same = v.itemsRegions[k] == regions[k];
        }
        return same;
    }

    /** The regions of a view's last ground items pass, with the items each had had placed in it then. */
    private final int[] lastRegions = new int[4];
    private final long[] lastPlaced = new long[4];
    private long itemsTested;

    /** The ground items the add passes have tested since the last call, and zero again. */
    public long itemsTested() {
        long n = itemsTested;
        itemsTested = 0;
        return n;
    }

    /** Since the last {@link #sceneryCounts()}: viewers settled, then passes run for a cell moved, regions, objects. */
    private final int[] sceneryCounts = new int[4];

    /** The scenery passes' counts since the last call ({@link #sceneryCounts}), and zero again. */
    public int[] sceneryCounts() {
        int[] out = sceneryCounts.clone();
        java.util.Arrays.fill(sceneryCounts, 0);
        return out;
    }

    /**
     * The first of a region's items from {@code lo} to {@code hi}, in the order of placing, placed after {@code time}, by
     * their spawn {@code times}.
     */
    private static int placedAfter(long[] times, int lo, int hi, long time) {
        while (lo < hi) {
            int mid = (lo + hi) >>> 1;
            if (times[mid] > time) {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        return lo;
    }

    /**
     * Into {@code out}, the items of {@code in} from {@code from} to {@code to} that the add pass adds for {@code p}, in
     * their order; returns the soonest, not after {@code until}, that one passed over turns visible.
     *
     * <p>With {@code listedBefore} at least 0 the last pass had this pass's regions, iron man mode and profile, and no
     * shared loot then or now; the region had had {@code listedBefore} items placed in it then, and the pass ran at
     * {@code knownAt} from the cell of ({@code knownX}, {@code knownY}). Every pass leaves the view knowing exactly the
     * items in grid range of its cell, not removed and visible at its time: the removals take every other, the adds take
     * each of them, and only an owner's time makes an item visible, which none takes back. So an item this pass tests is
     * known exactly when it was placed before that pass, lies in the grid range of that cell and was visible at that time,
     * and the set is not looked in. With {@code knownOld} every item tested was placed then and turned visible to it by
     * then if ever, so one in the grid range of that cell is known or never shows, and is passed over unread.
     */
    private long itemsToAdd(Player p, List<GroundItem> in, long[] cells, int from, int to, long now, long until,
            List<GroundItem> out, long listedBefore, int knownX, int knownY, long knownAt, boolean knownOld) {
        itemsTested += Math.max(0, to - from);
        int px = p.x >> 3;
        int py = p.y >> 3;
        int kx = knownX >> 3;
        int ky = knownY >> 3;
        int r = viewDistance;
        for (int i = from; i < to; i++) {
            // Both grid tests of the item's tile and the viewer's, read from its cell.
            long cell = cells[i];
            if (checkPacked && cell != Regions.itemCell(in.get(i).x, in.get(i).y)) {
                throw new IllegalStateException("ground item " + i + " of its region, " + in.get(i) + ", has the cell of another");
            }
            int dx = (int) (cell >> 32) - px;
            int dy = (int) cell - py;
            if (dx > r || dx < -r || dy > r || dy < -r) {
                continue;
            }
            if (knownOld) {
                int kdx = (int) (cell >> 32) - kx;
                int kdy = (int) cell - ky;
                if (kdx <= r && kdx >= -r && kdy <= r && kdy >= -r) {
                    continue;
                }
            }
            GroundItem gi = in.get(i);
            if (gi.removed) {
                continue;
            }
            // One the client has no id for is never shown, its owner's too: a deliberate deviation (design §2, U260).
            long visibleFrom = p.profile.hasItem(gi.id) ? itemVisibleFrom(world, gi, p) : Long.MAX_VALUE;
            if (now < visibleFrom) {
                if (visibleFrom != Long.MAX_VALUE) {
                    until = Math.min(until, visibleFrom);
                }
                continue;
            }
            boolean known;
            if (listedBefore < 0) {
                known = viewing.items.contains(gi);
            } else {
                known = gi.placed < listedBefore && withinGrid(gi.x, gi.y, knownX, knownY) && knownAt >= visibleFrom;
                if (checkPacked && (itemsHeldPass ? !known && viewing.items.contains(gi) : known != viewing.items.contains(gi))) {
                    throw new IllegalStateException(p.username + "'s view " + (known ? "is taken to know " : "is taken not to know ") + gi
                            + " at " + gi.x + "," + gi.y + ", placed " + gi.placed + " of " + listedBefore + ", from the cell of " + knownX + "," + knownY
                            + " at " + knownAt + ", visible from " + visibleFrom);
                }
            }
            if (known) {
                continue;
            }
            out.add(gi);
        }
        return until;
    }

    /** {@code GroundItem.isInvisibleTo} (GroundItem.java:147-166). */
    private boolean itemInvisibleTo(GroundItem g, Player p) {
        return itemInvisibleTo(world, g, p);
    }

    public static boolean itemInvisibleTo(GameWorld world, GroundItem g, Player p) {
        return world.gameTime() < itemVisibleFrom(world, g, p);
    }

    /** Whether an item of id {@code id} is only ever its owner's to see: a members' one on a free world, or untradable. */
    public static boolean itemOwnerOnly(GameWorld world, int id) {
        boolean[] ownerOnly = world.itemOwnerOnly;
        if (id >= 0 && id < ownerOnly.length) {
            return ownerOnly[id];
        }
        ItemDef def = world.image.definitions().item(id);
        return def.isMembersOnly() && !world.config.game().memberWorld() || def.isUntradable();
    }

    /**
     * When {@code g} turns visible to {@code p} under {@code GroundItem.isInvisibleTo} (GroundItem.java:147-166): the
     * game time from which it is, {@code Long.MIN_VALUE} for always and {@code Long.MAX_VALUE} for never. Only the owner's
     * time runs out; nothing else in the test moves with time. With {@code p} null, to every player: an item no one owns
     * at once, an owned one when its time runs out, the tests of a particular player passed over.
     */
    public static long itemVisibleFrom(GameWorld world, GroundItem g, Player p) {
        if (p == null ? g.owner == 0 : g.belongsTo(world, p)) {
            return Long.MIN_VALUE;
        }
        if (itemOwnerOnly(world, g.id)) {
            return Long.MAX_VALUE;
        }
        if (p != null) {
            if (g.killerHash == p.usernameHash) {
                return Long.MIN_VALUE;
            }
            if (g.id > p.profile.maxItemId()) {
                return Long.MAX_VALUE;
            }
            // A pile a player's death to an NPC left: an iron man sees it, though it is not his to take.
            if (p.ironMan != 0 && g.killedByMob != -1) {
                return Long.MIN_VALUE;
            }
        }
        // 64 s at the authentic tick, as many ticks on any other (reference GroundItem.java:164-167): invisible while
        // now - spawned <= 64 s.
        return g.spawnedTime + world.scaledGameMs(64000) + 1;
    }

    /** {@code sendClearLocations} (GameStateUpdater.java:1260-1273): each as an offset from where the player stands now. */
    private void sendClearLocations(Player p, ViewGenerator g) {
        PlayerView v = viewing;
        if (v.clears == 0) {
            return;
        }
        Outbox o = writing;
        g.clearsBegin(o);
        int[] t = v.toClear;
        for (int i = 0, n = v.clears * 2; i < n; i += 2) {
            int at = o.position();
            g.clear(o, t[i] - p.x, t[i + 1] - p.y);
            o.entry(at, p.profile.maxPacketLength());
        }
        v.cleared();
        g.clearsEnd(o);
    }
}
