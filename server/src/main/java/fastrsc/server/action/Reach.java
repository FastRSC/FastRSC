package fastrsc.server.action;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.WorldObject;
import fastrsc.world.defs.SceneryDef;

/**
 * The reach tests the interactions use, as upstream writes them: {@code PathValidation.checkAdjacentDistance}
 * and {@code checkPath} (PathValidation.java:35-282), which read walls and the projectile flag but no
 * mob, and {@code Mob.atObject} (Mob.java:197-282).
 */
public final class Reach {

    private static final int WALL_NORTH = 1;
    private static final int WALL_EAST = 1 << 1;
    private static final int WALL_SOUTH = 1 << 2;
    private static final int WALL_WEST = 1 << 3;
    private static final int FULL_BLOCK_A = 1 << 4;
    private static final int FULL_BLOCK_B = 1 << 5;
    private static final int FULL_BLOCK_C = 1 << 6;

    private final GameWorld world;

    public Reach(GameWorld world) {
        this.world = world;
    }

    /** {@code checkAdjacentDistance(world, cur, next, ignoreProjectileAllowed)}: the diagonal walls checked. */
    public boolean adjacentDistance(int startX, int startY, int destX, int destY, boolean ignoreProjectileAllowed) {
        return adjacentDistance(startX, startY, destX, destY, ignoreProjectileAllowed, true);
    }

    /** {@code PathValidation.checkAdjacentDistance} (PathValidation.java:118-260). */
    public boolean adjacentDistance(int startX, int startY, int destX, int destY, boolean ignoreProjectileAllowed, boolean wantDiagCheck) {
        int cx = startX;
        int cy = startY;
        boolean myXBlocked = false;
        boolean myYBlocked = false;
        boolean newXBlocked = false;
        boolean newYBlocked = false;
        boolean ipa = ignoreProjectileAllowed;
        if (startX > destX) {
            myXBlocked = blocking(startX, startY, WALL_EAST, true, ipa);
            newXBlocked = blocking(startX - 1, startY, WALL_WEST, false, ipa);
            cx = startX - 1;
        } else if (startX < destX) {
            myXBlocked = blocking(startX, startY, WALL_WEST, true, ipa);
            newXBlocked = blocking(startX + 1, startY, WALL_EAST, false, ipa);
            cx = startX + 1;
        }
        if (startY > destY) {
            myYBlocked = blocking(startX, startY, WALL_NORTH, true, ipa);
            newYBlocked = blocking(startX, startY - 1, WALL_SOUTH, false, ipa);
            cy = startY - 1;
        } else if (startY < destY) {
            myYBlocked = blocking(startX, startY, WALL_SOUTH, true, ipa);
            newYBlocked = blocking(startX, startY + 1, WALL_NORTH, false, ipa);
            cy = startY + 1;
        }
        if (myXBlocked && myYBlocked) return false;
        if (myXBlocked && startY == destY) return false;
        if (myYBlocked && startX == destX) return false;
        if (newXBlocked && newYBlocked) return false;
        if (cx > startX) {
            newXBlocked = blocking(cx, cy, WALL_EAST, false, ipa);
        } else if (cx < startX) {
            newXBlocked = blocking(cx, cy, WALL_WEST, false, ipa);
        }
        if (cy > startY) {
            newYBlocked = blocking(cx, cy, WALL_NORTH, false, ipa);
        } else if (cy < startY) {
            newYBlocked = blocking(cx, cy, WALL_SOUTH, false, ipa);
        }
        if (newXBlocked && newYBlocked) return false;
        if (newXBlocked && startY == cy) return false;
        if (newYBlocked && startX == cx) return false;
        if (myXBlocked && newXBlocked) return false;
        if (myYBlocked && newYBlocked) return false;
        boolean diagonalBlocked = false;
        if (startX + 1 == destX && startY + 1 == destY) {
            diagonalBlocked = blocking(startX + 1, startY + 1, wantDiagCheck ? WALL_NORTH + WALL_EAST : -1, false, ipa);
        } else if (startX + 1 == destX && startY - 1 == destY) {
            diagonalBlocked = blocking(startX + 1, startY - 1, wantDiagCheck ? WALL_SOUTH + WALL_EAST : -1, false, ipa);
        } else if (startX - 1 == destX && startY + 1 == destY) {
            diagonalBlocked = blocking(startX - 1, startY + 1, wantDiagCheck ? WALL_NORTH + WALL_WEST : -1, false, ipa);
        } else if (startX - 1 == destX && startY - 1 == destY) {
            diagonalBlocked = blocking(startX - 1, startY - 1, wantDiagCheck ? WALL_SOUTH + WALL_WEST : -1, false, ipa);
        }
        if (diagonalBlocked) {
            return false;
        }
        int xDiff = destX - startX;
        int yDiff = destY - startY;
        if (Math.abs(xDiff) == 1 && Math.abs(yDiff) == 1) {
            // A bit of -2 reads only the diagonal walls (PathValidation.java:242-250).
            return !(blocking(startX + xDiff, startY, -2, false, ipa) || blocking(startX, startY + yDiff, -2, false, ipa));
        }
        return true;
    }

