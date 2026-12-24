import fastrsc.server.action.Actions;
import fastrsc.server.action.Content;
import fastrsc.server.action.CoreTriggers;
import fastrsc.server.action.Movement;
import fastrsc.server.action.Triggers;
import fastrsc.server.action.WalkToAction;
import fastrsc.server.combat.Combat;
import fastrsc.server.event.GameEvent;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.Regions;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.npc.NpcAi;
import fastrsc.server.npc.Pathing;
import fastrsc.server.player.Crowns;
import fastrsc.server.player.Items;
import fastrsc.server.player.Walking;
import fastrsc.server.rng.Streams;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.spawn.NpcLoc;
import fastrsc.world.spawn.SceneryLoc;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.TreeMap;

/**
 * Runs an action script against the Java server's own classes, with players built directly and placed in a world of
 * the data root, and writes what happened, which tests/actions.rs holds the Rust port to line by line: the reach tests
 * over tiles, objects and boundaries, players' paths and steps, follows, walk-to actions, the region lists' orders, the
 * NPCs' scans of players and the triggers' dispatch.
 *
 * <p>A player's turn here is {@code PlayerTick.processTick}'s after the packets, written out, since that class needs a
 * whole server: the walk-to action, the player's events, the step and its tail.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/ActionVectors.java run <data root>
 * rust/server/tests/vectors/actions-reach.script > rust/server/tests/vectors/actions-reach.txt}; {@code fuzz <data root>
 * <kind> <seed> <ops>} writes a script, {@code kind} one of reach, walk, aggro, dispatch.
 */
public final class ActionVectors {
    static final long SEED = 20260112L;
    static final long CLOCK_ORIGIN = 1_750_000_000_000L;
    static final int PLAYERS = 8;
    static PrintStream out;
    static GameWorld world;
    static Walking walking;
    static Movement movement;
    static Actions actions;
    static NpcAi npcAi;
    static Combat combat;
    static CoreTriggers triggers;
    static Player[] players;
    static final java.util.Set<String> nativeBlocks = new java.util.HashSet<>();

