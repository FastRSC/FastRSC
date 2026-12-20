package fastrsc.server.npc;

import fastrsc.server.action.Movement;
import fastrsc.server.combat.Combat;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.rng.Purpose;
import fastrsc.server.rng.Stream;
import java.util.List;

/**
 * The NPC phase of a tick, one NPC at a time in index order ({@code GameStateUpdater.processNpcs},
 * GameStateUpdater.java:1303-1319): {@code Npc.updatePosition} (Npc.java:945-978), the interaction a
 * player holds it in or else its {@code NpcBehavior} (model/entity/npc/NpcBehavior.java), then one step.
 */
public final class NpcAi {

    /** {@code NpcBehavior.State}. */
    public enum State {
        ROAM, AGGRO, COMBAT, RETREAT, TACKLE, TACKLE_RETREAT
    }

    /** The plague sheep never roam (NpcBehavior.java:87-93). */
    private static final int FIRST_PLAGUE_SHEEP = 430;
    private static final int FOURTH_PLAGUE_SHEEP = 433;
    private static final int ROAM_RADIUS = 8;
    /** One roll in {@code WANDER_ODDS}, on each due tick of an idle NPC or of its idle walk under way, starts a walk (U193). */
    private static final int WANDER_ODDS = 8;
    private static final int GNOME_BALLER_TEAMNORTH = 609;
    private static final int GNOME_BALLER_TEAMSOUTH = 610;
    /** {@code ItemId.GNOME_BALL}. */
    private static final int GNOME_BALL = 981;
    /** {@code NpcId.UNDEADONE} and {@code NpcId.ROWDY_GUARD}: the two types that hunt from {@link #HUNT_RANGE} (U231). */
    private static final int UNDEAD_ONE = 542;
    private static final int ROWDY_GUARD = 716;
    private static final int HUNT_RANGE = 4;

    private final GameWorld world;
    private final Pathing pathing;
    /** The walk a waiting NPC holds, kept while a roll's walk is tried (U230). */
    private final int[] heldPath = new int[Npc.MAX_PATH];
    /** {@code ceil(640 / GAME_TICK)}: timers stated in authentic ticks stretch on a faster tick (NpcBehavior.java:44). */
    private final int tickFactor;
    private Movement movement;
    private Combat combat;
    private java.util.function.Consumer<Player> resetAll = p -> {};
    private fastrsc.server.player.Crowns crowns;
    private fastrsc.server.player.Experience experience;

    /** Whether its name lower-cased is "gnome baller": its definition never changes, so it is worked out once an NPC. */
    private static boolean gnomeBaller(Npc n) {
        if (n.gnomeBaller == 0) {
            n.gnomeBaller = "gnome baller".equals(n.def.name().toLowerCase()) ? (byte) 2 : (byte) 1;
        }
        return n.gnomeBaller == 2;
    }

    public NpcAi(GameWorld world) {
        this.world = world;
        this.pathing = new Pathing(world);
        this.tickFactor = (int) Math.ceil(640.0 / world.gameTick);
    }

    /** The parts combat needs, once the player side exists. */
    public void wire(Movement movement, Combat combat, java.util.function.Consumer<Player> resetAll, fastrsc.server.player.Crowns crowns) {
        this.movement = movement;
        this.combat = combat;
        this.resetAll = resetAll;
        this.crowns = crowns;
        this.experience = new fastrsc.server.player.Experience(world);
        combat.retreat = this::retreat;
    }

    public Pathing pathing() {
        return pathing;
    }

    /**
     * The tiles beyond the view range ({@code VIEW_DISTANCE * 8 - 1}) that a sleeping NPC wakes within: a woken NPC's
     * catch-up walk stays within its box and the 12 tiles past it, never into a player's view unseen.
     */
    static final int WAKE_MARGIN = 16;
    /** The most ticks of idle walking a woken NPC catches up on: enough walks that where it stands is spread over its box. */
    static final int CATCH_UP_TICKS = 256;

    /** By index, the NPC asleep in that slot ({@code npc_sleep}), else null; and the tick it fell asleep. */
    private Npc[] asleep;
    private long[] asleepSince;
    private int wakeDistance;

    /**
     * {@code npc_sleep}: from now on an idle NPC far from every player sleeps, its behaviour and its step skipped, and
     * catches up on its idle walking when it wakes ({@link #sleepPass}).
     */
    public void sleepFarFromPlayers() {
        if (world.config.game().wantCustomWalkSpeed()) {
            throw new IllegalStateException("npc_sleep needs want_custom_walking_speed off");
        }
        asleep = new Npc[world.npcs.length];
        asleepSince = new long[world.npcs.length];
        wakeDistance = world.config.client().viewDistance() * 8 - 1 + WAKE_MARGIN;
    }

    /** Whether the NPC sleeps this tick: {@link #process} skips it, and so does the stat restoration. */
    public boolean asleep(Npc n) {
        return asleep != null && asleep[n.index] == n;
    }