    /** {@code checkBlockingDistance}: a tile that lets projectiles through blocks nothing, unless that is ignored. */
    private boolean blocking(int x, int y, int bit, boolean isCurrentTile, boolean ignoreProjectileAllowed) {
        if (!ignoreProjectileAllowed && world.collision.projectileAllowed(x, y)) {
            return false;
        }
        return isBlocking(world.traversalMask(x, y), (byte) bit, isCurrentTile);
    }

    /** {@code PathValidation.isBlocking} (PathValidation.java:267-281). */
    static boolean isBlocking(int mask, byte bit, boolean isCurrentTile) {
        if (bit > -1 && (mask & bit) != 0) {
            return true;
        }
        if (!isCurrentTile && (mask & FULL_BLOCK_A) != 0) {
            return true;
        }
        if (!isCurrentTile && (mask & FULL_BLOCK_B) != 0) {
            return true;
        }
        return bit > -2 && !isCurrentTile && (mask & FULL_BLOCK_C) != 0;
    }

    /**
     * {@code PathValidation.checkPath} (PathValidation.java:35-68): every step of the straight line from
     * the source to the destination, projectiles' clips honoured.
     */
    public boolean path(int srcX, int srcY, int destX, int destY) {
        int curX = srcX;
        int curY = srcY;
        int diffX = destX - srcX;
        int diffY = destY - srcY;
        int max = Math.max(Math.abs(diffX), Math.abs(diffY));
        for (int i = 0; i < max; i++) {
            if (diffX > 0) {
                diffX--;
            } else if (diffX < 0) {
                diffX++;
            }
            if (diffY > 0) {
                diffY--;
            } else if (diffY < 0) {
                diffY++;
            }
            int nx = destX - diffX;
            int ny = destY - diffY;
            if (!adjacentDistance(curX, curY, nx, ny, false)) {
                return false;
            }
            curX = nx;
            curY = ny;
        }
        return true;
    }

    /** {@code GameObject.getObjectBoundary} (GameObject.java:48-128): the low and high corners. */
    public int[] boundary(WorldObject o) {
        int dir = o.direction();
        int minX = o.x();
        int minY = o.y();
        int maxX = minX;
        int maxY = minY;
        if (o.type() == 0) {
            SceneryDef def = world.image.definitions().scenery(o.id());
            int worldWidth;
            int worldHeight;
            if (dir != 0 && dir != 4) {
                worldWidth = def.height();
                worldHeight = def.width();
            } else {
                worldHeight = def.height();
                worldWidth = def.width();
            }
            maxX = worldWidth + o.x() - 1;
            maxY = worldHeight + o.y() - 1;
            if (def.type() == 2 || def.type() == 3) {
                if (dir == 0) {
                    ++worldWidth;
                    --minX;
                }
                if (dir == 2) {
                    ++worldHeight;
                }
                if (dir == 6) {
                    --minY;
                    ++worldHeight;
                }
                if (dir == 4) {
                    ++worldWidth;
                }
                maxX = worldWidth + o.x() - 1;
                maxY = worldHeight + o.y() - 1;
            }
        } else if (o.type() == 1) {
            if (dir == 0) {
                minY = o.y() - 1;
            } else if (dir == 1) {
                minX = o.x() - 1;
            } else if (dir == 2 || dir == 3) {
                minX = o.x() - 1;
                minY = o.y() - 1;
                maxX = o.x() + 1;
                maxY = o.y() + 1;
            }
        }
        return new int[] {minX, minY, maxX, maxY};
    }