    static ServerConfig config(Path dataRoot, String conf, Map<String, String> overrides) throws Exception {
        return ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(dataRoot.resolve(conf))
                .override(overrides), dataRoot, conf);
    }

    static void build(Path dataRoot, String[] a) throws Exception {
        Map<String, String> overrides = new TreeMap<>();
        for (int i = 3; i < a.length; i++) {
            overrides.put(a[i].substring(0, a[i].indexOf('=')), a[i].substring(a[i].indexOf('=') + 1));
        }
        ServerConfig config = config(dataRoot, a[1], overrides);
        world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(SEED), CLOCK_ORIGIN, config.game().gameTick());
        if (a[2].equals("1")) {
            world.populate();
        }
        walking = new Walking(world);
        movement = new Movement(world, walking, new Pathing(world));
        actions = new Actions(movement);
        players = new Player[PLAYERS];
        combat = new Combat(world, actions, new Combat.Gear() {
            public boolean equipped(Player p, int id) {
                return false;
            }

            public int[] points(Player p) {
                return new int[] {1, 1, 1};
            }

            public int weapon(Player p) {
                return -1;
            }
        }, i -> players[i], false);
        npcAi = new NpcAi(world);
        Items items = items();
        npcAi.wire(movement, combat, actions::resetAll, new Crowns(world, items));
        Map<String, Content.Native> natives = new LinkedHashMap<>();
        natives.put("fastrsc.vectors.Recorder", new Content.Native() {
            public boolean block(Triggers.Trigger trigger, Player player, Object... data) {
                boolean blocks = nativeBlocks.contains(trigger.name());
                out.println("native block " + trigger + " " + player.username + " " + data.length + " " + blocks);
                return blocks;
            }

            public void run(Triggers.Trigger trigger, Player player, Object... data) {
                out.println("native run " + trigger + " " + player.username + " " + data.length);
            }
        });
        nativeBlocks.clear();
        triggers = new CoreTriggers(world, combat, items, natives);
        // The plugin seam a step's cat growth goes to, set as the server sets it; the setter is its package's.
        var seam = Walking.class.getDeclaredMethod("triggers", Triggers.class);
        seam.setAccessible(true);
        seam.invoke(walking, triggers);
    }

    /** The items, whose constructor is its package's. */
    static Items items() throws Exception {
        var c = Items.class.getDeclaredConstructor(GameWorld.class, fastrsc.server.login.WorldEntry.class);
        c.setAccessible(true);
        return c.newInstance(world, new fastrsc.server.login.WorldEntry(world, new ViewUpdater(world)));
    }

    static int n(String s) {
        return Integer.parseInt(s);
    }

    static boolean b(String s) {
        return s.equals("1");
    }

    static Player p(String s) {
        return players[n(s)];
    }

    /** {@code p3} a player, {@code n12} the NPC at that index. */
    static Mob mob(String s) {
        return s.charAt(0) == 'p' ? players[n(s.substring(1))] : world.npcs[n(s.substring(1))];
    }

    static String name(Mob m) {
        if (m == null) {
            return "-";
        }
        return m instanceof Player q ? "p" + q.index : "n" + ((Npc) m).index;
    }

    static String thrown(RuntimeException e) {
        if (e instanceof fastrsc.server.Unreachable) {
            return e.getClass().getName() + ": " + e.getMessage();
        }
        return e.getClass().getName();
    }

    interface Answer {
        Object get();
    }

    static String tried(Answer a) {
        try {
            return String.valueOf(a.get());
        } catch (RuntimeException e) {
            return "threw " + thrown(e);
        }
    }

    static Player scratch(int x, int y) {
        Player s = new Player("scratch", 1, 18, 14);
        s.x = x;
        s.y = y;
        return s;
    }

    static void playerLine(Player q) {
        StringBuilder sb = new StringBuilder("p" + q.index + " at=" + q.x + "," + q.y + " sprite=" + q.sprite + " moved=" + q.hasMoved
                + " tele=" + q.teleporting + " spr=" + q.spriteChanged + " app=" + q.appearanceChanged + "/" + q.appearanceId + " set="
                + q.pathSet + " was=" + q.wasWalking + " clicked=" + q.lastTileClicked + " act=" + q.activity + " follow="
                + name(q.following) + "/" + (q.followEvent != null) + "/" + q.endFollowRadius + " wta=" + (q.walkToAction != null)
                + " inter=" + name(q.interactingNpc) + " q=");
        for (int[] s : q.walkQueue) {
            sb.append(s[0]).append(',').append(s[1]).append(';');
        }
        sb.append(" ev=");
        for (GameEvent e : world.events.playerEvents(q)) {
            sb.append(e.name()).append(';');
        }
        out.println(sb);
    }

    static void npcLine(Npc x) {
        out.println("n" + x.index + " id=" + x.id + " at=" + x.x + "," + x.y + " sprite=" + x.sprite + " state=" + x.state + " target="
                + name(x.target) + " hunt=" + name(x.huntTarget) + "/" + x.huntCaught + " exec=" + x.executedAggroScript + " path="
                + x.pathLen + " last=" + name(x.lastOpponent) + " inter=" + name(x.interactingPlayer));
    }

    static void tick() {
        for (Player q : players) {
            if (q == null) {
                continue;
            }
            try {
                actions.executeWalkToAction(q);
                world.events.runPlayer(q);
                Npc npc = q.interactingNpc;
                Npc.Interaction interaction = q.npcInteraction;
                var game = world.config.game();
                if (q.stepDue(world.gameTime(), game.wantCustomWalkSpeed(), game.walkingTick())) {
                    walking.step(q);
                }
                actions.afterStep(q, npc, interaction);
                if (q.appearanceChanged) {
                    q.appearanceId++;
                }
            } catch (RuntimeException e) {
                out.println("p" + q.index + " threw " + thrown(e));
            }
        }
        world.events.runNonPlayer();
        world.events.cleanup();
        for (Player q : players) {
            if (q != null) {
                playerLine(q);
                q.hasMoved = false;
                q.teleporting = false;
                q.spriteChanged = false;
                q.appearanceChanged = false;
            }
        }
        world.advanceTick();
    }

    static WorldObject object(String sx, String sy) {
        return world.sceneryChanges.at(n(sx), n(sy));
    }

    static void objectLines(WorldObject o) {
        if (o == null) {
            out.println("obj none");
            return;
        }
        int[] box;
        try {
            box = movement.reach.boundary(o);
        } catch (RuntimeException e) {
            out.println("obj " + o.id() + " threw " + thrown(e));
            return;
        }
        out.println("obj " + o.id() + " type=" + o.type() + " dir=" + o.direction() + " at=" + o.x() + "," + o.y() + " box=" + box[0] + ","
                + box[1] + "," + box[2] + "," + box[3]);
        if (box[2] - box[0] > 12 || box[3] - box[1] > 12) {
            return;
        }
        for (int y = box[1] - 2; y <= box[3] + 2; y++) {
            StringBuilder sb = new StringBuilder("  ");
            for (int x = box[0] - 2; x <= box[2] + 2; x++) {
                Player s = scratch(x, y);
                try {
                    int at = (movement.reach.atObject(s, o, false) ? 1 : 0) + (movement.reach.atObject(s, o, true) ? 2 : 0);
                    sb.append(at);
                } catch (RuntimeException e) {
                    sb.append('X');
                }
            }
            out.println(sb);
        }
    }

    static WalkToAction said(WalkToAction a) {
        return a;
    }

    static Object datum(String s) {
        String r = s.substring(1);
        return switch (s.charAt(0)) {
            case 'n' -> world.npcs[n(r)];
            case 'p' -> players[n(r)];
            case 'i' -> new Item(n(r), 1, false, false);
            case 'g' -> {
                String[] c = r.split(",");
                yield world.ground.at(n(c[0]), n(c[1])).get(0);
            }
            case 'o' -> {
                String[] c = r.split(",");
                yield world.sceneryChanges.at(n(c[0]), n(c[1]));
            }
            case '#' -> n(r);
            case 't' -> true;
            case 'f' -> false;
            case 's' -> r;
            case 'a' -> r.isEmpty() ? new String[0] : r.split(",");
            case 'S' -> Items.Source.valueOf(r);
            default -> throw new IllegalArgumentException(s);
        };
    }

    static void exec(Path dataRoot, String[] a) throws Exception {
        switch (a[0]) {
            case "world" -> build(dataRoot, a);
            case "player" -> {
                int k = n(a[1]);
                Player q = new Player("p" + k, 500 + k, 18, 14);
                q.index = k;
                q.x = n(a[2]);
                q.y = n(a[3]);
                q.membership.admitted();
                world.regions.moved(q);
                players[k] = q;
            }
            case "place" -> {
                Player q = p(a[1]);
                q.x = n(a[2]);
                q.y = n(a[3]);
                world.regions.moved(q);
            }
            case "group" -> p(a[1]).groupId = n(a[2]);
            case "cache" -> p(a[1]).cache.put(a[2], b(a[3]));
            case "cacheint" -> p(a[1]).cache.put(a[2], n(a[3]));
            case "attr" -> p(a[1]).attributes.put(a[2], b(a[3]));
            case "attrint" -> p(a[1]).attributes.put(a[2], n(a[3]));
            case "inv" -> {
                Player q = p(a[1]);
                q.inventory.add(q.inventory.size(), new Item(n(a[2]), 1, b(a[3]), false));
            }
            case "busy" -> mob(a[1]).busy = b(a[2]);
            case "level" -> {
                Player q = p(a[1]);
                q.maxLevel[n(a[2])] = n(a[3]);
                q.level[n(a[2])] = n(a[3]);
            }
            case "login" -> p(a[1]).lastLogin = world.gameTime() + Long.parseLong(a[2]);
            case "ctimer" -> mob(a[1]).combatTimer = world.gameTime() + Long.parseLong(a[2]);
            case "lastopp" -> mob(a[1]).lastOpponent = a[2].equals("-") ? null : mob(a[2]);
            case "quest" -> p(a[1]).quests.put(n(a[2]), n(a[3]));
            case "adj" -> out.println("adj " + tried(
                    () -> movement.reach.adjacentDistance(n(a[1]), n(a[2]), n(a[3]), n(a[4]), b(a[5]), b(a[6]))));
            case "path" -> out.println("path " + tried(() -> movement.reach.path(n(a[1]), n(a[2]), n(a[3]), n(a[4]))));
            case "step" -> out.println("step " + tried(() -> {
                int[] s = movement.reach.nextStep(n(a[1]), n(a[2]), scratch(n(a[3]), n(a[4])));
                return s == null ? "none" : s[0] + "," + s[1];
            }));
            case "reachm" -> out.println("reachm "
                    + tried(() -> movement.reach.canReach(scratch(n(a[1]), n(a[2])), scratch(n(a[3]), n(a[4])))));
            case "reachi" -> out.println("reachi " + tried(() -> movement.reach.canReach(scratch(n(a[1]), n(a[2])),
                    new GroundItem(10, 1, false, 0, 0, n(a[3]), n(a[4]), null))));
            case "mask" -> out.println("mask " + tried(() -> world.traversalMask(n(a[1]), n(a[2]))));
            case "obj" -> {
                List<SceneryLoc> booted = world.sceneryChanges.booted();
                SceneryLoc loc = booted.get(n(a[1]) % booted.size());
                objectLines(loc.type() == 0 ? world.sceneryChanges.sceneryAt(loc.x(), loc.y())
                        : world.sceneryChanges.boundaryAt(loc.x(), loc.y(), loc.direction()));
            }
            case "objat" -> objectLines(object(a[1], a[2]));
            case "reg" -> out.println("reg " + tried(() -> {
                world.sceneryChanges.register(new SceneryLoc(n(a[1]), n(a[2]), n(a[3]), n(a[4]), n(a[5])));
                return "ok";
            }));
            case "unreg" -> out.println("unreg " + tried(() -> {
                WorldObject o = object(a[1], a[2]);
                if (o == null) {
                    return "none";
                }
                world.sceneryChanges.unregister(o);
                return "ok";
            }));
            case "walk" -> {
                int[] dx = new int[a.length - 5];
                int[] dy = new int[a.length - 5];
                for (int i = 5; i < a.length; i++) {
                    String[] c = a[i].split(",");
                    dx[i - 5] = n(c[0]);
                    dy[i - 5] = n(c[1]);
                }
                out.println("walk " + tried(() -> {
                    walking.walkTo(p(a[1]), n(a[3]), n(a[4]), dx, dy, b(a[2]));
                    return "ok";
                }));
                playerLine(p(a[1]));
            }
            case "walkent" -> {
                out.println("walkent " + tried(() -> {
                    walking.walkToEntity(p(a[1]), n(a[2]), n(a[3]));
                    return "ok";
                }));
                playerLine(p(a[1]));
            }
            case "walks" -> {
                out.println("walks " + tried(() -> {
                    walking.walk(p(a[1]), n(a[2]), n(a[3]));
                    return "ok";
                }));
                playerLine(p(a[1]));
            }
            case "next" -> out.println("next " + tried(() -> {
                int[] s = movement.nextMovement(mob(a[1]));
                return s[0] + "," + s[1];
            }));
            case "follow" -> out.println("follow " + tried(() -> {
                actions.following.set(mob(a[1]), mob(a[2]), n(a[3]), b(a[4]), b(a[5]));
                return "ok";
            }));
            case "unfollow" -> out.println("unfollow " + tried(() -> {
                actions.following.reset(mob(a[1]));
                return "ok";
            }));
            case "wtam" -> {
                Player q = p(a[1]);
                q.walkToAction = new WalkToAction.ToMob(movement, q, mob(a[2]), n(a[3]), b(a[4]), WalkToAction.Type.valueOf(a[5])) {
                    @Override
                    protected void run() {
                        out.println("arrived " + q.username + " mob " + world.tick());
                    }
                };
            }
            case "wtao" -> {
                Player q = p(a[1]);
                WorldObject o = object(a[2], a[3]);
                if (o == null) {
                    out.println("wtao none");
                } else {
                    q.walkToAction = new WalkToAction.ToObject(movement, q, o) {
                        @Override
                        protected void run() {
                            out.println("arrived " + q.username + " object " + world.tick());
                        }
                    };
                }
            }
            case "wtap" -> {
                Player q = p(a[1]);
                q.walkToAction = new WalkToAction.ToPoint(q, n(a[2]), n(a[3]), n(a[4])) {
                    @Override
                    protected void run() {
                        out.println("arrived " + q.username + " point " + world.tick());
                    }
                };
            }
            case "catch" -> {
                // Pidless catching (GameStateUpdater.java:1400-1412).
                for (Player q : players) {
                    if (q == null) {
                        continue;
                    }
                    WalkToAction w = q.walkToAction;
                    out.println("catch " + q.username + " " + tried(() -> {
                        if (w != null && w.isPvPAttack() && w.shouldExecute()) {
                            w.execute();
                            return true;
                        }
                        return false;
                    }));
                }
            }
            case "resetall" -> out.println("resetall " + tried(() -> {
                actions.resetAll(p(a[1]), b(a[2]), b(a[3]));
                return "ok";
            }));
            case "interact" -> Actions.setInteractions(world.npcs[n(a[1])], p(a[2]), Npc.Interaction.valueOf(a[3]));
            case "tick" -> tick();
            case "state" -> playerLine(p(a[1]));
            case "region" -> {
                int r = Regions.regionOf(n(a[1]), n(a[2]));
                StringBuilder sb = new StringBuilder("region " + r + " players");
                for (Player q : world.regions.players(r)) {
                    sb.append(' ').append(q.index);
                }
                sb.append(" at ").append(name(world.regions.playerAt(n(a[1]), n(a[2]))));
                out.println(sb);
            }
            case "view" -> {
                StringBuilder sb = new StringBuilder("view");
                for (Player q : ViewUpdater.playersInView(world, n(a[1]), n(a[2]))) {
                    sb.append(' ').append(q.index);
                }
                out.println(sb);
            }
            case "npc" -> {
                int x = n(a[2]);
                int y = n(a[3]);
                int r = n(a[4]);
                Npc s = world.registerNpc(new NpcLoc(n(a[1]), x, y, x - r, x + r, y - r, y + r));
                out.println("npc " + s.index);
            }
            case "npcgone" -> world.unregisterNpc(world.npcs[n(a[1])]);
            case "clear" -> {
                for (int k = 0; k < PLAYERS; k++) {
                    if (players[k] != null) {
                        world.events.stopPlayer(players[k]);
                        world.regions.remove(players[k]);
                        players[k] = null;
                    }
                }
                world.events.cleanup();
                for (int i = world.npcCount - 1; i >= 0; i--) {
                    if (world.npcs[i] != null) {
                        world.unregisterNpc(world.npcs[i]);
                    }
                }
            }
            case "npcs" -> {
                npcAi.process();
                for (int i = 0; i < world.npcCount; i++) {
                    if (world.npcs[i] != null) {
                        npcLine(world.npcs[i]);
                        world.npcs[i].hasMoved = false;
                        world.npcs[i].spriteChanged = false;
                    }
                }
                world.advanceTick();
            }
            case "drop" -> world.dropItem(n(a[1]), 1, false, null, n(a[2]), n(a[3]), false, 100);
            case "native" -> {
                nativeBlocks.clear();
                for (int i = 1; i < a.length; i++) {
                    nativeBlocks.add(a[i]);
                }
            }
            case "trigger" -> {
                Object[] data = new Object[a.length - 3];
                for (int i = 3; i < a.length; i++) {
                    data[i - 3] = datum(a[i]);
                }
                out.println("trigger " + a[2] + " " + tried(() -> triggers.handle(Triggers.Trigger.valueOf(a[2]), p(a[1]), data)));
                playerLine(p(a[1]));
            }
            case "none" -> {
                Object[] data = new Object[a.length - 3];
                for (int i = 3; i < a.length; i++) {
                    data[i - 3] = datum(a[i]);
                }
                out.println("none " + a[2] + " " + Triggers.none(world).handle(Triggers.Trigger.valueOf(a[2]), p(a[1]), data));
            }
            case "stop" -> {
                world.events.stopPlayer(p(a[1]));
                world.events.cleanup();
            }
            case "run" -> {
                out.println("run " + tried(() -> {
                    world.events.runPlayer(p(a[1]));
                    return "ok";
                }));
                world.events.cleanup();
                playerLine(p(a[1]));
            }
            default -> throw new IllegalArgumentException(String.join(" ", a));
        }
    }

    // ---- the scripts

    static Random r;
    static final List<String> script = new ArrayList<>();

    /** Whether the script runs as it is written, for a generator that reads what it did. */
    static boolean live;
    static Path root;

    static void say(String line) {
        script.add(line);
        if (live) {
            try {
                exec(root, line.split(" "));
            } catch (Exception e) {
                throw new IllegalStateException(line, e);
            }
        }
    }

    /** Towns, a dungeon, the wilderness, the gnome ball field and the world's corners: x, y. */
    static final int[][] AREAS = {
        {122, 648}, {130, 505}, {313, 541}, {220, 632}, {582, 600}, {215, 3300}, {120, 330}, {730, 450}, {426, 3708}, {290, 1460},
        {60, 720}, {330, 2480}, {560, 1530}, {460, 760}, {100, 100},
    };

    static int around(int v, int spread) {
        return v + r.nextInt(spread * 2 + 1) - spread;
    }

    static void fuzzReach(int ops) {
        say("world uranium.conf 1");
        int objects = world == null ? 0 : world.sceneryChanges.booted().size();
        for (int i = 0; i < ops; i++) {
            int[] area = AREAS[r.nextInt(AREAS.length)];
            int x = around(area[0], 24);
            int y = around(area[1], 24);
            int kind = r.nextInt(100);
            if (kind < 30) {
                // Every direction from one tile, and a few tiles two off, under each pair of flags.
                for (int dy = -1; dy <= 1; dy++) {
                    for (int dx = -1; dx <= 1; dx++) {
                        say("adj " + x + " " + y + " " + (x + dx) + " " + (y + dy) + " " + r.nextInt(2) + " " + r.nextInt(2));
                    }
                }
                say("adj " + x + " " + y + " " + around(x, 2) + " " + around(y, 2) + " " + r.nextInt(2) + " " + r.nextInt(2));
            } else if (kind < 45) {
                say("path " + x + " " + y + " " + around(x, 7) + " " + around(y, 7));
            } else if (kind < 57) {
                say("step " + x + " " + y + " " + around(x, 5) + " " + around(y, 5));
                say("reachm " + x + " " + y + " " + around(x, 5) + " " + around(y, 5));
                say("reachi " + x + " " + y + " " + around(x, 5) + " " + around(y, 5));
            } else if (kind < 87) {
                say("obj " + r.nextInt(Math.max(1, objects)));
            } else if (kind < 95) {
                // A door, a diagonal wall or a scenery put down, read, and taken away.
                int type = r.nextInt(3) == 0 ? 0 : 1;
                int dir = type == 0 ? r.nextInt(8) : r.nextInt(4);
                int[] sceneries = {1, 2, 3, 5, 6, 19, 20, 22, 60, 64, 97, 137, 1190, 1200, 1225, 1227, 1228};
                int[] boundaries = {1, 2, 3, 8, 9, 11, 22, 23, 24};
                int id = type == 0 ? sceneries[r.nextInt(sceneries.length)] : boundaries[r.nextInt(boundaries.length)];
                say("reg " + id + " " + x + " " + y + " " + dir + " " + type);
                say("objat " + x + " " + y);
                for (int k = 0; k < 6; k++) {
                    int sx = around(x, 2);
                    int sy = around(y, 2);
                    say("adj " + sx + " " + sy + " " + around(sx, 1) + " " + around(sy, 1) + " " + r.nextInt(2) + " " + r.nextInt(2));
                    say("step " + sx + " " + sy + " " + around(sx, 3) + " " + around(sy, 3));
                }
                say("unreg " + x + " " + y);
            } else {
                // Off the world and at its edges.
                int[][] edges = {{0, 0}, {-1, 5}, {5, -1}, {943, 3775}, {944, 100}, {100, 3776}, {1007, 100}, {1008, 100}, {100000, 5},
                    {5, 100000}, {-100000, -100000}, {2147483647, 0}, {0, 2147483647}, {-2147483648, 0}};
                int[] e = edges[r.nextInt(edges.length)];
                long ex = (long) e[0] + r.nextInt(3) - 1;
                long ey = (long) e[1] + r.nextInt(3) - 1;
                int fx = (int) Math.max(Integer.MIN_VALUE, Math.min(Integer.MAX_VALUE, ex));
                int fy = (int) Math.max(Integer.MIN_VALUE, Math.min(Integer.MAX_VALUE, ey));
                int tx = fx == Integer.MAX_VALUE || fx == Integer.MIN_VALUE ? fx : fx + r.nextInt(3) - 1;
                int ty = fy == Integer.MAX_VALUE || fy == Integer.MIN_VALUE ? fy : fy + r.nextInt(3) - 1;
                say("mask " + fx + " " + fy);
                say("adj " + fx + " " + fy + " " + tx + " " + ty + " " + r.nextInt(2) + " " + r.nextInt(2));
                say("step " + fx + " " + fy + " " + tx + " " + ty);
            }
        }
    }

    static String target(int self) {
        if (r.nextInt(4) == 0 && world != null && world.npcCount > 0) {
            for (int tries = 0; tries < 20; tries++) {
                int i = r.nextInt(world.npcCount);
                if (world.npcs[i] != null) {
                    return "n" + i;
                }
            }
        }
        int k = r.nextInt(PLAYERS);
        return "p" + (k == self ? (k + 1) % PLAYERS : k);
    }

    static void fuzzWalk(int ops, String... settings) {
        say("world uranium.conf 1" + (settings.length == 0 ? "" : " " + String.join(" ", settings)));
        int[] area = AREAS[r.nextInt(5)];
        for (int k = 0; k < PLAYERS; k++) {
            say("player " + k + " " + around(area[0], 5) + " " + around(area[1], 5));
        }
        say("tick");
        for (int i = 0; i < ops; i++) {
            int k = r.nextInt(PLAYERS);
            int kind = r.nextInt(100);
            if (kind < 22) {
                // A client's path: the first step, then offsets from it.
                int fx = around(area[0], 9);
                int fy = around(area[1], 9);
                StringBuilder sb = new StringBuilder("walk " + k + " " + r.nextInt(2) + " " + fx + " " + fy);
                int ox = 0;
                int oy = 0;
                for (int w = r.nextInt(6); w > 0; w--) {
                    ox += r.nextInt(9) - 4;
                    oy += r.nextInt(9) - 4;
                    sb.append(' ').append(ox).append(',').append(oy);
                }
                say(sb.toString());
            } else if (kind < 24) {
                // Far steps, which fill the path and go on past it.
                int far = r.nextInt(3) == 0 ? 3000 : 90;
                say("walk " + k + " " + r.nextInt(2) + " " + around(area[0], far) + " " + around(area[1], far) + " "
                        + (r.nextInt(2 * far + 1) - far) + "," + (r.nextInt(2 * far + 1) - far));
            } else if (kind < 27) {
                say((r.nextBoolean() ? "walkent " : "walks ") + k + " " + around(area[0], 9) + " " + around(area[1], 9));
            } else if (kind < 62) {
                say("tick");
            } else if (kind < 70) {
                say("follow p" + k + " " + target(k) + " " + r.nextInt(3) + " " + r.nextInt(2) + " " + r.nextInt(2));
            } else if (kind < 73) {
                say("unfollow p" + k);
            } else if (kind < 79) {
                String[] types = {"OTHER", "ATTACK", "ATTACKMAGIC"};
                say("wtam " + k + " " + target(k) + " " + r.nextInt(4) + " " + r.nextInt(2) + " " + types[r.nextInt(3)]);
            } else if (kind < 82) {
                say("wtap " + k + " " + around(area[0], 6) + " " + around(area[1], 6) + " " + r.nextInt(3));
            } else if (kind < 85) {
                say("wtao " + k + " " + around(area[0], 9) + " " + around(area[1], 9));
            } else if (kind < 87) {
                say("catch");
            } else if (kind < 90) {
                say("resetall " + k + " " + r.nextInt(2) + " " + r.nextInt(2));
            } else if (kind < 92) {
                say("place " + k + " " + around(area[0], 7) + " " + around(area[1], 7));
            } else if (kind < 94) {
                say("region " + around(area[0], 7) + " " + around(area[1], 7));
                say("view " + around(area[0], 20) + " " + around(area[1], 20));
            } else if (kind < 95) {
                say("busy p" + k + " " + r.nextInt(2));
            } else if (kind < 97) {
                say("group " + k + " " + (r.nextBoolean() ? 10 : r.nextInt(11)));
                say("cache " + k + " invisible " + r.nextInt(2));
            } else if (kind < 98) {
                say("next p" + k);
            } else if (kind < 99) {
                say("inv " + k + " 1096 0");
            } else {
                say("attr " + k + " blink " + r.nextInt(2));
            }
        }
        say("tick");
        say("region " + area[0] + " " + area[1]);
    }

    /**
     * The NPCs' scans. No player stands within two tiles of an NPC, and an NPC that took a player has no second turn, so
     * a chase's step never comes within one: the fight it would start is combat's, which the Rust port has not built. The
     * NPCs with an aggro script are left out for the same reason.
     */
    static void fuzzAggro(int ops) {
        live = true;
        int[] aggressive = {21, 22, 23, 40, 46, 47, 53, 57, 61, 65, 67, 70, 74, 104, 135, 158, 190, 195, 199, 201, 202, 262, 270};
        int[] hunters = {542, 716};
        int[] plain = {1, 2, 3, 11, 95};
        int[] ballers = {595, 600, 608, 609, 610};
        int[][] spots = {{122, 648}, {130, 505}, {120, 330}, {80, 200}, {313, 541}, {730, 450}};
        for (int round = 0; round < ops; round++) {
            if (round % 25 == 0) {
                say("world uranium.conf 0 aggro_range=" + (round % 100 == 75 ? 4 : 3)
                        + (round % 50 == 25 ? " npc_aggro_dont_check_level=true" : ""));
            } else {
                say("clear");
            }
            int[] spot = spots[r.nextInt(spots.length)];
            int nx = around(spot[0], 3);
            int ny = around(spot[1], 3);
            int pick = r.nextInt(10);
            int id = pick < 5 ? aggressive[r.nextInt(aggressive.length)]
                    : pick < 7 ? hunters[r.nextInt(2)] : pick < 8 ? plain[r.nextInt(plain.length)] : ballers[r.nextInt(ballers.length)];
            say("npc " + id + " " + nx + " " + ny + " " + (2 + r.nextInt(5)));
            for (int k = 0; k < PLAYERS; k++) {
                int dx;
                int dy;
                do {
                    dx = r.nextInt(15) - 7;
                    dy = r.nextInt(15) - 7;
                } while (Math.max(Math.abs(dx), Math.abs(dy)) < 3);
                say("player " + k + " " + (nx + dx) + " " + (ny + dy));
                if (r.nextInt(4) == 0) {
                    say("level " + k + " " + r.nextInt(4) + " " + (1 + r.nextInt(99)));
                }
                if (r.nextInt(6) == 0) {
                    say("group " + k + " " + r.nextInt(11));
                    say("cache " + k + " " + (r.nextBoolean() ? "invisible" : "invulnerable") + " 1");
                }
                if (r.nextInt(6) == 0) {
                    say("ctimer p" + k + " " + -r.nextInt(1500));
                }
                if (r.nextInt(8) == 0) {
                    say("login " + k + " " + -r.nextInt(4000));
                }
                if (r.nextInt(8) == 0) {
                    say("inv " + k + " 981 " + r.nextInt(2));
                }
            }
            if (pick >= 8) {
                // A gnome baller tackles a player beside it who carries a ball no gnome holds; it attacks nobody.
                for (int c = 0; c < 3; c++) {
                    int k = r.nextInt(PLAYERS);
                    say("place " + k + " " + (nx + r.nextInt(5) - 2) + " " + (ny + r.nextInt(5) - 2));
                    if (r.nextInt(4) != 0) {
                        say("inv " + k + " 981 " + (r.nextInt(5) == 0 ? 1 : 0));
                    }
                    if (r.nextInt(3) == 0) {
                        int[] holders = {-1, 0, 608, 595};
                        say("attrint " + k + " gnomeball_npc " + holders[r.nextInt(holders.length)]);
                    }
                }
            }
            if (r.nextInt(5) == 0) {
                say("lastopp n0 p" + r.nextInt(PLAYERS));
                say("ctimer p" + r.nextInt(PLAYERS) + " " + (r.nextBoolean() ? -20000 : -100));
            }
            if (r.nextInt(12) == 0) {
                say("busy n0 1");
            }
            if (r.nextInt(8) == 0) {
                String[] kinds = {"NPC_TALK_TO", "NPC_USE_ITEM", "NPC_GNOMEBALL_OP", "NPC_OP"};
                int k = r.nextInt(PLAYERS);
                say("interact 0 " + k + " " + kinds[r.nextInt(kinds.length)]);
                if (r.nextBoolean()) {
                    say("place " + k + " " + nx + " " + ny);
                }
            }
            say("ctimer n0 -100000");
            say("npcs");
            // More turns after the players moved, while the NPC has taken nobody: the hunters take only who came into
            // range since.
            for (int turn = 0; turn < 3 && world.npcs[0].target == null && world.npcs[0].interactingPlayer == null; turn++) {
                Npc npc = world.npcs[0];
                for (int k = 0; k < PLAYERS; k++) {
                    if (r.nextInt(3) == 0 || Math.max(Math.abs(players[k].x - npc.x), Math.abs(players[k].y - npc.y)) < 4) {
                        int dx;
                        int dy;
                        do {
                            dx = r.nextInt(13) - 6;
                            dy = r.nextInt(13) - 6;
                        } while (Math.max(Math.abs(dx), Math.abs(dy)) < 4);
                        say("place " + k + " " + (npc.x + dx) + " " + (npc.y + dy));
                    }
                }
                say("npcs");
            }
        }
    }

    static void fuzzDispatch(int ops) {
        String[] kinds = new String[Triggers.Trigger.values().length];
        for (int i = 0; i < kinds.length; i++) {
            kinds[i] = Triggers.Trigger.values()[i].name();
        }
        int[] npcIds = {1, 2, 35, 37, 96, 139, 259, 358, 361, 364, 473, 595, 613, 663, 716, 761, 816, 25, 29, 196, 822};
        int[] itemIds = {10, 1263, 166, 22, 1094, 50, 135, 23, 27, 539, 1264, 319, 604, 1096, 48, 53, 981, 1553, 543, 1508, 180, 1022,
            1023, 1, 4};
        String[] confs = {"", " uses_pk_mode=true", " want_equipment_tab=true", " want_combat_odyssey=true", " a_bone_to_pick=true"};
        for (int round = 0; round < confs.length; round++) {
            say("world uranium.conf 0" + confs[round]);
            for (int k = 0; k < PLAYERS; k++) {
                say("player " + k + " " + (k == 5 ? 222 : k == 6 ? 60 : 120 + k) + " " + (k == 5 ? 109 : k == 6 ? 3620 : 648));
            }
            for (int i = 0; i < npcIds.length; i++) {
                say("npc " + npcIds[i] + " " + (100 + i) + " 600 2");
            }
            say("drop 23 351 491");
            say("drop 539 351 491");
            say("drop 10 352 491");
            say("drop 1264 426 3708");
            say("reg 1165 300 600 0 0");
            say("reg 1 302 600 0 0");
            say("inv 1 1096 0");
            say("inv 2 180 0");
            say("cache 3 tutorial 1");
            say("cacheint 4 combat_odyssey 1");
            say("quest 7 43 -1");
            for (int i = 0; i < ops; i++) {
                int k = r.nextInt(PLAYERS);
                String kind = kinds[r.nextInt(kinds.length)];
                String npc = "n" + r.nextInt(npcIds.length);
                String item = "i" + itemIds[r.nextInt(itemIds.length)];
                String other = "p" + (r.nextInt(3) == 0 ? 5 : (k + 1) % PLAYERS);
                String[] grounds = {"g351,491", "g352,491", "g426,3708"};
                String ground = grounds[r.nextInt(grounds.length)];
                String object = r.nextBoolean() ? "o300,600" : "o302,600";
                String data = switch (kind) {
                    case "TALK_NPC", "ATTACK_NPC", "KILL_NPC", "ESCAPE_NPC", "PLAYER_RANGE_NPC", "SPELL_NPC" -> npc;
                    case "OP_NPC" -> npc + " spickpocket";
                    case "OP_LOC" -> object + " sopen";
                    case "OP_BOUND" -> object + " #1";
                    case "USE_LOC", "USE_BOUND" -> object + " " + item;
                    case "USE_NPC" -> npc + " " + item;
                    case "USE_PLAYER" -> other + " " + item;
                    case "TAKE_OBJ" -> ground;
                    case "ATTACK_PLAYER", "PLAYER_RANGE_PLAYER" -> other;
                    case "COMMAND" -> "shelp a" + (r.nextBoolean() ? "" : "one,two");
                    case "WEAR_OBJ" -> "#" + r.nextInt(30) + " #-1 " + item + " SINVENTORY";
                    case "REMOVE_OBJ" -> "#" + r.nextInt(30) + " #" + r.nextInt(12) + " " + item + " S" + (r.nextBoolean() ? "INVENTORY" : "BANK");
                    case "OP_INV" -> "#" + r.nextInt(30) + " " + item + " ssleep";
                    case "DROP_OBJ" -> "#" + r.nextInt(30) + " " + item + " " + (r.nextBoolean() ? "t" : "f");
                    case "SPELL_INV" -> "#" + r.nextInt(30) + " #" + itemIds[r.nextInt(itemIds.length)] + " s"
                            + (r.nextBoolean() ? "ENCHANT_LVL5_AMULET" : "LOW_LEVEL_ALCHEMY");
                    case "SPELL_PLAYER" -> other + " sFIRE_BLAST";
                    case "SPELL_LOC" -> object + " #3";
                    case "USE_OBJ" -> ground + " " + item;
                    case "USE_INV" -> "#" + r.nextInt(30) + " " + item + " i" + itemIds[r.nextInt(itemIds.length)];
                    default -> "";
                };
                if (r.nextInt(6) == 0) {
                    StringBuilder sb = new StringBuilder("native");
                    for (int c = r.nextInt(4); c > 0; c--) {
                        sb.append(' ').append(kinds[r.nextInt(kinds.length)]);
                    }
                    say(sb.toString());
                }
                if (r.nextInt(10) == 0) {
                    say(("none " + k + " " + kind + " " + data).trim());
                }
                say(("trigger " + k + " " + kind + " " + data).trim());
                // Only an event that needs neither the items nor combat is run; the rest are taken out.
                boolean runs = switch (kind) {
                    case "ESCAPE_NPC", "TIMED_EVENT", "CAT_GROWTH", "WINE_FERMENT", "PLAYER_RANGE_NPC", "PLAYER_RANGE_PLAYER", "SPELL_NPC",
                            "KILL_NPC", "USE_OBJ", "SPELL_INV", "SPELL_PLAYER", "SPELL_LOC", "USE_PLAYER" -> true;
                    default -> false;
                };
                if (runs && r.nextBoolean()) {
                    say("run " + k);
                }
                say("stop " + k);
            }
        }
    }

    static void fuzz(Path dataRoot, String kind, long seed, int ops) throws Exception {
        r = new Random(seed);
        root = dataRoot;
        PrintStream real = out;
        out = new PrintStream(java.io.OutputStream.nullOutputStream());
        switch (kind) {
            case "reach" -> {
                build(dataRoot, new String[] {"world", "uranium.conf", "1"});
                fuzzReach(ops);
            }
            case "walk" -> {
                build(dataRoot, new String[] {"world", "uranium.conf", "1"});
                fuzzWalk(ops);
                fuzzWalk(ops, "player_blocking=1");
                fuzzWalk(ops, "player_blocking=2");
                fuzzWalk(ops / 2, "npc_blocking=1");
                fuzzWalk(ops / 2, "npc_blocking=3", "player_blocking=2");
                fuzzWalk(ops / 2, "npc_blocking=4", "player_blocking=1");
                fuzzWalk(ops / 2, "npc_blocking=0");
            }
            case "aggro" -> fuzzAggro(ops);
            case "dispatch" -> fuzzDispatch(ops);
            default -> throw new IllegalArgumentException(kind);
        }
        out = real;
        for (String line : script) {
            out.println(line);
        }
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        // The world's log, each line without its "[name] tick n: ".
        System.setErr(new PrintStream(new java.io.OutputStream() {
            private final java.io.ByteArrayOutputStream line = new java.io.ByteArrayOutputStream();

            @Override
            public void write(int b) {
                if (b != '\n') {
                    line.write(b);
                    return;
                }
                String text = line.toString(StandardCharsets.UTF_8);
                line.reset();
                int at = text.indexOf("] tick ");
                out.println("log " + (at < 0 ? text : text.substring(text.indexOf(": ", at) + 2)));
            }
        }, true, StandardCharsets.UTF_8));
        Path dataRoot = Path.of(args[1]);
        if (args[0].equals("fuzz")) {
            fuzz(dataRoot, args[2], Long.parseLong(args[3]), Integer.parseInt(args[4]));
        } else {
            for (String line : Files.readAllLines(Path.of(args[2]))) {
                out.println("> " + line);
                exec(dataRoot, line.split(" "));
            }
        }
        out.flush();
        System.exit(0);
    }
}
