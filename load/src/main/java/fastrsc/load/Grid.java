package fastrsc.load;

import fastrsc.world.map.Landscape;
import java.util.ArrayDeque;
import java.util.function.IntPredicate;

/**
 * The ground floor's base collision, and the routes the generator's players walk: found once per route, shared by every
 * client on it, so no client plans. A step is allowed as {@code PathValidation.checkAdjacent} allows it with no mobs
 * (fastrsc's {@code Pathing.adjacent}, PathValidation.java:523-623); a route's waypoints are the furthest tiles
 * {@code Path.addStep}'s slide reaches exactly, so the server walks the route as found. Tiles are packed {@code y << 10 | x}.
 */
final class Grid {

    static final int W = 1008;
    static final int H = 944;

    private static final int WALL_NORTH = 1;
    private static final int WALL_EAST = 1 << 1;
    private static final int WALL_SOUTH = 1 << 2;
    private static final int WALL_WEST = 1 << 3;
    private static final int FULL_BLOCK_A = 1 << 4;
    private static final int FULL_BLOCK_B = 1 << 5;
    private static final int FULL_BLOCK_C = 1 << 6;

    /** {@code Walking.MAX_PATH}: a walk's steps. */
    static final int MAX_LEG = 45;

    private final byte[] mask = new byte[W * H];
    /** Bit d set when the step in sprite direction d is allowed. */
    private final byte[] moves = new byte[W * H];
    private final int[] dist = new int[W * H];
    private final byte[] from = new byte[W * H];

    Grid(Landscape land) {
        for (int y = 0; y < H; y++) {
            for (int x = 0; x < W; x++) {
                mask[y * W + x] = (byte) land.traversalMask(x, y);
            }
        }
        for (int y = 1; y < H - 1; y++) {
            for (int x = 1; x < W - 1; x++) {
                int m = 0;
                for (int d = 0; d < 8; d++) {
                    if (adjacent(x, y, x + View.STEP_X[d], y + View.STEP_Y[d])) {
                        m |= 1 << d;
                    }
                }
                moves[y * W + x] = (byte) m;
            }
        }
    }

    static int pack(int x, int y) {
        return y << 10 | x;
    }

    static int x(int t) {
        return t & 0x3FF;
    }

    static int y(int t) {
        return t >>> 10;
    }

    static int chebyshev(int a, int b) {
        return Math.max(Math.abs(x(a) - x(b)), Math.abs(y(a) - y(b)));
    }

    boolean inside(int x, int y) {
        return x > 0 && y > 0 && x < W - 1 && y < H - 1;
    }

    /** Not fully blocked: a player may stand on it. */
    boolean standable(int x, int y) {
        return inside(x, y) && (mask[y * W + x] & (FULL_BLOCK_A | FULL_BLOCK_B | FULL_BLOCK_C)) == 0 && moves[y * W + x] != 0;
    }

    private int m(int x, int y) {
        return inside(x, y) ? mask[y * W + x] & 0xFF : 0x70;
    }

    private boolean blocking(int x, int y, int bit, boolean current) {
        int mk = m(x, y);
        if (bit > -1 && (mk & bit) != 0) {
            return true;
        }
        return !current && (mk & (FULL_BLOCK_A | FULL_BLOCK_B | FULL_BLOCK_C)) != 0;
    }

