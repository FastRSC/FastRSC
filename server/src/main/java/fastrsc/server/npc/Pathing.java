package fastrsc.server.npc;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.world.defs.TileDef;
import fastrsc.world.map.WorldArea;
import fastrsc.world.spawn.MoveRestrict;

/**
 * An NPC's walking: {@code Path.addStep} to plan, {@code WalkingQueue.processNextMovement} to step, and
 * {@code PathValidation.checkAdjacent} behind both, as upstream runs them for an NPC (Path.java,
 * WalkingQueue.java, PathValidation.java). Collision comes from the tiles; a player is blocked by an NPC as
 * {@code npc_blocking} says; an NPC's step by every NPC and by a player, the plan of its walk that holds by a player only
 * (U230).
 */
public final class Pathing {

    private static final int WALL_NORTH = 1;
    private static final int WALL_EAST = 1 << 1;
    private static final int WALL_SOUTH = 1 << 2;
    private static final int WALL_WEST = 1 << 3;
    private static final int FULL_BLOCK_A = 1 << 4;
    private static final int FULL_BLOCK_B = 1 << 5;
    private static final int FULL_BLOCK_C = 1 << 6;

    /**
     * Which mobs a test sees: none (the walls alone), upstream's (the plan of a walk that does not hold), those the plan of
     * a walk that holds sees, or those a step sees (U230).
     */
    private enum Mobs {
        NONE, UPSTREAM, PLAN, STEP
    }

    private final GameWorld world;
    private final int npcBlocking;

    public Pathing(GameWorld world) {
        this.world = world;
        this.npcBlocking = world.config.custom().npcBlocking();
    }

    /**
     * {@code Mob.walk}: the queue reset, then a path to the tile planned from where the NPC stands. {@code holds}: a step
     * of this walk that a mob blocks waits for it, and its plan passes through every NPC (U230).
     */
    public void walk(Npc n, int x, int y, boolean holds) {
        n.resetPath();
        n.walkHolds = holds;
        // Upstream's planner sees the mobs its steps do (Path.java:87-89, :112-122), so at npc_blocking 2 it plans around
        // an aggressive NPC and stops a walk short at one on its diagonal. Jagex's NPCs plan through every NPC: the
        // recordings' NPCs step around a blocker on a diagonal about as often whether it stood there when the walk
        // began or came after, aggressive or not. The plan of a walk that holds sees no NPC,
        // a deliberate deviation (design §2, U230); one that does not, a chase's or a plugin's, is upstream's.
        Mobs plan = holds ? Mobs.PLAN : Mobs.UPSTREAM;
        int[] steps = n.path;
        int size = 1;
        int lastX = n.x;
        int lastY = n.y;
        int diffX = x - lastX;
        int diffY = y - lastY;
        while (Math.abs(diffX) > 0 || Math.abs(diffY) > 0) {
            long next = planStep(n, lastX, lastY, x, y, diffX, diffY, plan);
            if (next == NO_STEP) {
                break;
            }
            diffX = (int) (next >> 32);
            diffY = (int) next;
            // addStepInternal: at most 50 waypoints, the start included; a step that goes nowhere is not one.
            int sx = x - diffX;
            int sy = y - diffY;
            if (size < Npc.MAX_PATH && (sx != lastX || sy != lastY)) {
                steps[size - 1] = WorldArea.pack(sx, sy);
                size++;
                lastX = sx;
                lastY = sy;
            }
        }
        // Path.finish drops the start.
        n.pathHead = 0;
        n.pathLen = size - 1;
    }

    /**
     * Whether the NPC's walk would wait at its next step: one of a walk that holds that only a mob blocks, with no step
     * around it (U230).
     */
    public boolean waitsAtNextStep(Npc n) {
        if (n.pathLen == 0 || !n.walkHolds) {
            return false;
        }
        int next = n.path[n.pathHead];
        int x = WorldArea.x(next);
        int y = WorldArea.y(next);
        return !checkAdjacent(n, n.x, n.y, x, y) && adjacent(n, n.x, n.y, x, y, Mobs.NONE)
                && stepAround(n, x, y, n.path[n.pathHead + n.pathLen - 1]) == NO_TILE;
    }

    private static final int NO_TILE = -1;

