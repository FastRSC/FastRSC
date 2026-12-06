package openrsc.bot.render;

/**
 * A player's or NPC's walk as the game client steps it, a client frame ({@value #FRAME_MS} ms) at a time, from the tiles
 * the server sends it to: where it stands between them, which way it faces and its step frame, the frames it has walked
 * along each axis, which picks its walk-cycle frame. The client keeps the last ten tiles sent, moves
 * {@value #MOVE_PER_FRAME} units a frame toward the next (a tile is {@value #TILE}), faster while more than two are
 * still to walk, and places the mob outright on a tile more than three tiles away or past eight still to walk. A mob
 * that stops keeps its step frame: it stands in the stride it stopped in. Positions are world units: a tile's centre
 * is {@code tile * 128 + 64}.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L2302-L2344">mudclient.createNpc</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L2379-L2420">mudclient.createPlayer</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L11748-L11830">mudclient: the players' frame</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L11859-L11945">mudclient: the NPCs' frame</a>
 */
public final class MobGait {

    /** A client frame. */
    public static final int FRAME_MS = 20;
    /** How far a mob moves a frame (Config.java:58, {@code C_MOVE_PER_FRAME}). */
    static final int MOVE_PER_FRAME = 4;

    static final int TILE = 128;
    private static final int WAYPOINTS = 10;
    /**
     * The most tiles still to walk the client walks rather than places the mob on: eight, a player's times the server's
     * {@code max_walking_speed}, 1 (Config.java:134), the only speed a player walks at here.
     */
    private static final int MOST_STEPS = 8;
    /** The NPC whose step frame runs while it stands (mudclient.java:11863-11865). */
    private static final int STEPS_IN_PLACE = 43;

    private static final int NORTH = 0;
    private static final int NORTH_WEST = 1;
    private static final int WEST = 2;
    private static final int SOUTH_WEST = 3;
    private static final int SOUTH = 4;
    private static final int SOUTH_EAST = 5;
    private static final int EAST = 6;
    private static final int NORTH_EAST = 7;

    private final int[] waypointsX = new int[WAYPOINTS];
    private final int[] waypointsZ = new int[WAYPOINTS];
    private int waypointCurrent;
    private int waypointNext;
    private int x;
    private int z;
    private int stepFrame;
    private int direction;
    private int animationNext;
    /** The NPC's id, -1 for a player. */
    private int npcId;
    /** The frame it has been stepped to: wall-clock ms over {@link #FRAME_MS}. */
    private long frame;

    private MobGait() {}

    /**
     * A mob the client is sent for the first time, at world units {@code x, z} facing {@code dir} (0 to 7, or 8 and 9
     * fighting), at wall-clock {@code ms}: placed, its step frame 0. {@code npcId} is -1 for a player.
     */
    public static MobGait placed(int x, int z, int dir, int npcId, long ms) {
        MobGait g = new MobGait();
        g.waypointsX[0] = g.x = x;
        g.waypointsZ[0] = g.z = z;
        g.direction = dir;
        g.animationNext = dir;
        g.npcId = npcId;
        g.frame = Math.floorDiv(ms, FRAME_MS);
        return g;
    }

    /** A copy, to step on without stepping this one. */
    public MobGait copy() {
        MobGait g = new MobGait();
        System.arraycopy(waypointsX, 0, g.waypointsX, 0, WAYPOINTS);
        System.arraycopy(waypointsZ, 0, g.waypointsZ, 0, WAYPOINTS);
        g.waypointCurrent = waypointCurrent;
        g.waypointNext = waypointNext;
        g.x = x;
        g.z = z;
        g.stepFrame = stepFrame;
        g.direction = direction;
        g.animationNext = animationNext;
        g.npcId = npcId;
        g.frame = frame;
        return g;
    }

    /**
     * The server's next word of the mob, at wall-clock {@code ms}: it stands at world units {@code x, z}, facing
     * {@code dir}, an NPC's id {@code npcId}. The frames up to then are stepped first; a tile other than the last one
     * sent is walked to.
     */
    public void sent(int x, int z, int dir, int npcId, long ms) {
        stepTo(ms);
        animationNext = dir;
        if (npcId >= 0) {
            this.npcId = npcId;
        }
        int i = waypointCurrent;
        if (x != waypointsX[i] || z != waypointsZ[i]) {
            waypointCurrent = i = (i + 1) % WAYPOINTS;
            waypointsX[i] = x;
            waypointsZ[i] = z;
        }
    }

    /** Steps every client frame up to wall-clock {@code ms}; one before the last stepped to is no frame. */
    public void stepTo(long ms) {
        long to = Math.floorDiv(ms, FRAME_MS);
        while (frame < to) {
            if (idle()) {
                // Standing: it faces the way it was last sent, and steps in place only as the one NPC does.
                direction = animationNext;
                if (npcId == STEPS_IN_PLACE) {
                    stepFrame += (int) Math.min(Integer.MAX_VALUE / 2, to - frame);
                }
                frame = to;
                return;
            }
            step();
            frame++;
        }
    }

    private boolean idle() {
        return (waypointCurrent + 1) % WAYPOINTS == waypointNext;
    }

    /** One frame of a mob with somewhere still to walk. */
    private void step() {
        int target = (waypointCurrent + 1) % WAYPOINTS;
        int next = waypointNext;
        int steps = next < target ? target - next : WAYPOINTS + target - next;
        int amount = MOVE_PER_FRAME;
        if (steps > 2) {
            amount = (steps - 1) * MOVE_PER_FRAME;
        }
        int dx = waypointsX[next] - x;
        int dz = waypointsZ[next] - z;
        int faced = -1;
        if (dx <= TILE * 3 && dz <= TILE * 3 && dx >= -TILE * 3 && dz >= -TILE * 3 && steps <= MOST_STEPS) {
            if (waypointsX[next] > x) {
                faced = WEST;
                x += amount;
                stepFrame++;
            } else if (waypointsX[next] < x) {
                faced = EAST;
                x -= amount;
                stepFrame++;
            }
            if (x - waypointsX[next] < amount && x - waypointsX[next] > -amount) {
                x = waypointsX[next];
            }
            if (waypointsZ[next] > z) {
                faced = faced < 0 ? SOUTH : faced == WEST ? SOUTH_WEST : SOUTH_EAST;
                z += amount;
                stepFrame++;
            } else if (waypointsZ[next] < z) {
                faced = faced < 0 ? NORTH : faced == WEST ? NORTH_WEST : NORTH_EAST;
                z -= amount;
                stepFrame++;
            }
            if (z - waypointsZ[next] < amount && z - waypointsZ[next] > -amount) {
                z = waypointsZ[next];
            }
        } else {
            x = waypointsX[next];
            z = waypointsZ[next];
        }
        if (faced >= 0) {
            direction = faced;
        }
        if (waypointsX[next] == x && waypointsZ[next] == z) {
            waypointNext = (next + 1) % WAYPOINTS;
        }
    }

    /** Where it stands, in world units: a tile's centre is {@code tile * 128 + 64}. */
    public int x() {
        return x;
    }

    public int z() {
        return z;
    }

    /** The frames it has walked along each axis since it was placed. */
    public int stepFrame() {
        return stepFrame;
    }

    /** Which way it faces: 0 to 7, or 8 and 9 fighting. */
    public int direction() {
        return direction;
    }
}