    /**
     * With {@code npc_sleep}, before the tick's NPC phases: in index order, an NPC that may sleep ({@link #maySleep}) and is
     * more than {@link #wakeDistance} tiles on either axis from every player at ({@code xs[k]}, {@code ys[k]}) falls
     * asleep, and a sleeper that is within it of one, or may sleep no longer, wakes and catches up on the ticks it slept
     * ({@link #catchUp}).
     */
    public void sleepPass(int[] xs, int[] ys, int players, NpcStatRestore restore) {
        if (asleep == null) {
            return;
        }
        long tick = world.tick();
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            if (n == null) {
                asleep[i] = null;
                continue;
            }
            boolean sleeps = maySleep(n, restore) && farFrom(n, xs, ys, players);
            if (asleep[i] == n) {
                if (!sleeps) {
                    asleep[i] = null;
                    try {
                        catchUp(n, (int) Math.min(CATCH_UP_TICKS, tick - asleepSince[i]));
                    } catch (RuntimeException e) {
                        world.log("Error while waking " + n + ": " + e);
                    }
                }
            } else if (sleeps) {
                asleep[i] = n;
                asleepSince[i] = tick;
            } else {
                asleep[i] = null;
            }
        }
    }

    /**
     * With {@code npc_sleep}, after the players' phases and before the views are written: each sleeper within
     * {@link #wakeDistance} of a player at ({@code xs[k]}, {@code ys[k]}), one that logged in, walked or teleported this
     * tick, wakes and catches up now, so the views written next show none asleep. A join's first view, written in the
     * join, may show a sleeper where it slept: {@link #catchUp}'s teleport sends it anew.
     */
    public void wakeNear(int[] xs, int[] ys, int players) {
        if (asleep == null) {
            return;
        }
        long tick = world.tick();
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = asleep[i];
            if (n != null && world.npcs[i] == n && !farFrom(n, xs, ys, players)) {
                asleep[i] = null;
                try {
                    catchUp(n, (int) Math.min(CATCH_UP_TICKS, tick - asleepSince[i]));
                } catch (RuntimeException e) {
                    world.log("Error while waking " + n + ": " + e);
                }
            }
        }
    }

    private boolean farFrom(Npc n, int[] xs, int[] ys, int players) {
        for (int k = 0; k < players; k++) {
            if (Math.abs(xs[k] - n.x) <= wakeDistance && Math.abs(ys[k] - n.y) <= wakeDistance) {
                return false;
            }
        }
        return true;
    }

    /**
     * An NPC of the world's spawns, roaming and idle, held by nothing and no player, its stats whole and none restoring:
     * one whose tick would be its idle walk and nothing else.
     */
    private boolean maySleep(Npc n, NpcStatRestore restore) {
        return n.state == State.ROAM && Pathing.authentic(n) && !n.inCombat() && !n.busy && !n.respawning && !n.removed
                && !n.unregistering && n.interactingPlayer == null && !huntsOnEntry(n) && restore.idle(n);
    }

    /**
     * A woken NPC's {@code ticks} of idle walking, as its ticks would have run them with no player near: each the roll and
     * the walk it starts ({@link #idleWalk}), then the step, on its own streams, the NPCs still asleep standing where they
     * sleep. One that ends on another tile is shown as a teleport: a viewer may still know it where it slept, from a
     * join's first view, and its last step is not the way there.
     */
    void catchUp(Npc n, int ticks) {
        if (n.id >= FIRST_PLAGUE_SHEEP && n.id <= FOURTH_PLAGUE_SHEEP) {
            return;
        }
        int x = n.x;
        int y = n.y;
        for (int t = 0; t < ticks && n.state == State.ROAM && !n.inCombat() && !n.busy && !n.respawning && !n.removed; t++) {
            idleWalk(n);
            pathing.step(n);
        }
        if (n.x != x || n.y != y) {
            n.teleporting = true;
        }
    }

    /** The phase: every NPC, behaviour then step. An exception skips the rest of that NPC's turn. */
    public void process() {
        boolean updatePosition = !world.config.game().wantCustomWalkSpeed();
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            if (n == null) {
                continue;
            }
            try {
                if (n.unregistering) {
                    world.unregisterNpc(n);
                    continue;
                }
                if (asleep != null && asleep[i] == n) {
                    continue;
                }
                if (updatePosition) {
                    updatePosition(n);
                    pathing.step(n);
                }
            } catch (RuntimeException e) {
                if (e instanceof UnsupportedOperationException u) {
                    world.notBuilt.contain(u, n.toString(), "its movement");
                }
                // GameStateUpdater.java:1316-1319 logs and goes on with the next NPC.
                world.log("Error while updating " + n + ": " + e);
            }
        }
    }

    /**
     * {@code Server.run}'s pass between ticks with {@code want_custom_walking_speed}, for the NPCs: each in index order its
     * {@code Npc.updatePosition}, the interaction or the behaviour every pass, the step once {@code walking_tick} ms have
     * passed (Server.java:782-791, Npc.java:945-977).
     */
    public void customWalk() {
        var game = world.config.game();
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            if (n == null) {
                continue;
            }
            updatePosition(n);
            if (n.stepDue(world.gameTime(), true, game.walkingTick())) {
                pathing.step(n);
            }
        }
    }

    /** {@code moveToAdjacentTile}'s tiles, in its order: east, west, north and south, then the diagonals (Npc.java:920-933). */
    private static final int[][] ADJACENT = {{1, 0}, {-1, 0}, {0, 1}, {0, -1}, {1, 1}, {1, -1}, {-1, 1}, {-1, -1}};

    /**
     * {@code Npc.moveToAdjacentTile} (Npc.java:920-942): a walk to the first neighbouring tile in its box
     * that {@code canWalk} allows, when there is one.
     */
    public void moveToAdjacentTile(Npc n) {
        for (int[] d : ADJACENT) {
            int x = n.x + d[0];
            int y = n.y + d[1];
            if (Pathing.inBounds(x, y, n.loc.minX(), n.loc.minY(), n.loc.maxX(), n.loc.maxY()) && canWalk(n, x, y)) {
                pathing.walk(n, x, y, false);
                return;
            }
        }
    }

    /**
     * {@code Npc.canWalk} (Npc.java:980-1026), its own collision test and not {@code PathValidation}'s: the
     * tile one step along each axis tested with the wall bit facing back, then the tile reached.
     */
    private boolean canWalk(Npc n, int x, int y) {
        int myX = n.x;
        int myY = n.y;
        int newX = x;
        int newY = y;
        boolean myXBlocked = false;
        boolean myYBlocked = false;
        boolean newXBlocked = false;
        boolean newYBlocked = false;
        if (myX > x) {
            myXBlocked = blockingAt(myX - 1, myY, 8);
            newX = myX - 1;
        } else if (myX < x) {
            myXBlocked = blockingAt(myX + 1, myY, 2);
            newX = myX + 1;
        }
        if (myY > y) {
            myYBlocked = blockingAt(myX, myY - 1, 4);
            newY = myY - 1;
        } else if (myY < y) {
            myYBlocked = blockingAt(myX, myY + 1, 1);
            newY = myY + 1;
        }
        if ((myXBlocked && myYBlocked) || (myXBlocked && myY == newY) || (myYBlocked && myX == newX)) {
            return false;
        }
        if (newX > myX) {
            newXBlocked = blockingAt(newX, newY, 2);
        } else if (newX < myX) {
            newXBlocked = blockingAt(newX, newY, 8);
        }
        if (newY > myY) {
            newYBlocked = blockingAt(newX, newY, 1);
        } else if (newY < myY) {
            newYBlocked = blockingAt(newX, newY, 4);
        }
        // The second test repeats myYBlocked where newYBlocked would be expected (Npc.java:1019).
        if ((newXBlocked && newYBlocked) || (newXBlocked && myY == newY) || (myYBlocked && myX == newX)) {
            return false;
        }
        return !((myXBlocked && newXBlocked) || (myYBlocked && newYBlocked));
    }

    /**
     * {@code Npc.checkBlocking} (Npc.java:1028-1042): an NPC or a player on the tile, every one in the view
     * of an NPC next to it; else {@code Npc.isBlocking} (Npc.java:1044-1058): the wall bit, a diagonal wall,
     * or an unwalkable tile.
     */
    private boolean blockingAt(int x, int y, int bit) {
        if (world.regions.npcAt(x, y) != null || world.playerAt(x, y)) {
            return true;
        }
        int mask = world.traversalMask(x, y);
        return (mask & bit) != 0 || (mask & 16) != 0 || (mask & 32) != 0 || (mask & 64) != 0;
    }

    /** {@code Npc.updatePosition} before its step (Npc.java:945-978). */
    private void updatePosition(Npc n) {
        if (huntsOnEntry(n)) {
            noteHuntRange(n);
        }
        Npc.Interaction interaction = n.npcInteraction;
        Player player = n.interactingPlayer;
        if (player != null && player.interactingNpc == n) {
            if (interaction == Npc.Interaction.NPC_TALK_TO || interaction == Npc.Interaction.NPC_USE_ITEM) {
                n.resetPath();
                n.resetRange();
            }
            if (interaction == Npc.Interaction.NPC_TALK_TO && player.x == n.x && player.y == n.y) {
                moveToAdjacentTile(n);
            }
            if (interaction == Npc.Interaction.NPC_TALK_TO || interaction == Npc.Interaction.NPC_USE_ITEM
                    || interaction == Npc.Interaction.NPC_GNOMEBALL_OP) {
                if (n.finishedPath() && !n.inCombat()) {
                    n.face(player.x, player.y);
                }
            }
        } else {
            tick(n);
        }
    }

    /** {@code NpcBehavior.tick} (NpcBehavior.java:66-83). */
    private void tick(Npc n) {
        switch (n.state) {
            case ROAM -> handleRoam(n);
            case AGGRO -> handleAggro(n);
            case COMBAT -> handleCombat(n);
            case TACKLE -> handleTackle(n);
            case RETREAT, TACKLE_RETREAT -> {
                // A retreat waiting on a mob ends as a finished one would: the recordings' retreaters
                // held behind an NPC walk again from about the time a finished retreat ends,
                // a deliberate deviation (design §2, U230).
                if ((n.finishedPath() || n.held) && timerDone(n.combatTimer, 15 * tickFactor)) {
                    n.combatState = Mob.CombatState.WAITING;
                    setRoaming(n);
                }
            }
        }
    }

    /** {@code NpcBehavior.handleRoam} (NpcBehavior.java:85-179). */
    private void handleRoam(Npc n) {
        if (n.id >= FIRST_PLAGUE_SHEEP && n.id <= FOURTH_PLAGUE_SHEEP) {
            return;
        }
        if (n.inCombat()) {
            n.state = State.COMBAT;
            n.target = n.opponent;
            return;
        } else if (n.busy || n.respawning) {
            return;
        }
        long now = world.gameTime();
        if (timerDone(n.combatTimer, 5 * tickFactor)) {
            if ((n.def.aggressive() && !draynorManorSkeleton(n)) || inWilderness(n.x, n.y) || blackKnightsFortress(n)) {
                List<Player> seen = playersInView(n);
                for (int i = 0, size = seen.size(); i < size; i++) {
                    Player p = seen.get(i);
                    if (!p.withinRange(n, aggroRadius(n))) {
                        continue;
                    }
                    // Jagex's UndeadOnes and Rowdy Guards hunt a player only on the turn it becomes one they may hunt
                    // within their range, by coming near or by its fight's end, as the recordings show,
                    // a deliberate deviation (design §2, U231).
                    if (huntsOnEntry(n) && inHuntRangeBefore(n, p)) {
                        continue;
                    }
                    if (!canAggro(n, p)) {
                        continue;
                    }
                    // Player.equals is the username hash (Player.java:1032-1038): the session the NPC was left by, before
                    // a relogin, is this player too.
                    if (n.lastOpponent instanceof Player last && last.usernameHash == p.usernameHash
                            && timerDone(n.lastOpponent.combatTimer, 15 * tickFactor)) {
                        n.lastOpponent = null;
                        setRoaming(n);
                    } else {
                        setChasing(n, p);
                        n.huntTarget = huntsOnEntry(n) ? p : null;
                        handleAggro(n);
                        // Jagex's Rowdy Guard sent its line at the catch, 1 to 2 tiles out, as the recordings show,
                        // a deliberate deviation (design §2, U231).
                        if (n.id != ROWDY_GUARD) {
                            // new AggroEvent(...): its constructor runs the aggro scripts; it is never added (AggroEvent.java:13-19).
                            combat.aggroScripts(n, p);
                            n.executedAggroScript = true;
                        }
                    }
                    return;
                }
            }
        }
        // The tackle check (NpcBehavior.java:138-154): its combat timer test is unscaled. Upstream times the last
        // tackle on the wall clock, the reference on the world's (reference NpcBehavior.java:142).
        if (now - n.lastTackleAttempt > (long) world.gameTick * 5 && timerDone(n.combatTimer, 5)
                && gnomeBaller(n) && n.id != GNOME_BALLER_TEAMNORTH && n.id != GNOME_BALLER_TEAMSOUTH) {
            List<Player> seen = playersInView(n);
            for (int i = 0, size = seen.size(); i < size; i++) {
                Player p = seen.get(i);
                if (!p.withinRange(n, 1) || !carriesUnnoted(p, GNOME_BALL) || !gnomeBallFree(p)) {
                    continue;
                }
                n.state = State.TACKLE;
                n.target = p;
                return;
            }
        }
        idleWalk(n);
    }

    /** The idle walk (U193): the roll, and the walk it starts. */
    private void idleWalk(Npc n) {
        // Jagex's NPCs start a walk on any idle tick, at a chance of 1 in 8 per 640 ms, as the recordings show,
        // a deliberate deviation (design §2, U193).
        // The roll no longer re-arms lastMovement, so only a chase (handleAggro) holds the next walk off for five ticks, and
        // not an UndeadOne's or a Rowdy Guard's own hunt (U231).
        // Jagex's NPCs roll on through an idle walk, a walk the roll starts replacing the one under way, as the
        // recordings show, a deliberate deviation (design §2, U193).
        // A walk that does not hold (a chase's, a plugin's, or any walk of an NPC a plugin spawned) still ends first.
        // Jagex's NPCs waiting on a mob roll too, a walk they start replacing the one held unless it would wait on a mob
        // too, a deliberate deviation (design §2, U230).
        if (timerDone(n.lastMovement, 5 * tickFactor) && timerDone(n.combatTimer, 5 * tickFactor) && (n.finishedPath() || n.walkHolds)) {
            boolean start = startStream(n).nextInt(WANDER_ODDS * tickFactor) == 0;
            if (!n.busy && start && !n.removed && !n.respawning) {
                Stream roam = roamStream(n);
                // Jagex's NPCs on their 2001 square, or their type's fitted one, drew over the whole of it, a walk from
                // rest running past 8 as often as to 8, as the recordings show, the others within 8 of where they stand
                // ({@code Npc.walkablePoint}), a deliberate deviation (design §2, U241, U247, U250).
                int radius = n.wander2001 ? Integer.MAX_VALUE / 2 : ROAM_RADIUS;
                int newX = random(roam, Math.max(n.loc.minX(), n.x - radius), Math.min(n.loc.maxX(), n.x + radius));
                int newY = random(roam, Math.max(n.loc.minY(), n.y - radius), Math.min(n.loc.maxY(), n.y + radius));
                if (Pathing.inBounds(newX, newY, 680, 491, 696, 511)) {
                    // The gnome agility course: stay.
                    newX = n.x;
                    newY = n.y;
                }
                // A deliberate deviation (design §2, U230): an idle walk waits at a step a mob blocks. A waiting NPC keeps
                // the walk it holds when the new one would only wait at its first step: the recordings' waiting NPCs step
                // into the freed tile at the same rate however long they waited.
                boolean held = n.held;
                int heldLen = n.pathLen;
                if (held) {
                    System.arraycopy(n.path, n.pathHead, heldPath, 0, heldLen);
                }
                pathing.walk(n, newX, newY, Pathing.authentic(n));
                if (held && pathing.waitsAtNextStep(n)) {
                    System.arraycopy(heldPath, 0, n.path, 0, heldLen);
                    n.pathHead = 0;
                    n.pathLen = heldLen;
                    n.walkHolds = true;
                    n.held = true;
                }
            }
            if (n.lastOpponent != null) {
                n.lastOpponent = null;
            }
            if (n.interactingPlayer != null) {
                n.interactingPlayer = null;
            }
        }
    }

    /** {@code NpcBehavior.handleAggro} (NpcBehavior.java:181-237). */
    private void handleAggro(Npc n) {
        Mob target = n.target;
        if (target == null || target.removed || target.inCombat() || n.respawning || n.removed) {
            setRoaming(n);
            return;
        }
        if (target.x < n.loc.minX() - 4 || target.x > n.loc.maxX() + 4 || target.y < n.loc.minY() - 4 || target.y > n.loc.maxY() + 4) {
            if (world.config.custom().wantImprovedPathfinding()) {
                throw new fastrsc.server.Unreachable("want_improved_pathfinding is refused at a live boot (UnsupportedSettings)");
            }
            setRoaming(n);
            return;
        }
        if (n.inCombat() && n.opponent != target) {
            n.lastOpponent = null;
            setFighting(n, n.opponent);
            return;
        }
        // Each tick of a chase holds the next walk off for five ticks; Jagex's UndeadOnes and Rowdy Guards wander again at
        // once, as the recordings show, a deliberate deviation (design §2, U231).
        if (!hunting(n)) {
            n.lastMovement = world.gameTime();
        }
        int numTicks = target.combatState == Mob.CombatState.RUNNING ? 5 * tickFactor : (int) Math.ceil(640.0 / world.gameTick);
        if (timerDone(target.combatTimer, numTicks)) {
            if (world.config.custom().wantImprovedPathfinding()) {
                throw new fastrsc.server.Unreachable("want_improved_pathfinding is refused at a live boot (UnsupportedSettings)");
            }
            pathing.walk(n, target.x, target.y, false);
            int[] checked = movement.nextMovement(n);
            if (Mob.withinRange(checked[0], checked[1], target.x, target.y, 1)
                    && movement.reach.adjacentDistance(checked[0], checked[1], target.x, target.y, true, false) && !target.inCombat()) {
                if (target instanceof Player tp && crowns.mimicry(tp) && tp.batch != null && !tp.batch.isComplete()) {
                    // The dodge (NpcBehavior.java:225-231): the target's combat timer five ticks ahead, the NPC
                    // three tiles off on each axis by walk_retreat(-3), the crown's charge used.
                    tp.send(new Outbound.ServerMessage(0, 3, "Your crown shines and you dodge an attack!"));
                    n.combatState = Mob.CombatState.RUNNING;
                    tp.combatTimer = world.gameTime() + world.gameTick * 5L;
                    Stream s = world.streams.stream("npc-retreat", n.index);
                    int x = n.x + random(s, -1, 1) * -3;
                    int y = n.y + random(s, -1, 1) * -3;
                    pathing.walk(n, x, y, false);
                    crowns.useMimicryCharge(tp);
                } else if (n.id == ROWDY_GUARD && hunting(n) && !n.huntCaught && target instanceof Player rp) {
                    // Jagex's Rowdy Guard, on a hunt of its own, takes the chase's step that comes within a tile with the
                    // line alone, and starts the fight on the next turn the test passes, where the fight's start sends the
                    // line and the yell, as the recordings show, a deliberate deviation (design §2, U231).
                    n.huntCaught = true;
                    combat.rowdySpotted(rp);
                } else {
                    setFighting(n, target);
                }
            }
        }
    }

    /** {@code NpcBehavior.handleCombat} (NpcBehavior.java:239-281). */
    private void handleCombat(Npc n) {
        Mob target = n.target;
        if (target == null || n.respawning || n.removed || target.removed) {
            setRoaming(n);
        } else if (!n.inCombat() && timerDone(n.combatTimer, 5 * tickFactor)) {
            n.executedAggroScript = false;
            if (canAggro(n, target) && target == n.lastOpponent) {
                setChasing(n, target);
            } else if (!n.isFollowing()) {
                setRoaming(n);
            }
        }
    }

    /** {@code NpcBehavior.retreat(-1)} (NpcBehavior.java:328-366): the opponent told, the fight ended, a walk anywhere in the box. */
    public void retreat(Npc n) {
        n.state = State.RETREAT;
        Mob opponent = n.opponent;
        if (opponent == null) {
            return;
        }
        opponent.lastOpponent = n;
        n.lastOpponent = opponent;
        n.combatTimer = world.gameTime();
        if (opponent instanceof Player vp) {
            resetAll.accept(vp);
            vp.send(new Outbound.ServerMessage(0, 0, "Your opponent is retreating"));
            if (world.config.game().memberWorld()) {
                vp.send(new Outbound.PlaySound("retreat"));
            }
        }
        n.combatState = Mob.CombatState.RUNNING;
        opponent.combatState = Mob.CombatState.WAITING;
        n.ranAwayTimer = world.tick();
        combat.resetCombatEvent(n);
        Stream s = world.streams.stream("npc-retreat", n.index);
        int x = random(s, n.loc.minX(), n.loc.maxX());
        int y = random(s, n.loc.minY(), n.loc.maxY());
        // The recordings' retreaters held behind an NPC step on once it moves, as idle walks do,
        // a deliberate deviation (design §2, U230).
        pathing.walk(n, x, y, Pathing.authentic(n));
    }

    /**
     * {@code NpcBehavior.canAggro} (NpcBehavior.java:386-411). The login test compares a time in
     * seconds with game ms, so it always passes for a player; an NPC never qualifies.
     */
    private boolean canAggro(Npc n, Mob target) {
        boolean outOfBounds = !(target.x >= n.loc.minX() - 4 && target.x <= n.loc.maxX() + 4 && target.y >= n.loc.minY() - 4
                && target.y <= n.loc.maxY() + 4);
        boolean targetInCombat = target.inCombat();
        boolean isPlayer = target instanceof Player;
        boolean lastLogin = isPlayer && timerDone(((Player) target).lastLogin, 5);
        int numTicks = target.combatState == Mob.CombatState.RUNNING ? 5 : (int) (Math.ceil(640.0 / world.gameTick) - 1);
        boolean timeoutExceeded = timerDone(target.combatTimer, numTicks);
        boolean aggressive = aggressiveCheck(n, target);
        boolean impervious = isPlayer && (fastrsc.server.view.ViewUpdater.invulnerableTo((Player) target, n)
                || fastrsc.server.view.ViewUpdater.invisibleTo((Player) target, n));
        return aggressive && !impervious && !outOfBounds && !targetInCombat && lastLogin && timeoutExceeded;
    }

    /** {@code NpcBehavior.aggressiveCheck} (NpcBehavior.java:379-384). */
    private boolean aggressiveCheck(Npc n, Mob target) {
        boolean bothInWilderness = inWilderness(target.x, target.y) && inWilderness(n.x, n.y);
        if (!(target instanceof Player tp)) {
            throw new fastrsc.server.Unreachable("an NPC is set only on players: the aggro scan walks players and every startCombat of content has one (NpcBehavior.java:379-384)");
        }
        boolean levelMeetsStandard = combatLevel(tp) < n.def.combatLevel() * 2 + 1;
        return n.def.aggressive() && (levelMeetsStandard || bothInWilderness || world.config.retro().npcAggroDontCheckLevel());
    }

    private int combatLevel(Player p) {
        return fastrsc.server.view.ViewUpdater.combatLevel(world, p);
    }

    /** {@code NpcBehavior.setRoaming} (NpcBehavior.java:457-461). */
    private static void setRoaming(Npc n) {
        n.huntTarget = null;
        n.huntCaught = false;
        n.executedAggroScript = false;
        n.target = null;
        n.state = State.ROAM;
    }

    private static void setChasing(Npc n, Mob target) {
        n.state = State.AGGRO;
        n.target = target;
    }

    /** {@code NpcBehavior.setFighting} (NpcBehavior.java:463-466). */
    private void setFighting(Npc n, Mob target) {
        n.huntTarget = null;
        n.huntCaught = false;
        combat.startCombat(n, target);
        n.state = State.COMBAT;
    }

    /**
     * {@code NpcBehavior.aggroRadius}: {@code aggro_range} for every NPC (U35). Jagex's UndeadOnes and Rowdy Guards hunt
     * from 4 tiles, as the recordings show, a deliberate deviation (design §2, U231).
     */
    private int aggroRadius(Npc n) {
        return aggroRadius(n.id, world.config.game().aggroRange());
    }

    /** {@link #aggroRadius(Npc)} of an NPC of id {@code id} on a world of {@code aggro_range} {@code aggroRange}. */
    public static int aggroRadius(int id, int aggroRange) {
        return huntsOnEntry(id) ? HUNT_RANGE : aggroRange;
    }

    /** An UndeadOne or a Rowdy Guard: it hunts from {@link #HUNT_RANGE}, on entry only (U231). */
    private static boolean huntsOnEntry(Npc n) {
        return huntsOnEntry(n.id);
    }

    private static boolean huntsOnEntry(int id) {
        return id == UNDEAD_ONE || id == ROWDY_GUARD;
    }

    /**
     * An UndeadOne or a Rowdy Guard on a chase its own scan started, which holds no walk off and whose Rowdy Guard
     * catches over two turns (U231); a chase a fight, a spell, a shot or a plugin set is upstream's.
     */
    private static boolean hunting(Npc n) {
        return n.huntTarget != null && n.huntTarget == n.target && n.state == State.AGGRO;
    }

    /**
     * The players within {@link #HUNT_RANGE} the NPC may hunt ({@link #canAggro}) at this turn, before anything moves in
     * it, the last turn's kept: a player the scan takes was not one at the NPC's turn before, whoever moved, a login, a
     * teleport or the end of the player's fight included (U231). A respawning NPC has none.
     */
    private void noteHuntRange(Npc n) {
        java.util.ArrayList<Player> before = n.huntNear;
        java.util.ArrayList<Player> now = n.huntNearBefore;
        if (before == null) {
            before = new java.util.ArrayList<>(2);
            now = new java.util.ArrayList<>(2);
        }
        now.clear();
        if (!n.respawning && !n.removed) {
            List<Player> seen = playersInView(n);
            for (int i = 0, size = seen.size(); i < size; i++) {
                Player p = seen.get(i);
                if (p.withinRange(n, HUNT_RANGE) && canAggro(n, p)) {
                    now.add(p);
                }
            }
        }
        n.huntNearBefore = before;
        n.huntNear = now;
    }

    /** The player in range at the NPC's turn before, by {@code Player.equals}, the username hash (Player.java:1032-1038). */
    private static boolean inHuntRangeBefore(Npc n, Player p) {
        for (Player q : n.huntNearBefore) {
            if (q.usernameHash == p.usernameHash) {
                return true;
            }
        }
        return false;
    }

    private static boolean blackKnightsFortress(Npc n) {
        return n.loc.startX() > 274 && n.loc.startX() < 283 && n.loc.startY() > 432 && n.loc.startY() < 441;
    }

    /**
     * {@code NpcBehavior.draynorManorSkeleton}: never. It tests the NPC's id for the skeleton's 40 as the
     * behaviour is built, when the id is still 0 (NpcBehavior.java:47-49, Npc.java:127-128).
     */
    private static boolean draynorManorSkeleton(Npc n) {
        return false;
    }

    /** {@code Point.wildernessLevel} (Point.java:372-381). */
    public static int wildernessLevel(int x, int y) {
        int wild = 2203 - (y + (1776 - (944 * (y / 944))));
        if (x + 2304 >= 2640) {
            wild = -50;
        }
        if (wild > 0) {
            return 1 + wild / 6;
        }
        return 0;
    }

    /** {@code Point.wildernessLevel() > 0} (Point.java:372-381). */
    public static boolean inWilderness(int x, int y) {
        int wild = 2203 - (y + (1776 - (944 * (y / 944))));
        if (x + 2304 >= 2640) {
            wild = -50;
        }
        return wild > 0;
    }

    /**
     * {@code CarriedItems.hasCatalogID(id, Optional.of(false))} (CarriedItems.java:50-65) for an item that cannot
     * be worn: an unnoted one in the inventory.
     */
    private static boolean carriesUnnoted(Player p, int id) {
        for (fastrsc.server.model.player.Item i : p.inventory) {
            if (i.id == id && !i.noted) {
                return true;
            }
        }
        return false;
    }

    /** {@code inArray(player.getAttribute("gnomeball_npc", -1), -1, 0)}: no gnome baller holds the player's ball. */
    private static boolean gnomeBallFree(Player p) {
        Object holder = p.attributes.getOrDefault("gnomeball_npc", -1);
        return holder instanceof Integer i && (i == -1 || i == 0);
    }

    /**
     * {@code RegionManager.getLocalPlayers(npc)}: the players in the NPC's visible regions within view range, in one list
     * that the next call fills again. No call comes while a walk of it is under way: each walk's tests are pure, the one
     * walk with side effects (the aggro scan's) returns straight after them, and nothing they reach runs the NPCs' turns,
     * which only the game server's tick does.
     */
    private List<Player> playersInView(Npc n) {
        inView.clear();
        fastrsc.server.view.ViewUpdater.addPlayersInView(world, n.x, n.y, inViewRegions, inView);
        return inView;
    }

    private final java.util.ArrayList<Player> inView = new java.util.ArrayList<>();
    private final int[] inViewRegions = new int[4];

    private Stream startStream(Npc n) {
        Stream s = n.roamStartStream;
        if (s == null || !s.current()) {
            s = world.streams.stream(Purpose.NPC_ROAM_START, n.index);
            n.roamStartStream = s;
        }
        return s;
    }

    private Stream roamStream(Npc n) {
        Stream s = n.roamStream;
        if (s == null || !s.current()) {
            s = world.streams.stream(Purpose.NPC_ROAM, n.index);
            n.roamStream = s;
        }
        return s;
    }

    /** {@code NpcBehavior.TACKLING_XP}: the agility experience of a push-away (NpcBehavior.java:30). */
    private static final int[] TACKLING_XP = {7, 10, 15, 20};

    /**
     * {@code NpcBehavior.handleTackle} (NpcBehavior.java:283-297): a target gone, busy, fighting or out of the box and
     * four sends the gnome back to roaming; else the tackle and the retreat.
     */
    private void handleTackle(Npc n) {
        Mob target = n.target;
        // A tackle called off returns, so the gnome takes its step this tick, a deliberate deviation (design §2, U150).
        if (target == null || n.respawning || n.removed || target.removed || target.inCombat() || target.busy) {
            setRoaming(n);
            return;
        } else if (target.x < n.loc.minX() - 4 || target.x > n.loc.maxX() + 4 || target.y < n.loc.minY() - 4
                || target.y > n.loc.maxY() + 4) {
            setRoaming(n);
            return;
        }
        if (n.target.isPlayer()) {
            attemptTackle(n, (Player) n.target);
            tackleRetreat(n);
        }
    }

    /**
     * {@code NpcBehavior.attemptTackle} (NpcBehavior.java:299-326): nothing while another gnome holds the player's ball or
     * it shoots at goal; else on (gnome-tackle, the gnome) a push-away, with agility experience, or the ball taken, the
     * player knocked down for a twentieth of its hits rounded up. The gnome's lines are "NPC Yell" events.
     */
    private void attemptTackle(Npc n, Player p) {
        if ((!gnomeBallFree(p) && n.id != holder(p)) || throwingAtGoal(p)) {
            return;
        }
        p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 0, "the gnome trys to tackle you"));
        Stream s = world.streams.stream("gnome-tackle", n.index);
        if (random(s, 0, 1) == 0) {
            quest(p, "You manage to push him away");
            npcYell(p, n, "grrrrr");
            experience.award(p, world.skills.index("Agility"), TACKLING_XP[random(s, 0, 3)], true, false);
        } else {
            if (!gnomeBallFree(p) || throwingAtGoal(p)) {
                return;
            }
            p.attributes.put("gnomeball_npc", n.id);
            // The tackle goes on whether or not the ball is still carried, as upstream (NpcBehavior.java:318).
            var _ = crowns.items().carriedRemove(p, GNOME_BALL, 1, false, true);
            quest(p, "he takes the ball...");
            quest(p, "and pushes you to the floor");
            combat.damage(p, (int) Math.ceil(p.level[fastrsc.server.login.SkillTable.HITS] * 0.05));
            // Functions.say outside a plugin: the line, with no pause (Functions.java:314-317, :160-166).
            p.chat = Mob.ChatLine.said("ouch", p);
            npcYell(p, n, "yeah");
        }
        n.lastTackleAttempt = world.gameTime();
    }

    /** {@code NpcBehavior.tackle_retreat} (NpcBehavior.java:368-377): the fight reset, a walk to a random tile of its box. */
    private void tackleRetreat(Npc n) {
        n.state = State.TACKLE_RETREAT;
        n.combatState = Mob.CombatState.RUNNING;
        n.target.combatState = Mob.CombatState.WAITING;
        combat.resetCombatEvent(n);
        Stream s = world.streams.stream("npc-retreat", n.index);
        int x = random(s, n.loc.minX(), n.loc.maxX());
        int y = random(s, n.loc.minY(), n.loc.maxY());
        pathing.walk(n, x, y, false);
    }

    private static int holder(Player p) {
        return (Integer) p.attributes.getOrDefault("gnomeball_npc", -1);
    }

    private static boolean throwingAtGoal(Player p) {
        return Boolean.TRUE.equals(p.attributes.get("throwing_ball_game"));
    }

    private static void quest(Player p, String text) {
        p.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 3, text));
    }

    /** {@code Functions.npcYell} (Functions.java:1858-1864): each line an "NPC Yell" event that sets the NPC's line to the player. */
    private void npcYell(Player p, Npc n, String line) {
        world.events.add(new fastrsc.server.event.WorldEvent("NPC Yell", 0, () -> n.chat = Mob.ChatLine.said(line, p)));
    }

    /** {@code NpcBehavior.checkCombatTimer} (NpcBehavior.java:449-451). */
    private boolean timerDone(long timer, int ticks) {
        return world.gameTime() - timer >= (long) world.gameTick * ticks;
    }

    /** {@code DataConversions.random(low, high)}: {@code low + nextInt(high - low + 1)} (DataConversions.java:505-507). */
    static int random(Stream s, int low, int high) {
        return low + s.nextInt(high - low + 1);
    }
}