    /**
     * The step a walk that holds takes instead of one a mob blocks, toward its last tile {@code end}: along the axis with
     * the more of the walk left (x on a tie), or else along the other, where the walk has some left on it, the step is not
     * the blocked one and it is free; {@link #NO_TILE} when neither is (U230).
     */
    private int stepAround(Npc n, int destX, int destY, int end) {
        int dx = WorldArea.x(end) - n.x;
        int dy = WorldArea.y(end) - n.y;
        boolean xFirst = Math.abs(dx) >= Math.abs(dy);
        for (int i = 0; i < 2; i++) {
            boolean alongX = xFirst == (i == 0);
            int ax = n.x + (alongX ? Integer.signum(dx) : 0);
            int ay = n.y + (alongX ? 0 : Integer.signum(dy));
            if ((ax != n.x || ay != n.y) && (ax != destX || ay != destY) && checkAdjacent(n, n.x, n.y, ax, ay)) {
                return WorldArea.pack(ax, ay);
            }
        }
        return NO_TILE;
    }

    /** {@link #planStep}'s answer when the zigzag finds no way: {@code Path.addStep} returns there (Path.java:122-123). */
    private static final long NO_STEP = Long.MIN_VALUE;

    /**
     * One turn of {@code Path.addStep}'s loop (Path.java:79-163) from the plan's last tile: the differences left to the
     * target once its next waypoint is taken, packed x high and y low, or {@link #NO_STEP}.
     */
    private long planStep(Npc n, int lastX, int lastY, int x, int y, int diffX, int diffY, Mobs plan) {
        int moveX = Math.max(-1, Math.min(1, diffX));
        int moveY = Math.max(-1, Math.min(1, diffY));
        boolean canWalkX = adjacent(n, lastX, lastY, x - (diffX - moveX), y - diffY, plan);
        boolean canWalkY = adjacent(n, lastX, lastY, x - diffX, y - (diffY - moveY), plan);
        boolean canWalkXY = adjacent(n, lastX, lastY, x - (diffX - moveX), y - (diffY - moveY), plan);
        if (Math.abs(diffX) > 0 && Math.abs(diffY) > 0 && canWalkX && canWalkY) {
            if (canWalkXY) {
                diffX -= moveX;
                diffY -= moveY;
            } else {
                boolean canWalkX2 = adjacent(n, x - (diffX - moveX), y - diffY, x - (diffX - moveX), y - (diffY - moveY), plan);
                boolean canWalkY2 = adjacent(n, x - diffX, y - (diffY - moveY), x - (diffX - moveX), y - (diffY - moveY), plan);
                if (plan == Mobs.PLAN) {
                    // Upstream steps along x when the diagonal's tile can be reached from the x tile, else along y when
                    // from the y tile, else ends the plan (Path.java:110-123), so an NPC walking at a tree or a wall's end
                    // stops there. Jagex's idle NPCs step along y only when the diagonal's tile can be reached from the x
                    // tile, else along x, and walk on, as the recordings show, a deliberate deviation (design §2, U244).
                    if (canWalkX2) {
                        diffY -= moveY;
                    } else {
                        diffX -= moveX;
                    }
                } else if (canWalkX2) {
                    diffX -= moveX;
                } else if (canWalkY2) {
                    diffY -= moveY;
                } else {
                    return NO_STEP;
                }
            }
        } else if (Math.abs(diffX) > 0 && canWalkX) {
            diffX -= moveX;
        } else if (Math.abs(diffY) > 0 && canWalkY) {
            diffY -= moveY;
        } else {
            diffX -= moveX;
            diffY -= moveY;
        }
        return ((long) diffX << 32) | (diffY & 0xffffffffL);
    }

    /**
     * Whether the NPC's type may not stand on the tile (U246): a tile is indoors when its ground overlay is a floor of
     * type 2 (TileDef's third field).
     */
    boolean forbidden(Npc n, int x, int y) {
        int restrict = MoveRestrict.of(n.id);
        return restrict != MoveRestrict.NONE && MoveRestrict.forbids(restrict, indoors(x, y));
    }

    /** Whether the tile's ground overlay is a floor of type 2, an indoor floor. */
    boolean indoors(int x, int y) {
        if (!WorldArea.withinWorld(x, y)) {
            return false;
        }
        int overlay = world.landscape.overlay(x, y) & 0xff;
        if (overlay == 0) {
            return false;
        }
        TileDef d = world.image.definitions().tile(overlay - 1);
        return d != null && d.unknown() == 2;
    }