    /** {@code Mob.atObject} (Mob.java:197-214), with the path's state as the walker has it. */
    public boolean atObject(Mob m, WorldObject o, boolean finishedPath) {
        int[] b = boundary(o);
        int lowX = b[0];
        int lowY = b[1];
        int highX = b[2];
        int highY = b[3];
        if (o.type() == 0) {
            int defType = world.image.definitions().scenery(o.id()).type();
            if (defType == 2 || defType == 3) {
                return m.x >= lowX && m.x <= highX && m.y >= lowY && m.y <= highY;
            }
            return canReach(m, lowX, highX, lowY, highY) || (finishedPath && canReachDiagonal(m, lowX, highX, lowY, highY))
                    || closeSpecObject(m, o, lowX, lowY, highX, highY);
        } else if (o.type() == 1) {
            return m.x >= lowX && m.x <= highX && m.y >= lowY && m.y <= highY;
        }
        return false;
    }

    /**
     * {@code Mob.closeSpecObject} (Mob.java:217-236). The braces of its last two tests nest, so the
     * altars from 1228 on only ever answer false.
     */
    private static boolean closeSpecObject(Mob m, WorldObject o, int lowX, int lowY, int highX, int highY) {
        int lowXDiff = Math.abs(m.x - lowX);
        int highXDiff = Math.abs(m.x - highX);
        int lowYDiff = Math.abs(m.y - lowY);
        int highYDiff = Math.abs(m.y - highY);
        if (o.id() >= 1190 && o.id() <= 1225) {
            return (lowXDiff <= 2 || highXDiff <= 2) && (lowYDiff <= 2 || highYDiff <= 2);
        } else if (o.id() == 1227) {
            return (lowXDiff <= 2 || highXDiff <= 2) && highYDiff <= 3;
        }
        return false;
    }

    /** {@code Mob.canReach(minX, maxX, minY, maxY)} (Mob.java:238-256): the tile north is not among them. */
    private boolean canReach(Mob m, int minX, int maxX, int minY, int maxY) {
        int x = m.x;
        int y = m.y;
        if (x >= minX && x <= maxX && y >= minY && y <= maxY) {
            return true;
        }
        if (minX <= x - 1 && maxX >= x - 1 && minY <= y && maxY >= y && (world.traversalMask(x - 1, y) & WALL_WEST) == 0) {
            return true;
        }
        if (1 + x >= minX && x + 1 <= maxX && y >= minY && maxY >= y && (WALL_EAST & world.traversalMask(x + 1, y)) == 0) {
            return true;
        }
        return minX <= x && maxX >= x && y - 1 >= minY && maxY >= y - 1 && (WALL_SOUTH & world.traversalMask(x, y - 1)) == 0;
    }

    /** {@code Mob.canReachDiagonal} (Mob.java:258-281). */
    private boolean canReachDiagonal(Mob m, int minX, int maxX, int minY, int maxY) {
        int x = m.x;
        int y = m.y;
        if (minX <= x && x <= maxX && minY <= y + 1 && maxY >= y + 1 && (WALL_NORTH & world.traversalMask(x, y + 1)) == 0) {
            return true;
        }
        if (minX <= x - 1 && maxX >= x - 1 && minY <= y - 1 && maxY >= y - 1
                && (world.traversalMask(x - 1, y - 1) & (WALL_SOUTH | WALL_WEST)) == 0) {
            return true;
        }
        if (1 + x >= minX && x + 1 <= maxX && y - 1 >= minY && maxY >= y - 1
                && ((WALL_SOUTH | WALL_EAST) & world.traversalMask(x + 1, y - 1)) == 0) {
            return true;
        }
        if (minX <= x - 1 && maxX >= x - 1 && minY <= y + 1 && maxY >= y + 1
                && (world.traversalMask(x - 1, y + 1) & (WALL_NORTH | WALL_WEST)) == 0) {
            return true;
        }
        return 1 + x >= minX && x + 1 <= maxX && y + 1 >= minY && maxY >= y + 1
                && ((WALL_NORTH | WALL_EAST) & world.traversalMask(x + 1, y + 1)) == 0;
    }

