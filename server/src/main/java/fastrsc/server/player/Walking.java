package fastrsc.server.player;

import fastrsc.server.action.Triggers;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.npc.Pathing;
import fastrsc.world.map.WorldArea;

/**
 * A player's walking: {@code Path.addStep} per waypoint the client sent (Path.java:49-164), and
 * {@code WalkingQueue.processNextMovement} once a tick (WalkingQueue.java:54-110).
 */
public final class Walking {

    /** {@code Path.MAXIMUM_SIZE}: waypoints, the start included. */
    private static final int MAX_PATH = 50;
    /** {@code KITTEN_ACTIVITY_THRESHOLD} (Player.java:82). */
    private static final int KITTEN_ACTIVITY = 50;
    /** {@code ItemId.CAT}. */
    private static final int CAT = 1119;
    /** {@code ItemId.KITTEN}. */
    private static final int KITTEN = 1096;

    private final GameWorld world;
    private final Pathing pathing;
    private Triggers triggers;

    public Walking(GameWorld world) {
        this.world = world;
        this.pathing = new Pathing(world);
        this.triggers = Triggers.none(world);
        String refusal = fastrsc.server.UnsupportedSettings.maxWalkingSpeed(world.config);
        if (refusal != null) {
            throw new fastrsc.world.config.ConfigException(refusal);
        }
    }

    /** The plugin seam a step's cat growth goes to. */
    void triggers(Triggers t) {
        this.triggers = t;
    }

    /**
     * {@code WalkRequest} after its checks (WalkRequest.java:96-110): the old path dropped, the first
     * step and each offset from it added, the start dropped. {@code walkToPoint} is the path's type, a walk to a
     * point or to an entity (:99).
     */
    public void walkTo(Player p, int firstX, int firstY, int[] dx, int[] dy, boolean walkToPoint) {
        p.walkQueue.clear();
        p.pathSet = true;
        int[] path = new int[MAX_PATH * 2];
        path[0] = p.x;
        path[1] = p.y;
        int[] size = {1};
        addStep(p, path, size, firstX, firstY, walkToPoint);
        for (int i = 0; i < dx.length; i++) {
            addStep(p, path, size, firstX + dx[i], firstY + dy[i], walkToPoint);
        }
        for (int i = 1; i < size[0]; i++) {
            p.walkQueue.add(new int[] {path[i * 2], path[i * 2 + 1]});
        }
    }

    /**
     * {@code Mob.walk} (Mob.java:689-697), a script's walk: the queue reset, which runs a drop waiting on
     * the walk, then a path to the tile as a walk to a point. {@code WalkingQueue.finished} is an empty
     * {@code walkQueue}.
     */
    public void walk(Player p, int x, int y) {
        reset(world, p);
        walkTo(p, x, y, new int[0], new int[0], true);
    }

    /**
     * {@code Mob.walkToEntity} (Mob.java:715-721): the queue reset, which runs a drop waiting on the walk,
     * then one waypoint at the tile.
     */
    public void walkToEntity(Player p, int x, int y) {
        reset(world, p);
        p.pathSet = true;
        int[] path = new int[MAX_PATH * 2];
        path[0] = p.x;
        path[1] = p.y;
        int[] size = {1};
        addStep(p, path, size, x, y, false);
        for (int i = 1; i < size[0]; i++) {
            p.walkQueue.add(new int[] {path[i * 2], path[i * 2 + 1]});
        }
    }