    /** {@code WalkingQueue.processNextMovement} for an NPC. */
    public void step(Npc n) {
        if (n.pathLen == 0) {
            return;
        }
        int end = n.path[n.pathHead + n.pathLen - 1];
        int next = n.path[n.pathHead++];
        n.pathLen--;
        int destX = WorldArea.x(next);
        int destY = WorldArea.y(next);
        // Upstream's NPCs walk any floor. Jagex's restricted types never stepped onto the floor kind theirs forbids, an
        // idle walk or a retreat ending at such a step, as the recordings show, a deliberate deviation (design §2, U246).
        if (n.walkHolds && forbidden(n, destX, destY)) {
            n.resetPath();
            return;
        }
        if (!checkAdjacent(n, n.x, n.y, destX, destY)) {
            // Upstream drops the walk at any failed step (WalkingQueue.java:93-96). Jagex's NPCs, on a walk that holds,
            // wait at a step only a mob blocks and take it once the tile is free, or step instead along the axis with
            // the more of the walk left, or else along the other, where the walk has some left on it and the step is
            // free, and walk on from there, as the recordings show, a deliberate deviation (design §2, U230).
            // A chasing NPC's walk never holds: an idle walk its chase has not replaced yet drops as upstream's, whichever
            // chase it is, a deliberate deviation (design §2, U230).
            if (!n.walkHolds || n.state == NpcAi.State.AGGRO || !adjacent(n, n.x, n.y, destX, destY, Mobs.NONE)) {
                n.resetPath();
                return;
            }
            int around = stepAround(n, destX, destY, end);
            if (around == NO_TILE) {
                n.pathHead--;
                n.pathLen++;
                n.held = true;
                return;
            }
            int ax = WorldArea.x(around);
            int ay = WorldArea.y(around);
            // The step around a mob is a step too: onto the floor the type forbids, the walk ends,
            // a deliberate deviation (design §2, U246).
            if (forbidden(n, ax, ay)) {
                n.resetPath();
                return;
            }
            int endX = WorldArea.x(end);
            int endY = WorldArea.y(end);
            n.held = false;
            if (inBounds(ax, ay, n.loc.minX() - 12, n.loc.minY() - 12, n.loc.maxX() + 12, n.loc.maxY() + 12)) {
                face(n, ax, ay);
                moveTo(n, ax, ay);
            }
            if (ax == endX && ay == endY) {
                n.resetPath();
            } else {
                walk(n, endX, endY, true);
            }
            return;
        }
        n.held = false;
        // An NPC never steps more than 12 tiles outside its box (WalkingQueue.java:96-101).
        if (inBounds(destX, destY, n.loc.minX() - 12, n.loc.minY() - 12, n.loc.maxX() + 12, n.loc.maxY() + 12)
                || (destX == 0 && destY == 0)) {
            face(n, destX, destY);
            moveTo(n, destX, destY);
        }
        if (n.pathLen == 0) {
            n.pathHead = 0;
        }
    }

    /** {@code Mob.setLocation(point, false)}, then the region's last-move order. */
    public void moveTo(Npc n, int x, int y) {
        if (Math.abs(n.x - x) <= 1 && Math.abs(n.y - y) <= 1) {
            n.hasMoved = true;
        } else {
            n.teleporting = true;
        }
        n.x = x;
        n.y = y;
        world.regions.moved(n);
    }

    /** {@code Mob.face(Point)} through {@code Formulae.getDirection} (Formulae.java:134-164). */
    static void face(Npc n, int x, int y) {
        int deltaX = n.x - x;
        int deltaY = n.y - y;
        int dir;
        if (deltaX < 0) {
            dir = deltaY > 0 ? 1 : deltaY == 0 ? 2 : 3;
        } else if (deltaX > 0) {
            dir = deltaY < 0 ? 5 : deltaY == 0 ? 6 : 7;
        } else if (deltaY > 0) {
            dir = 0;
        } else if (deltaY < 0) {
            dir = 4;
        } else {
            dir = -1;
        }
        if (dir != -1) {
            n.setSprite(dir);
        }
    }

    static boolean inBounds(int x, int y, int x1, int y1, int x2, int y2) {
        return x >= x1 && x <= x2 && y >= y1 && y <= y2;
    }

    /** {@code PathValidation.checkAdjacent} (PathValidation.java:523-623) for an NPC's step. */
    public boolean checkAdjacent(Npc mob, int startX, int startY, int destX, int destY) {
        return adjacent(mob, startX, startY, destX, destY, Mobs.STEP);
    }