    /**
     * {@code Mob.nextStep} (Mob.java:293-348): the tile one step from ({@code myX}, {@code myY}) towards the
     * mob, null when the walls or a full block stop it; the mob's own tile stands for itself.
     */
    public int[] nextStep(int myX, int myY, Mob e) {
        return step(myX, myY, e.x, e.y, false);
    }

    /**
     * {@code Mob.canReach(entity)} for a ground item (Mob.java:282-291): {@code nextStep} towards it, tile by
     * tile, gets there.
     */
    public boolean canReach(Mob m, GroundItem g) {
        int[] at = {m.x, m.y};
        while (at[0] != g.x || at[1] != g.y) {
            at = step(at[0], at[1], g.x, g.y, true);
            if (at == null) {
                return false;
            }
        }
        return true;
    }

    /** {@code Mob.canReach(entity)} for a mob (Mob.java:282-291): {@code nextStep} towards it, tile by tile, gets there. */
    public boolean canReach(Mob m, Mob target) {
        int[] at = {m.x, m.y};
        while (at[0] != target.x || at[1] != target.y) {
            at = step(at[0], at[1], target.x, target.y, false);
            if (at == null) {
                return false;
            }
        }
        return true;
    }

    /** {@code nextStep} towards ({@code toX}, {@code toY}), the target a ground item when {@code item}. */
    private int[] step(int myX, int myY, int toX, int toY, boolean item) {
        if (myX == toX && myY == toY) {
            return new int[] {myX, myY};
        }
        int newX = myX;
        int newY = myY;
        boolean myXBlocked = false;
        boolean myYBlocked = false;
        boolean newXBlocked = false;
        boolean newYBlocked = false;
        if (myX > toX) {
            myXBlocked = blocking(myX - 1, myY, 8, toX, toY, item);
            newX = myX - 1;
        } else if (myX < toX) {
            myXBlocked = blocking(myX + 1, myY, 2, toX, toY, item);
            newX = myX + 1;
        }
        if (myY > toY) {
            myYBlocked = blocking(myX, myY - 1, 4, toX, toY, item);
            newY = myY - 1;
        } else if (myY < toY) {
            myYBlocked = blocking(myX, myY + 1, 1, toX, toY, item);
            newY = myY + 1;
        }
        if ((myXBlocked && myYBlocked) || (myXBlocked && myY == newY) || (myYBlocked && myX == newX)) {
            return null;
        }
        if (newX > myX) {
            newXBlocked = blocking(newX, newY, 2, toX, toY, item);
        } else if (newX < myX) {
            newXBlocked = blocking(newX, newY, 8, toX, toY, item);
        }
        if (newY > myY) {
            newYBlocked = blocking(newX, newY, 1, toX, toY, item);
        } else if (newY < myY) {
            newYBlocked = blocking(newX, newY, 4, toX, toY, item);
        }
        // Upstream tests myYBlocked again where newYBlocked would be expected (Mob.java:339).
        if ((newXBlocked && newYBlocked) || (newXBlocked && myY == newY) || (myYBlocked && myX == newX)) {
            return null;
        }
        if ((myXBlocked && newXBlocked) || (myYBlocked && newYBlocked)) {
            return null;
        }
        return new int[] {newX, newY};
    }

    /**
     * {@code Mob.isBlocking(entity, x, y, bit)} (Mob.java:351-365): the wall bit, or any full block, but the
     * third full block not on a ground item's own tile.
     */
    private boolean blocking(int x, int y, int bit, int toX, int toY, boolean item) {
        int val = world.traversalMask(x, y);
        if ((val & bit) != 0 || (val & FULL_BLOCK_A) != 0 || (val & FULL_BLOCK_B) != 0) {
            return true;
        }
        return (val & FULL_BLOCK_C) != 0 && !(item && x == toX && y == toY);
    }
}