    private boolean adjacent(int startX, int startY, int destX, int destY) {
        int cx = startX;
        int cy = startY;
        boolean myXBlocked = false;
        boolean myYBlocked = false;
        boolean newXBlocked = false;
        boolean newYBlocked = false;
        if (startX > destX) {
            myXBlocked = blocking(startX, startY, WALL_EAST, true);
            newXBlocked = blocking(startX - 1, startY, WALL_WEST, false);
            cx = startX - 1;
        } else if (startX < destX) {
            myXBlocked = blocking(startX, startY, WALL_WEST, true);
            newXBlocked = blocking(startX + 1, startY, WALL_EAST, false);
            cx = startX + 1;
        }
        if (startY > destY) {
            myYBlocked = blocking(startX, startY, WALL_NORTH, true);
            newYBlocked = blocking(startX, startY - 1, WALL_SOUTH, false);
            cy = startY - 1;
        } else if (startY < destY) {
            myYBlocked = blocking(startX, startY, WALL_SOUTH, true);
            newYBlocked = blocking(startX, startY + 1, WALL_NORTH, false);
            cy = startY + 1;
        }
        if (myXBlocked && myYBlocked || myXBlocked && startY == destY || myYBlocked && startX == destX) {
            return false;
        }
        if (newXBlocked && newYBlocked || newXBlocked && startY == cy || newYBlocked && startX == cx) {
            return false;
        }
        if (myXBlocked && newXBlocked || myYBlocked && newYBlocked) {
            return false;
        }
        if (cx > startX) {
            newXBlocked = blocking(cx, cy, WALL_EAST, false);
        } else if (cx < startX) {
            newXBlocked = blocking(cx, cy, WALL_WEST, false);
        }
        if (cy > startY) {
            newYBlocked = blocking(cx, cy, WALL_NORTH, false);
        } else if (cy < startY) {
            newYBlocked = blocking(cx, cy, WALL_SOUTH, false);
        }
        if (newXBlocked && newYBlocked || newXBlocked && startY == cy || newYBlocked && startX == cx) {
            return false;
        }
        if (myXBlocked && newXBlocked || myYBlocked && newYBlocked) {
            return false;
        }
        boolean diagonal = false;
        if (startX + 1 == destX && startY + 1 == destY) {
            diagonal = blocking(startX + 1, startY + 1, WALL_NORTH + WALL_EAST, false);
        } else if (startX + 1 == destX && startY - 1 == destY) {
            diagonal = blocking(startX + 1, startY - 1, WALL_SOUTH + WALL_EAST, false);
        } else if (startX - 1 == destX && startY + 1 == destY) {
            diagonal = blocking(startX - 1, startY + 1, WALL_NORTH + WALL_WEST, false);
        } else if (startX - 1 == destX && startY - 1 == destY) {
            diagonal = blocking(startX - 1, startY - 1, WALL_SOUTH + WALL_WEST, false);
        }
        if (diagonal) {
            return false;
        }
        return !passThrough(startX, startY, destX, destY);
    }

    /** {@code Pathing.diagonalPassThrough}: a diagonal squeezing between two blocked corners. */
    private boolean passThrough(int x, int y, int nx, int ny) {
        int full = FULL_BLOCK_A + FULL_BLOCK_C;
        if (nx == x - 1 && ny == y - 1) {
            if ((m(x - 1, y) & full) != 0 && ((m(x, y - 1) & WALL_EAST) != 0 || (m(x - 1, y - 1) & WALL_WEST) != 0)) {
                return true;
            }
            return (m(x, y - 1) & full) != 0 && ((m(x - 1, y) & WALL_NORTH) != 0 || (m(x - 1, y - 1) & WALL_SOUTH) != 0);
        } else if (nx == x + 1 && ny == y - 1) {
            if ((m(x + 1, y) & full) != 0 && ((m(x, y - 1) & WALL_WEST) != 0 || (m(x + 1, y - 1) & WALL_EAST) != 0)) {
                return true;
            }
            return (m(x, y - 1) & full) != 0 && ((m(x + 1, y) & WALL_NORTH) != 0 || (m(x + 1, y - 1) & WALL_SOUTH) != 0);
        } else if (nx == x - 1 && ny == y + 1) {
            if ((m(x - 1, y) & full) != 0 && ((m(x, y + 1) & WALL_EAST) != 0 || (m(x - 1, y + 1) & WALL_WEST) != 0)) {
                return true;
            }
            return (m(x, y + 1) & full) != 0 && ((m(x - 1, y) & WALL_SOUTH) != 0 || (m(x - 1, y + 1) & WALL_NORTH) != 0);
        } else if (nx == x + 1 && ny == y + 1) {
            if ((m(x + 1, y) & full) != 0 && ((m(x, y + 1) & WALL_WEST) != 0 || (m(x + 1, y + 1) & WALL_EAST) != 0)) {
                return true;
            }
            return (m(x, y + 1) & full) != 0 && ((m(x + 1, y) & WALL_SOUTH) != 0 || (m(x + 1, y + 1) & WALL_NORTH) != 0);
        }
        return false;
    }

    boolean canStep(int x, int y, int nx, int ny) {
        int dx = nx - x;
        int dy = ny - y;
        for (int d = 0; d < 8; d++) {
            if (View.STEP_X[d] == dx && View.STEP_Y[d] == dy) {
                return (moves[y * W + x] & 1 << d) != 0;
            }
        }
        return dx == 0 && dy == 0;
    }