    /**
     * {@code PathValidation.checkAdjacent} as the plan of an NPC's walk that does not hold sees the mobs, upstream's
     * (Path.java:87-89, :112-122): a plugin's walk ({@code SheepHerder.walkMob}).
     */
    public boolean checkAdjacentForPlan(Npc mob, int startX, int startY, int destX, int destY) {
        return adjacent(mob, startX, startY, destX, destY, Mobs.UPSTREAM);
    }

    /** {@code PathValidation.checkAdjacent} with the walls alone, no mob seen. */
    boolean wallsAllow(Npc mob, int startX, int startY, int destX, int destY) {
        return adjacent(mob, startX, startY, destX, destY, Mobs.NONE);
    }

    /** {@code PathValidation.checkAdjacent} for a player walking. */
    public boolean checkAdjacentForPlayer(Player walker, int startX, int startY, int destX, int destY) {
        return adjacent(walker, startX, startY, destX, destY, Mobs.STEP);
    }

    /** {@code mob} is the one walking, a player or an NPC. */
    private boolean adjacent(fastrsc.server.model.Mob mob, int startX, int startY, int destX, int destY, Mobs mobs) {
        // Upstream lets a diagonal step pass a mob on one of the two tiles beside it (PathValidation.java:535-567); Jagex's
        // NPCs never step past an NPC or a player there, as the recordings show, a deliberate deviation (design §2, U230).
        if (mobs == Mobs.STEP && mob instanceof Npc n && authentic(n) && startX != destX && startY != destY
                && (isMobBlocking(mob, destX, startY, mobs) || isMobBlocking(mob, startX, destY, mobs))) {
            return false;
        }
        int cx = startX;
        int cy = startY;
        boolean myXBlocked = false;
        boolean myYBlocked = false;
        boolean newXBlocked = false;
        boolean newYBlocked = false;
        if (startX > destX) {
            myXBlocked = checkBlocking(mob, mobs, startX, startY, WALL_EAST, true);
            newXBlocked = checkBlocking(mob, mobs, startX - 1, startY, WALL_WEST, false);
            cx = startX - 1;
        } else if (startX < destX) {
            myXBlocked = checkBlocking(mob, mobs, startX, startY, WALL_WEST, true);
            newXBlocked = checkBlocking(mob, mobs, startX + 1, startY, WALL_EAST, false);
            cx = startX + 1;
        }
        if (startY > destY) {
            myYBlocked = checkBlocking(mob, mobs, startX, startY, WALL_NORTH, true);
            newYBlocked = checkBlocking(mob, mobs, startX, startY - 1, WALL_SOUTH, false);
            cy = startY - 1;
        } else if (startY < destY) {
            myYBlocked = checkBlocking(mob, mobs, startX, startY, WALL_SOUTH, true);
            newYBlocked = checkBlocking(mob, mobs, startX, startY + 1, WALL_NORTH, false);
            cy = startY + 1;
        }
        if (myXBlocked && myYBlocked) return false;
        if (myXBlocked && startY == destY) return false;
        if (myYBlocked && startX == destX) return false;
        if (newXBlocked && newYBlocked) return false;
        if (newXBlocked && startY == cy) return false;
        if (newYBlocked && startX == cx) return false;
        if ((myXBlocked && newXBlocked) || (myYBlocked && newYBlocked)) return false;
        if (cx > startX) {
            newXBlocked = checkBlocking(mob, mobs, cx, cy, WALL_EAST, false);
        } else if (cx < startX) {
            newXBlocked = checkBlocking(mob, mobs, cx, cy, WALL_WEST, false);
        }
        if (cy > startY) {
            newYBlocked = checkBlocking(mob, mobs, cx, cy, WALL_NORTH, false);
        } else if (cy < startY) {
            newYBlocked = checkBlocking(mob, mobs, cx, cy, WALL_SOUTH, false);
        }
        if (newXBlocked && newYBlocked) return false;
        if (newXBlocked && startY == cy) return false;
        if (newYBlocked && startX == cx) return false;
        if (myXBlocked && newXBlocked) return false;
        if (myYBlocked && newYBlocked) return false;
        boolean diagonalBlocked = false;
        if (startX + 1 == destX && startY + 1 == destY) {
            diagonalBlocked = checkBlocking(mob, mobs, startX + 1, startY + 1, WALL_NORTH + WALL_EAST, false);
        } else if (startX + 1 == destX && startY - 1 == destY) {
            diagonalBlocked = checkBlocking(mob, mobs, startX + 1, startY - 1, WALL_SOUTH + WALL_EAST, false);
        } else if (startX - 1 == destX && startY + 1 == destY) {
            diagonalBlocked = checkBlocking(mob, mobs, startX - 1, startY + 1, WALL_NORTH + WALL_WEST, false);
        } else if (startX - 1 == destX && startY - 1 == destY) {
            diagonalBlocked = checkBlocking(mob, mobs, startX - 1, startY - 1, WALL_SOUTH + WALL_WEST, false);
        }
        if (diagonalBlocked) {
            return false;
        }
        return !diagonalPassThrough(startX, startY, destX, destY);
    }