    /**
     * {@code Path.addStep}: one tile per move, sliding along walls, as an NPC's path does.
     *
     * <p>Upstream walks on past a full path, a pass a tile to each later step however far (Path.java:79-164), each pass
     * checking collisions from the last waypoint and adding nothing (:166-204): a packet of far steps would cost the
     * game thread seconds. Those passes are left out where they would repeat the pass before, to the same end
     * ({@link #repeats}): whatever their checks read or do (a tile outside the world throws, and in mode 2 each check
     * runs the player-blocking test, which keeps the tile and faces a player), the pass before read and did it already.
     * What is left of the walk is upstream's, pass for pass.
     */
    private void addStep(Player p, int[] path, int[] size, int x, int y, boolean walkToPoint) {
        int lastX = path[(size[0] - 1) * 2];
        int lastY = path[(size[0] - 1) * 2 + 1];
        int diffX = x - lastX;
        int diffY = y - lastY;
        boolean tested = world.config.custom().playerBlocking() == 1 && walkToPoint && !p.isFollowing();
        // The walk to a point's test made, and the walk let on: the test again would find the same.
        boolean testPassed = false;
        // The last pass's checks (signature) and step, when it began on a full path and stepped; -1 for none.
        int stepped = -1;
        int stepX = 0;
        int stepY = 0;
        while (Math.abs(diffX) > 0 || Math.abs(diffY) > 0) {
            if (stepped >= 0 && !(tested && !testPassed && (Math.abs(diffX) == 1 || Math.abs(diffY) == 1))) {
                int passes = repeats(lastX, lastY, x, y, diffX, diffY, stepped, stepX, stepY);
                if (passes > 0) {
                    diffX -= passes * stepX;
                    diffY -= passes * stepY;
                }
            }
            boolean full = size[0] == MAX_PATH;
            int checks = full ? signature(lastX, lastY, x, y, diffX, diffY) : -1;
            int wasX = diffX;
            int wasY = diffY;
            stepped = -1;
            int moveX = Math.max(-1, Math.min(1, diffX));
            int moveY = Math.max(-1, Math.min(1, diffY));
            boolean canWalkX = adjacent(p, lastX, lastY, x - (diffX - moveX), y - diffY);
            boolean canWalkY = adjacent(p, lastX, lastY, x - diffX, y - (diffY - moveY));
            boolean canWalkXY = adjacent(p, lastX, lastY, x - (diffX - moveX), y - (diffY - moveY));
            // A walk to a point ends short of a player it can see on the target once either axis is one off it
            // (Path.java:91-99), which need not be the last step.
            if (tested && (Math.abs(diffX) == 1 || Math.abs(diffY) == 1)) {
                if (pathing.isPlayerBlocking(p, x, y)) {
                    return;
                }
                testPassed = true;
            }
            boolean zigzag = false;
            if (Math.abs(diffX) > 0 && Math.abs(diffY) > 0 && canWalkX && canWalkY) {
                zigzag = !canWalkXY;
                if (canWalkXY) {
                    diffX -= moveX;
                    diffY -= moveY;
                } else {
                    boolean canWalkX2 = adjacent(p, x - (diffX - moveX), y - diffY, x - (diffX - moveX), y - (diffY - moveY));
                    boolean canWalkY2 = adjacent(p, x - diffX, y - (diffY - moveY), x - (diffX - moveX), y - (diffY - moveY));
                    if (canWalkX2) {
                        diffX -= moveX;
                    } else if (canWalkY2) {
                        diffY -= moveY;
                    } else {
                        return;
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
            if (full && !zigzag) {
                stepped = checks;
                stepX = wasX - diffX;
                stepY = wasY - diffY;
            }
            // addStepInternal: at most 50 waypoints; a step that goes nowhere is not one (Path.java:166-204).
            int sx = x - diffX;
            int sy = y - diffY;
            if (size[0] < MAX_PATH && (sx != lastX || sy != lastY)) {
                path[size[0] * 2] = sx;
                path[size[0] * 2 + 1] = sy;
                size[0]++;
                lastX = sx;
                lastY = sy;
            }
        }
    }

    /**
     * The checks of a pass from the last waypoint {@code lastX}, {@code lastY} toward {@code x}, {@code y} with {@code
     * diffX}, {@code diffY} left: of each of its three destinations, the sign of each axis from the waypoint and whether
     * it is a diagonal neighbour, all that a collision check from the waypoint reads of it
     * ({@link Pathing#checkAdjacentForPlayer}).
     */
    private static int signature(int lastX, int lastY, int x, int y, int diffX, int diffY) {
        int ox = x - diffX - lastX;
        int oy = y - diffY - lastY;
        int mx = Integer.signum(diffX);
        int my = Integer.signum(diffY);
        return toward(ox + mx, oy) * 27 * 27 + toward(ox, oy + my) * 27 + toward(ox + mx, oy + my);
    }

    private static int toward(int dx, int dy) {
        boolean neighbour = Math.abs(dx) == 1 && Math.abs(dy) == 1;
        return ((Integer.signum(dx) + 1) * 3 + Integer.signum(dy) + 1) * 3 + (neighbour ? 1 : 0);
    }

    /**
     * How many passes, from this one at {@code diffX}, {@code diffY} on, repeat the pass before on the same full path,
     * which began with the checks {@code checks} and stepped {@code stepX}, {@code stepY}: each the same checks, so the
     * same answers, reads and player-blocking tests, and the same step. This pass's checks are those, and each axis that
     * steps has left the waypoint by two or more, so every pass after it while both axes keep a step to go reads each
     * destination at the same signs and at no diagonal neighbour; it takes the same branch while the same axes have steps
     * left. That lasts until an axis that steps is one off its step, where the pass is upstream's again. None (0 or
     * less) when this pass's checks are not those, or an axis that steps is within one of the waypoint.
     */
    private static int repeats(int lastX, int lastY, int x, int y, int diffX, int diffY, int checks, int stepX,
            int stepY) {
        if (signature(lastX, lastY, x, y, diffX, diffY) != checks) {
            return 0;
        }
        int passes = Integer.MAX_VALUE;
        if (stepX != 0) {
            if (Math.abs(x - diffX - lastX) < 2 || Integer.signum(diffX) != stepX) {
                return 0;
            }
            passes = Math.abs(diffX) - 1;
        }
        if (stepY != 0) {
            if (Math.abs(y - diffY - lastY) < 2 || Integer.signum(diffY) != stepY) {
                return 0;
            }
            passes = Math.min(passes, Math.abs(diffY) - 1);
        }
        return passes == Integer.MAX_VALUE ? 0 : passes;
    }

    /**
     * {@code Player.teleport(x, y, bubble)} (Player.java:2932-2950): a fight ended first; with the bubble,
     * shown where the player stood to each player in view who may see it, then to the player; the move
     * as a teleport, the path reset, the world info.
     */
    public void teleport(Player p, int x, int y, boolean bubble) {
        if (p.inCombat()) {
            p.lastOpponent = null;
            world.resetCombat.accept(p);
        }
        if (bubble) {
            if (world.feed != null) {
                world.feed.bubble(p, p.x, p.y, false);
            }
            for (Player other : fastrsc.server.view.ViewUpdater.playersInView(world, p.x, p.y)) {
                if (!fastrsc.server.view.ViewUpdater.invisibleTo(p, other)) {
                    other.send(new fastrsc.server.protocol.Outbound.TeleBubble(false, p.x - other.x, p.y - other.y));
                }
            }
            p.send(new fastrsc.server.protocol.Outbound.TeleBubble(false, 0, 0));
        }
        // Player.setLocation(point, true) (Player.java:2953-2967), then Mob.setLocation (Mob.java:667-677).
        morphWalk(world, p, x, y);
        p.appearanceChanged = true;
        p.teleporting = true;
        p.lastMoved = world.gameTime();
        p.warnedToMove = false;
        p.x = x;
        p.y = y;
        world.regions.moved(p);
        reset(world, p);
        p.send(new fastrsc.server.protocol.Outbound.WorldInfo(p.index, 2304, 1776, p.y / 944, 944));
    }

    /**
     * {@code Functions.displayTeleportBubble} (Functions.java:1372-1377), content's: the bubble at a tile,
     * to every player in view of {@code p}, itself among them, each at its own offset.
     */
    public void teleportBubble(Player p, int x, int y, boolean grab) {
        if (world.feed != null) {
            world.feed.bubble(p, x, y, grab);
        }
        for (Player other : fastrsc.server.view.ViewUpdater.playersInView(world, p.x, p.y)) {
            other.send(new fastrsc.server.protocol.Outbound.TeleBubble(grab, x - other.x, y - other.y));
        }
    }

    /**
     * {@code WalkingQueue.reset} (WalkingQueue.java:129-139), which {@code Mob.resetPath} calls: no path,
     * then the drop waiting on the walk, if any, run.
     */
    public static void reset(GameWorld world, Player p) {
        p.walkQueue.clear();
        p.pathSet = false;
        if (p.dropItemEvent != null) {
            world.runDropEvent.accept(p);
        }
    }

    private boolean adjacent(Player p, int sx, int sy, int dx, int dy) {
        return pathing.checkAdjacentForPlayer(p, sx, sy, dx, dy);
    }

    /**
     * {@code WalkingQueue.processNextMovement} for a player (WalkingQueue.java:66-114): a path set and
     * walked to its end is reset now, so a drop that waited on it runs the tick after the last step.
     */
    public void step(Player p) {
        if (!p.pathSet) {
            finishedWalking(p);
            return;
        }
        int[] next = p.walkQueue.poll();
        if (next == null) {
            finishedWalking(p);
            reset(world, p);
            return;
        }
        p.wasWalking = true;
        // A player content set to blink (::blink) is put at the path's end at once, and stays put on its last step
        // (WalkingQueue.java:81-87).
        if (Boolean.TRUE.equals(p.attributes.get("blink"))) {
            int[] last = p.walkQueue.peekLast();
            if (last != null) {
                teleport(p, last[0], last[1], false);
            }
            return;
        }
        if (!adjacent(p, p.x, p.y, next[0], next[1])) {
            reset(world, p);
            return;
        }
        face(p, next[0], next[1]);
        setLocation(p, next[0], next[1]);
        incrementActivity(world, p, 2, triggers);
    }

    /**
     * {@code Player.setLocation(point, false)} (Player.java:2953-2967): an unskulled player's
     * appearance counts as changed on every step; then {@code Mob.setLocation} (Mob.java:665-677).
     */
    public void setLocation(Player p, int x, int y) {
        if (!p.skulled()) {
            p.appearanceChanged = true;
        }
        morphWalk(world, p, x, y);
        if (Math.abs(p.x - x) <= 1 && Math.abs(p.y - y) <= 1) {
            p.hasMoved = true;
        } else {
            p.teleporting = true;
        }
        p.x = x;
        p.y = y;
        p.lastMoved = world.gameTime();
        world.regions.moved(p);
    }

    /**
     * {@code handlePlayerFinishedWalking} (WalkingQueue.java:28-61): once a walk runs dry, a player not busy
     * faces another it can see on the tile the player-blocking test last looked at, within a tile of it, and
     * forgets the tile.
     */
    private void finishedWalking(Player p) {
        if (p.wasWalking && !p.busy && p.lastTileClicked != -1) {
            int tx = WorldArea.x(p.lastTileClicked);
            int ty = WorldArea.y(p.lastTileClicked);
            Player target = world.regions.playerAt(tx, ty, o -> !fastrsc.server.view.ViewUpdater.invisibleTo(o, p));
            if (target != null && target != p && Math.abs(p.x - tx) <= 1 && Math.abs(p.y - ty) <= 1) {
                face(p, target.x, target.y);
            }
            p.lastTileClicked = -1;
        }
        p.wasWalking = false;
    }

    /**
     * {@code Player.setLocation}'s scenery morph (Player.java:2961-2963): a player morphed into scenery takes it along, before
     * it moves.
     */
    public static void morphWalk(fastrsc.server.model.GameWorld world, Player p, int x, int y) {
        if (p.sceneryMorph >= 0) {
            world.sceneryMorphWalk.accept(p, fastrsc.world.map.WorldArea.pack(x, y));
        }
    }

    /** {@code Mob.face(entity)}, for the player-blocking test (Mob.java:401-412). */
    public static void facePlayer(Player p, int x, int y) {
        face(p, x, y);
    }

    /** {@code Mob.face(Point)} through {@code Formulae.getDirection} (Formulae.java:134-164). */
    private static void face(Player p, int x, int y) {
        int deltaX = p.x - x;
        int deltaY = p.y - y;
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
            return;
        }
        if (p.sprite != dir) {
            p.spriteChanged = true;
            p.sprite = dir;
        }
    }

    /**
     * {@code Player.incrementActivity} (Player.java:1950-1958): 2 a step, 5 a periodic save; every 50 the
     * cat growth trigger, for a player carrying a kitten, the one plugin that blocks it
     * (KittenToCat.java:195-197). Upstream fires it kitten or not, and its default plugin, which does
     * nothing, ends its script like any plugin, which lets the player's NPC go when no other plugin of the
     * player's runs (ScriptContext.java:411-430): the Sheep Herder stops herding, a pickpocketed workman is
     * let go. A deliberate deviation (design §2, U38).
     */
    static void incrementActivity(GameWorld world, Player p, int amount, Triggers triggers) {
        int restrict = world.config.game().restrictItemId();
        if (restrict >= 0 && restrict < CAT) {
            return;
        }
        p.activity += amount;
        if (p.activity >= KITTEN_ACTIVITY) {
            p.activity -= KITTEN_ACTIVITY;
            if (p.inventory.stream().noneMatch(i -> i.id == KITTEN)) {
                return;
            }
            // Run from the update phase too, with the epoch standing: the trigger only queues its plugins' events
            // (PlayerEvents.updateTimeouts).
            triggers.handle(Triggers.Trigger.CAT_GROWTH, p);
        }
    }
}