    /**
     * Where {@code Path.addStep}'s slide from {@code a} toward {@code b} ends (Walking.addStep, without players): the
     * last tile it can step to, at most {@link #MAX_LEG} steps on.
     */
    int slide(int a, int b) {
        int lastX = x(a);
        int lastY = y(a);
        int tx = x(b);
        int ty = y(b);
        int diffX = tx - lastX;
        int diffY = ty - lastY;
        int steps = 0;
        while ((diffX != 0 || diffY != 0) && steps < MAX_LEG) {
            int moveX = Integer.signum(diffX);
            int moveY = Integer.signum(diffY);
            boolean canX = canStep(lastX, lastY, tx - (diffX - moveX), ty - diffY);
            boolean canY = canStep(lastX, lastY, tx - diffX, ty - (diffY - moveY));
            boolean canXY = canStep(lastX, lastY, tx - (diffX - moveX), ty - (diffY - moveY));
            if (diffX != 0 && diffY != 0 && canX && canY) {
                if (canXY) {
                    diffX -= moveX;
                    diffY -= moveY;
                } else {
                    return pack(lastX, lastY);
                }
            } else if (diffX != 0 && canX) {
                diffX -= moveX;
            } else if (diffY != 0 && canY) {
                diffY -= moveY;
            } else {
                return pack(lastX, lastY);
            }
            lastX = tx - diffX;
            lastY = ty - diffY;
            steps++;
        }
        return pack(lastX, lastY);
    }

    /**
     * The shortest path from {@code start} to the nearest tile {@code goal} accepts within {@code maxSteps}, start
     * first, or null.
     */
    int[] path(int start, IntPredicate goal, int maxSteps) {
        int[] reached = search(start, goal, maxSteps);
        return reached == null ? null : reached;
    }

    private int[] search(int start, IntPredicate goal, int maxSteps) {
        java.util.Arrays.fill(dist, -1);
        ArrayDeque<Integer> q = new ArrayDeque<>();
        int s = x(start) + y(start) * W;
        dist[s] = 0;
        q.add(s);
        while (!q.isEmpty()) {
            int c = q.poll();
            int cx = c % W;
            int cy = c / W;
            if (goal.test(pack(cx, cy))) {
                return trace(c);
            }
            if (dist[c] >= maxSteps) {
                continue;
            }
            int mv = moves[c];
            for (int d = 0; d < 8; d++) {
                if ((mv & 1 << d) == 0) {
                    continue;
                }
                int n = c + View.STEP_X[d] + View.STEP_Y[d] * W;
                if (dist[n] < 0) {
                    dist[n] = dist[c] + 1;
                    from[n] = (byte) d;
                    q.add(n);
                }
            }
        }
        return null;
    }

    /** After {@link #search} with no goal: the path to {@code tile}, or null if it was not reached. */
    int[] traceTo(int tile) {
        int c = x(tile) + y(tile) * W;
        return dist[c] < 0 ? null : trace(c);
    }

    /** Every tile within {@code maxSteps} of {@code start}, for {@link #traceTo} and {@link #reached}. */
    void flood(int start, int maxSteps) {
        search(start, t -> false, maxSteps);
    }

    int reached(int tile) {
        int c = x(tile) + y(tile) * W;
        return dist[c];
    }

    private int[] trace(int c) {
        int n = dist[c] + 1;
        int[] out = new int[n];
        for (int i = n - 1; i >= 0; i--) {
            out[i] = pack(c % W, c / W);
            if (i > 0) {
                int d = from[c];
                c -= View.STEP_X[d] + View.STEP_Y[d] * W;
            }
        }
        return out;
    }

    /** A path's waypoints: from each, the furthest later tile the slide reaches exactly. */
    int[] waypoints(int[] path) {
        if (path.length == 0) {
            return path;
        }
        int[] out = new int[path.length];
        int n = 0;
        out[n++] = path[0];
        int i = 0;
        while (i < path.length - 1) {
            int best = i + 1;
            for (int j = Math.min(path.length - 1, i + MAX_LEG); j > i + 1; j--) {
                if (slide(path[i], path[j]) == path[j]) {
                    best = j;
                    break;
                }
            }
            out[n++] = path[best];
            i = best;
        }
        return java.util.Arrays.copyOf(out, n);
    }

    static int[] reversed(int[] a) {
        int[] r = new int[a.length];
        for (int i = 0; i < a.length; i++) {
            r[i] = a[a.length - 1 - i];
        }
        return r;
    }

    /** The standable tile nearest {@code (x, y)} within {@code r}, or -1. */
    int nearestStandable(int x, int y, int r) {
        for (int d = 0; d <= r; d++) {
            for (int dy = -d; dy <= d; dy++) {
                for (int dx = -d; dx <= d; dx++) {
                    if (Math.max(Math.abs(dx), Math.abs(dy)) == d && standable(x + dx, y + dy)) {
                        return pack(x + dx, y + dy);
                    }
                }
            }
        }
        return -1;
    }
}