    /** {@code PathValidation.checkBlocking} (PathValidation.java:625-635): the walls, the mobs, then other players in mode 2. */
    private boolean checkBlocking(fastrsc.server.model.Mob mob, Mobs mobs, int x, int y, int bit, boolean isCurrentTile) {
        int mask = world.traversalMask(x, y);
        boolean blocked = isBlocking(mask, (byte) bit, isCurrentTile);
        if (mobs == Mobs.NONE) {
            return blocked;
        }
        blocked |= isMobBlocking(mob, x, y, mobs);
        if (mob instanceof Player p && world.config.custom().playerBlocking() == 2) {
            blocked |= isPlayerBlocking(p, x, y);
        }
        return blocked;
    }

    /**
     * {@code PathValidation.isPlayerBlocking} (PathValidation.java:637-655): the tile kept as the last clicked,
     * then in modes 1 and 2 the first other player on it the walker can see, faced and blocking. Upstream's
     * {@code Region.getPlayer(x, y, observer, false)} filters no one out as self (Region.java:228-235), so in mode 2,
     * which tests the walker's own tile too (:625-635), the walker blocks itself; a deliberate deviation (design §2, U74).
     */
    public boolean isPlayerBlocking(Player p, int x, int y) {
        p.lastTileClicked = WorldArea.pack(x, y);
        int mode = world.config.custom().playerBlocking();
        if (mode != 1 && mode != 2) {
            return false;
        }
        Player other = world.regions.playerMayStand(x, y)
                ? world.regions.playerAt(x, y, o -> o != p && !fastrsc.server.view.ViewUpdater.invisibleTo(o, p))
                : null;
        if (other != null) {
            fastrsc.server.player.Walking.facePlayer(p, other.x, other.y);
            return true;
        }
        return false;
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

    /** {@code PathValidation.isMobBlocking(player, x, y)} (PathValidation.java:658-693): only an NPC blocks a player. */
    public boolean blocksPlayer(Player p, int x, int y) {
        return isMobBlocking(p, x, y, Mobs.STEP);
    }

    /**
     * An NPC of the world's spawns, which U230 covers. One a plugin, a command or a fixture spawned walks and blocks as
     * upstream's do: the recordings' summoned demons (Thrantax, Merlin's Crystal) step onto one another's tiles.
     */
    public static boolean authentic(Npc n) {
        return n.shouldRespawn;
    }

    /**
     * {@code PathValidation.isMobBlocking} for an NPC walking (PathValidation.java:658-693). Only the
     * first NPC on the tile counts, and when it is there and alive, it decides: a player on the same tile
     * is never looked at.
     */
    private boolean isMobBlocking(fastrsc.server.model.Mob mob, int x, int y, Mobs mobs) {
        if (mob.x == x && mob.y == y) {
            return false;
        }
        Player walker = mob instanceof Player p ? p : null;
        // Region.getNpc: the first NPC on the tile the walker can see (Region.java:261-267); only a player observes.
        Npc npc = !world.regions.npcMayStand(x, y) ? null : walker == null ? world.regions.npcAt(x, y)
                : world.regions.npcAt(x, y, n -> !fastrsc.server.view.ViewUpdater.npcInvisibleTo(world, n, walker));
        if (npc != null && !npc.killed && !npc.removed) {
            if (walker == null && mobs != Mobs.UPSTREAM && authentic((Npc) mob) && authentic(npc)) {
                // Upstream lets npc_blocking decide for an NPC walker too (PathValidation.java:671-686), so at 2 only an
                // aggressive NPC blocks one (:679-680); Jagex's NPCs never step onto a tile another NPC holds, and an
                // idle walk's plan passes through every one, as the recordings show, a deliberate deviation (design §2, U230).
                return mobs != Mobs.PLAN;
            }
            switch (npcBlocking) {
                case 0:
                    return false;
                case 1:
                    // The walker's combat level under twice the NPC's plus one, and an aggressive NPC (PathValidation.java:672-675).
                    int level = walker != null ? fastrsc.server.view.ViewUpdater.combatLevel(world, walker)
                            : fastrsc.server.view.ViewUpdater.combatLevel(world, ((Npc) mob).maxLevel);
                    return level < npc.def.combatLevel() * 2 + 1 && npc.def.aggressive();
                case 2:
                    return npc.def.aggressive();
                case 3:
                    return npc.def.attackable();
                case 4:
                    return true;
                default:
                    break;
            }
        }
        // Region.getPlayer(x, y, npc, false): an invisible player, of higher rank than any NPC, is not seen.
        return walker == null && world.regions.playerAt(x, y, pl -> !pl.cacheBool("invisible", false)) != null;
    }

    /** {@code PathValidation.checkDiagonalPassThroughCollisions} (PathValidation.java:283-312). */
    private boolean diagonalPassThrough(int x, int y, int nx, int ny) {
        if (nx == x - 1 && ny == y - 1) {
            return northeast(x, y);
        } else if (nx == x + 1 && ny == y - 1) {
            return northwest(x, y);
        } else if (nx == x - 1 && ny == y + 1) {
            return southeast(x, y);
        } else if (nx == x + 1 && ny == y + 1) {
            return southwest(x, y);
        }
        return false;
    }

    private int mask(int x, int y) {
        return world.traversalMask(x, y);
    }

    private boolean northeast(int x, int y) {
        if ((mask(x - 1, y) & (FULL_BLOCK_A + FULL_BLOCK_C)) != 0) {
            if ((mask(x, y - 1) & WALL_EAST) != 0) return true;
            if ((mask(x - 1, y - 1) & WALL_WEST) != 0) return true;
        }
        if ((mask(x, y - 1) & (FULL_BLOCK_A + FULL_BLOCK_C)) != 0) {
            if ((mask(x - 1, y) & WALL_NORTH) != 0) return true;
            return (mask(x - 1, y - 1) & WALL_SOUTH) != 0;
        }
        return false;
    }

    /** The second wall test reads the tile south-west, not north-west (PathValidation.java:385). */
    private boolean northwest(int x, int y) {
        if ((mask(x + 1, y) & (FULL_BLOCK_B + FULL_BLOCK_C)) != 0) {
            if ((mask(x, y - 1) & WALL_WEST) != 0) return true;
            if ((mask(x + 1, y + 1) & WALL_EAST) != 0) return true;
        }
        if ((mask(x, y - 1) & (FULL_BLOCK_B + FULL_BLOCK_C)) != 0) {
            if ((mask(x + 1, y) & WALL_NORTH) != 0) return true;
            return (mask(x + 1, y - 1) & WALL_SOUTH) != 0;
        }
        return false;
    }

    private boolean southeast(int x, int y) {
        if ((mask(x - 1, y) & (FULL_BLOCK_B + FULL_BLOCK_C)) != 0) {
            if ((mask(x, y + 1) & WALL_EAST) != 0) return true;
            if ((mask(x - 1, y + 1) & WALL_WEST) != 0) return true;
        }
        if ((mask(x, y + 1) & (FULL_BLOCK_B + FULL_BLOCK_C)) != 0) {
            if ((mask(x - 1, y) & WALL_SOUTH) != 0) return true;
            return (mask(x - 1, y + 1) & WALL_NORTH) != 0;
        }
        return false;
    }

    private boolean southwest(int x, int y) {
        if ((mask(x + 1, y) & (FULL_BLOCK_A + FULL_BLOCK_C)) != 0) {
            if ((mask(x, y + 1) & WALL_WEST) != 0) return true;
            if ((mask(x + 1, y + 1) & WALL_EAST) != 0) return true;
        }
        if ((mask(x, y + 1) & (FULL_BLOCK_A + FULL_BLOCK_C)) != 0) {
            if ((mask(x + 1, y) & WALL_SOUTH) != 0) return true;
            return (mask(x + 1, y + 1) & WALL_NORTH) != 0;
        }
        return false;
    }
}
