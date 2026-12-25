import fastrsc.content.api.ServerConfiguration;
import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.content.DropTable;
import fastrsc.content.api.event.DelayedEvent;
import fastrsc.content.api.event.SingleEvent;
import fastrsc.content.api.event.rsc.DuplicationStrategy;
import fastrsc.content.api.event.rsc.GameTickEvent;
import fastrsc.content.api.external.EntityHandler;
import fastrsc.content.api.external.GameObjectLoc;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.entity.player.ScriptContext;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.plugins.Functions;
import fastrsc.content.api.plugins.RuneScript;
import fastrsc.content.api.util.rng.Rng;
import fastrsc.content.api.util.rng.Scope;
import fastrsc.content.api.util.rng.Streams;
import fastrsc.content.api.util.rsc.DataConversions;
import fastrsc.content.api.util.rsc.Formulae;
import fastrsc.content.api.util.rsc.MathUtil;
import fastrsc.content.runtime.ContentModule;
import fastrsc.content.runtime.Detached;
import fastrsc.content.runtime.Registry;
import fastrsc.content.runtime.Script;
import fastrsc.server.action.Actions;
import fastrsc.server.action.Content;
import fastrsc.server.action.Movement;
import fastrsc.server.combat.Combat;
import fastrsc.server.event.GameEvent;
import fastrsc.server.model.GameWorld;
import fastrsc.server.npc.Pathing;
import fastrsc.server.player.Items;
import fastrsc.server.player.Walking;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.PrintStream;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

/**
 * Calls the content facade's members outside its model, each in a plugin task of a world built directly from the
 * data root, and writes the call, its answer or the class it threw, the packets its players were sent, the players,
 * NPCs and events it changed and the streams it drew on. tests/functions.rs reads the calls back out of the file, makes
 * them through the Rust facade and holds it to the rest line by line.
 *
 * <p>A call's line is {@code > member} and its arguments, tab-separated: an int, {@code true}, {@code -} for null,
 * {@code pN} a player, {@code nN} the NPC at an index, {@code s:} a string, {@code a:} an int array, {@code d:} a
 * double's bits, {@code l:} a long, {@code i:} an item, {@code pt:} a point, {@code o:} the scenery on a tile,
 * {@code loc:} a scenery location. A class the Rust facade has no name for is written as its nearest superclass.
 *
 * <p>From the checkout, on JDK 27, with the server's jar built ({@code :server:jar}):
 * {@code java -XX:-OmitStackTraceInFastThrow --add-exports java.base/jdk.internal.vm=ALL-UNNAMED -cp
 * server/build/libs/fastrsc-server.jar rust/content-api/tests/vectors/FunctionVectors.java <data root> <conf>
 * [key=value...] > rust/content-api/tests/vectors/functions-<name>.txt}, the settings after the conf laid over it.
 * The four files: {@code functions-default.txt} of {@code default.conf}, {@code functions-rsccabbage.txt} of
 * {@code rsccabbage.conf}, {@code functions-uranium.txt} of {@code uranium.conf}, and {@code functions-retro.txt} of
 * {@code default.conf influence_instead_qp=true old_skill_defs=true}.
 */
public final class FunctionVectors {
    static final long SEED = 20260112L;
    static final long CLOCK_ORIGIN = 1_750_000_000_000L;
    static final int PLAYERS = 3;
    static final Set<String> NAMED = Set.of("java.lang.NullPointerException", "java.lang.ArithmeticException",
            "java.lang.ClassCastException", "java.lang.IllegalArgumentException", "java.lang.NumberFormatException",
            "java.lang.IllegalStateException", "java.lang.IndexOutOfBoundsException", "java.lang.ArrayIndexOutOfBoundsException",
            "java.lang.StringIndexOutOfBoundsException", "java.lang.NegativeArraySizeException", "java.util.NoSuchElementException",
            "java.lang.UnsupportedOperationException", "java.lang.RuntimeException", "fastrsc.server.Unreachable");
    static PrintStream out;
    static GameWorld world;
    static World W;
    static ServerConfiguration cfg;
    static EntityHandler defs;
    static fastrsc.server.model.player.Player[] engine = new fastrsc.server.model.player.Player[PLAYERS];
    static Player[] p = new Player[PLAYERS];
    static Script S;
    static Path root;
    static int owner;
    static String answer;
    static final Map<String, String> written = new HashMap<>();

    interface Answer {
        Object get();
    }

    interface Act {
        void run();
    }

    static Answer of(Act a) {
        return () -> {
            a.run();
            return "ok";
        };
    }

    static void build(Path dataRoot, String[] args) throws Exception {
        root = dataRoot;
        String conf = args[1];
        Map<String, String> overrides = new TreeMap<>();
        for (int i = 2; i < args.length; i++) {
            overrides.put(args[i].substring(0, args[i].indexOf('=')), args[i].substring(args[i].indexOf('=') + 1));
        }
        ConfSettings raw = ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(dataRoot.resolve(conf)).override(overrides);
        ServerConfig config = ConfigParser.parse(raw, dataRoot, conf);
        world = new GameWorld(config, WorldImage.build(dataRoot, config), fastrsc.server.rng.Streams.seeded(SEED), CLOCK_ORIGIN,
                config.game().gameTick());
        Walking walking = new Walking(world);
        Movement movement = new Movement(world, walking, new Pathing(world));
        Actions actions = new Actions(movement);
        fastrsc.server.login.WorldEntry entry = new fastrsc.server.login.WorldEntry(world, new ViewUpdater(world));
        fastrsc.server.Settings settings = fastrsc.server.Settings.read(ConfSettings.empty(), config.game().gameTick(), true);
        // The engine as the server wires it: its items, its combat and a player's death with them.
        fastrsc.server.player.Packets packets = new fastrsc.server.player.Packets(world, settings, entry, walking, actions,
                i -> i >= 0 && i < PLAYERS ? engine[i] : null, q -> true, q -> {});
        Combat combat = (Combat) field(packets, "combat");
        Items items = (Items) field(packets, "items");
        fastrsc.server.npc.NpcAi npcAi = new fastrsc.server.npc.NpcAi(world);
        npcAi.wire(movement, combat, actions::resetAll, world.crowns);
        world.resetCombat = combat::resetCombatEvent;
        world.npcRetreat = npcAi::retreat;
        world.onlinePlayer = hash -> {
            for (fastrsc.server.model.player.Player q : engine) {
                if (q != null && q.usernameHash == hash) {
                    return q;
                }
            }
            return null;
        };
        world.firstOnlineByIndex = hash -> world.onlinePlayer.apply(hash);
        world.saveMaxSkill = (q, skill, level) -> {};
        world.globalChatEligible = q -> {};
        // A player's death is the engine's; no call kills an NPC.
        fastrsc.server.player.Death death = new fastrsc.server.player.Death(world, items, entry, combat, actions, () -> {
            List<fastrsc.server.model.player.Player> all = new ArrayList<>();
            for (fastrsc.server.model.player.Player q : engine) {
                if (q != null) {
                    all.add(q);
                }
            }
            return all;
        });
        combat.deaths = (killed, killer) -> {
            if (killed instanceof fastrsc.server.model.player.Player q) {
                death.killedBy(q, killer);
            } else {
                throw new IllegalStateException("an NPC's death, which no call makes");
            }
        };
        Content.Engine e = new Content.Engine(world, settings, items, combat, actions, entry, i -> engine[i], () -> {
            List<fastrsc.server.model.player.Player> all = new ArrayList<>();
            for (fastrsc.server.model.player.Player q : engine) {
                if (q != null) {
                    all.add(q);
                }
            }
            return all;
        }, List.of(), Map.of(), dataRoot, packets.shops(), packets.spells(), packets.clans(), packets.globalChat(), packets.chat());
        Registry registry = (Registry) new ContentModule().triggers(e);
        W = registry.world();
        cfg = W.getServer().getConfig();
        defs = W.getServer().getEntityHandler();
        for (int k = 0; k < PLAYERS; k++) {
            fastrsc.server.model.player.Player q = new fastrsc.server.model.player.Player("p" + k, 500 + k,
                    fastrsc.server.login.SkillTable.of(world.config).count(), world.image.definitions().prayers().size());
            q.index = k;
            q.x = 120 + k;
            q.y = 650;
            q.membership.admitted();
            q.loggedIn = true;
            // A custom client's login: its limits in the packet's record and in the profile made of it.
            q.clientLimits = new fastrsc.server.login.LoginRequest.ClientLimits(5000, 5000, 5000, 5000, 13, 50, 18, 100, 100, 100, 5000,
                    10, 10, 100, 100, 100, 60, 40, 1, 20, 500, "", false);
            q.profile = fastrsc.server.protocol.ClientProfile.of(10010,
                    new fastrsc.server.protocol.ClientProfile.LoginLimits(5000, 5000, 5000, 5000, 5000, 100, false), false);
            java.util.Arrays.fill(q.level, 1);
            java.util.Arrays.fill(q.maxLevel, 1);
            q.level[3] = 10;
            q.maxLevel[3] = 10;
            q.xp[3] = 4616;
            // The restoration alone: its event is not added.
            var restore = fastrsc.server.player.PlayerStatRestore.class.getDeclaredConstructor(GameWorld.class,
                    fastrsc.server.model.player.Player.class, fastrsc.server.login.SkillTable.class);
            restore.setAccessible(true);
            q.statRestore = restore.newInstance(world, q, fastrsc.server.login.SkillTable.of(world.config));
            world.regions.moved(q);
            engine[k] = q;
            p[k] = W.player(q);
        }
    }

    static Object field(Object o, String name) throws Exception {
        Field f = o.getClass().getDeclaredField(name);
        f.setAccessible(true);
        return f.get(o);
    }

    static String ints(int[] a) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < a.length; i++) {
            sb.append(i == 0 ? "" : ",").append(a[i]);
        }
        return sb.toString();
    }

    static String name(Throwable e) {
        Class<?> c = e.getClass();
        while (!NAMED.contains(c.getName()) && c.getSuperclass() != null) {
            c = c.getSuperclass();
        }
        return c.getName();
    }

    static String show(Object o) {
        return switch (o) {
            case null -> "null";
            case String s -> "s:" + s;
            case Double d -> "d:" + Long.toHexString(Double.doubleToLongBits(d));
            case int[] a -> "a:" + ints(a);
            case String[] a -> "[" + String.join(";", a) + "]";
            case Npc n -> "n" + n.getIndex() + ":" + n.getID();
            case Player q -> q.getUsername();
            case Point at -> "pt:" + at.getX() + "," + at.getY();
            case Item i -> "i:" + i.getCatalogId() + "," + i.getAmount() + "," + i.getNoted();
            case List<?> l -> {
                StringBuilder sb = new StringBuilder("[");
                for (Object x : l) {
                    sb.append(show(x)).append(';');
                }
                yield sb.append(']').toString();
            }
            case Skill s -> "skill:" + s.id() + ":" + s.name();
            default -> String.valueOf(o);
        };
    }

    static String token(Object o) {
        return switch (o) {
            case null -> "-";
            case String s -> "s:" + s;
            case Double d -> "d:" + Long.toHexString(Double.doubleToLongBits(d));
            case Long l -> "l:" + l;
            case int[] a -> "a:" + ints(a);
            case String[] a -> "s:" + String.join("\ts:", a);
            case Npc n -> "n" + n.getIndex();
            case Player q -> q.getUsername();
            case Point at -> "pt:" + at.getX() + "," + at.getY();
            case Item i -> "i:" + i.getCatalogId() + "," + i.getAmount() + "," + i.getNoted();
            case GameObject g -> g.getType() == 1 ? "b:" + g.getX() + "," + g.getY() + "," + g.getDirection() : "o:" + g.getX() + "," + g.getY();
            case GameObjectLoc l -> "loc:" + l.getId() + "," + l.getX() + "," + l.getY() + "," + l.getDirection() + "," + l.getType();
            default -> String.valueOf(o);
        };
    }

    static void worldTick() {
        for (fastrsc.server.model.player.Player q : engine) {
            world.events.runPlayer(q);
        }
        world.events.runNonPlayer();
        world.events.cleanup();
        world.advanceTick();
    }

    /** One call in a plugin task of the owner's, run to its end over as many ticks as it waits. */
    static void call(String member, Answer a, Object... args) {
        StringBuilder line = new StringBuilder("> " + member);
        for (Object arg : args) {
            line.append('\t').append(token(arg));
        }
        out.println(line);
        Player who = p[owner];
        answer = "unfinished";
        Script s = new Script("Vectors.onCall", world.streams.stream("plugin:vectors", who.getUsernameHash()),
                new ScriptContext(W, who, ScriptContext.EntityType.NONE), new Object[] {who}, script -> {
            S = script;
            try {
                answer = "= " + show(a.get());
            } catch (RuntimeException e) {
                answer = "! " + name(e);
            }
        });
        int waited = 0;
        while (!s.tick() && waited < 64) {
            worldTick();
            waited++;
        }
        out.println(answer + (waited > 0 ? " after " + waited : ""));
        dump();
    }

    static void changed(String who, String line) {
        if (!line.equals(written.put(who, line))) {
            out.println(line);
        }
    }

    static void dump() {
        for (fastrsc.server.model.player.Player q : engine) {
            StringBuilder sb = new StringBuilder(q.username + " at=" + q.x + "," + q.y + " lv=" + ints(q.level) + " max=" + ints(q.maxLevel)
                    + " xp=");
            for (int i = 0; i < q.xp.length; i++) {
                sb.append(i == 0 ? "" : ",").append(q.xp[i]);
            }
            sb.append(" fat=" + q.fatigue + " busy=" + q.busy + " qp=" + q.questPoints + " quests=");
            for (var stage : q.quests.entrySet()) {
                sb.append(stage.getKey()).append('=').append(stage.getValue()).append(';');
            }
            sb.append(" cache=");
            for (var entry : q.cache.entrySet()) {
                sb.append(entry.getKey()).append('=').append(entry.getValue()).append(';');
            }
            sb.append(" inv=");
            for (fastrsc.server.model.player.Item i : q.inventory) {
                sb.append(i.id).append('x').append(i.amount).append(i.noted ? "n" : "").append(';');
            }
            changed(q.username, sb.toString());
            byte[] sent = q.out.take();
            if (sent.length != 0) {
                out.println("out " + q.username + " " + java.util.HexFormat.of().formatHex(sent));
            }
        }
        for (int i = 0; i < world.npcCount; i++) {
            fastrsc.server.model.Npc x = world.npcs[i];
            if (x != null) {
                changed("n" + i, "n" + i + " id=" + x.id + " at=" + x.x + "," + x.y + " lv=" + ints(x.level) + " removed=" + x.removed
                        + " resp=" + x.respawning + " should=" + x.shouldRespawn + " busy=" + x.busy);
            } else {
                changed("n" + i, "n" + i + " none");
            }
        }
        StringBuilder sb = new StringBuilder("events");
        for (GameEvent e : world.events.tracked()) {
            sb.append(' ').append(eventName(e).replace(' ', '_')).append(':').append(e.ticksBeforeRun()).append(e.running() ? "" : "!");
        }
        changed("events", sb.toString());
        for (int[] t : TILES) {
            fastrsc.server.model.WorldObject o = world.sceneryChanges.sceneryAt(t[0], t[1]);
            String at = "o" + t[0] + "," + t[1];
            changed(at, o == null ? at + " none" : at + " id=" + o.loc.id() + " dir=" + o.loc.direction() + " perm=" + o.permId);
        }
        for (fastrsc.server.rng.Streams.Row r : world.streams.drawn(true)) {
            out.println("rng " + r.purpose() + " " + r.owner() + " " + r.counter());
        }
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(new java.io.FileOutputStream(java.io.FileDescriptor.out), false, StandardCharsets.UTF_8);
        build(Path.of(args[0]), args);
        out.println("world " + String.join(" ", java.util.Arrays.copyOfRange(args, 1, args.length)));
        dump();
        pure();
        config();
        definitions();
        draws();
        players();
        npcs();
        scenery();
        worldMembers();
        events();
        skilling();
        parts();
        doors();
        pauses();
        classes();
        states();
        crossings();
        library();
        languages();
        extras();
        seams();
        facade5();
        accounts();
        out.flush();
    }

    /**
     * The server's seams content reaches: the calendar in the host's zone and locale (a zone set here is the
     * {@code zone.set} call's, which the Rust run gives the world by its id), and the members of the packet filter,
     * the view updater and the SQL lane, which a world built here has none of.
     */
    static void seams() {
        java.util.Locale.setDefault(java.util.Locale.US);
        long[] instants = {0L, -1L, CLOCK_ORIGIN, 1_750_032_000_000L, 1_750_031_999_999L, -12_219_292_800_000L, -12_219_292_800_001L,
                -12_220_156_800_000L, -62_135_596_800_000L, -62_135_596_800_001L, -62_198_755_200_000L, -62_167_219_200_000L,
                253_402_300_799_999L, 253_402_300_800_000L, Long.MAX_VALUE, Long.MIN_VALUE, 951_782_400_000L, 4_107_542_400_000L};
        for (String zone : new String[] {"GMT", "GMT+05:30", "GMT-12:00", "GMT+14:00"}) {
            call("zone.set", of(() -> java.util.TimeZone.setDefault(java.util.TimeZone.getTimeZone(zone))), zone);
            call("World.today", () -> {
                java.time.LocalDate d = W.today();
                return d.getYear() + "-" + d.getMonthValue() + "-" + d.getDayOfMonth();
            });
            for (long l : instants) {
                call("DataConversions.dateFormat", () -> DataConversions.dateFormat(l), l);
            }
        }
        call("zone.set", of(() -> java.util.TimeZone.setDefault(java.util.TimeZone.getTimeZone("GMT"))), "GMT");
        var server = W.getServer();
        // The boot's nanoTime differs each run: the call is held to reading the world's own.
        call("Server.getServerStartedTime", () -> server.getServerStartedTime() == world.startedNanos);
        call("Server.clearAllIpBans", () -> server.clearAllIpBans());
        call("Server.clearAllIpMutes", () -> server.clearAllIpMutes());
        call("Server.recalculateLoggedInCounts", () -> server.recalculateLoggedInCounts());
        call("Server.getPlayersCount", () -> server.getPlayersCount("10.0.0.1"), "10.0.0.1");
        call("Server.submitSql", () -> server.submitSql(() -> {}) == null);
        call("GameStateUpdater.updatePlayerAppearances", of(() -> server.getGameUpdater().updatePlayerAppearances(p[owner])));
        call("GameStateUpdater.updateNpcAppearances", of(() -> server.getGameUpdater().updateNpcAppearances(p[owner])));
        call("RSCPacketFilter.getIpBans", () -> server.getPacketFilter().getIpBans().size());
        call("RSCPacketFilter.getConnectionCount", () -> server.getPacketFilter().getConnectionCount("10.0.0.1"), "10.0.0.1");
        call("RSCPacketFilter.ipBanHost", of(() -> server.getPacketFilter().ipBanHost("10.0.0.1", 5L, "vectors")), "10.0.0.1", 5L, "vectors");
        call("IPlayerService.savePlayerCache", of(() -> {
            try {
                server.getPlayerService().savePlayerCache(p[owner]);
            } catch (fastrsc.content.api.database.GameDatabaseException e) {
                throw new IllegalStateException(e);
            }
        }));
        // The bank PINs' members up to where one would wait for the player's answer, which no call here gives.
        Player q = p[owner];
        call("seams.npc", () -> Functions.addnpc(W, 95, 121, 651));
        fastrsc.server.model.Npc bx = world.npcs[world.npcCount - 1];
        Npc banker = bx == null ? null : W.npc(bx);
        if (banker != null) {
            call("Functions.validatebankpin", () -> Functions.validatebankpin(S, q, banker), q, banker);
            call("Functions.removebankpin", () -> Functions.removebankpin(S, q, banker), q, banker);
            call("Functions.changebankpin", () -> Functions.changebankpin(S, q, banker), q, banker);
            call("Functions.bankpinoptout", () -> Functions.bankpinoptout(S, q, banker, false), q, banker, false);
            call("seams.pin", of(() -> q.getCache().store("bank_pin", "vectors")));
            call("Functions.setbankpin", () -> Functions.setbankpin(S, q, banker), q, banker);
            call("Functions.bankpinoptout", () -> Functions.bankpinoptout(S, q, banker, true), q, banker, true);
            call("seams.unpin", of(() -> q.getCache().remove("bank_pin")));
        }
    }

    static final Map<String, GameTickEvent> made = new HashMap<>();
    static final Map<GameTickEvent, String> keys = new java.util.IdentityHashMap<>();

    /** A content event by its superclass and descriptor, which is what the Rust facade names it by. */
    static String eventName(GameEvent e) {
        if (e instanceof fastrsc.content.api.event.rsc.ImmediateEvent t) {
            return "ImmediateEvent:" + t.getDescriptor();
        }
        if (e instanceof fastrsc.content.api.event.RestartableDelayedEvent t) {
            return "RestartableDelayedEvent:" + t.getDescriptor();
        }
        if (e instanceof SingleEvent t) {
            return "SingleEvent:" + t.getDescriptor();
        }
        if (e instanceof DelayedEvent t) {
            return "DelayedEvent:" + t.getDescriptor();
        }
        return e.name();
    }

    static fastrsc.content.api.event.rsc.handler.GameEventHandler handler() {
        return W.getServer().getGameEventHandler();
    }

    /** What an event's run does, by its program; its line is written as it fires. */
    static void act(String key, Player owner, String program, Act stop, Act unrun) {
        String line = "fire " + key + " owner=" + (owner == null ? "-" : owner.getUsername());
        switch (program) {
            case "draw" -> line += " draw=" + DataConversions.random(Detached.NO_SCRIPT, 1, 1000);
            case "detached" -> line += " draw=" + Detached.random(1, 1000);
            case "throw" -> {
                out.println(line);
                throw new IllegalStateException(key);
            }
            case "stop" -> stop.run();
            case "unrun" -> unrun.run();
            case "add" -> line += " added=" + handler().add(single(key + "+", owner, 0, "nested", DuplicationStrategy.ALLOW_MULTIPLE, "draw"));
            default -> {
            }
        }
        out.println(line);
    }

    static GameTickEvent single(String key, Player owner, int delay, String descriptor, DuplicationStrategy s, String program) {
        GameTickEvent e = s == null ? new SingleEvent(W, owner, delay, descriptor) {
            @Override
            public void action() {
                act(key, getOwner(), program, this::stop, this::stop);
            }
        } : new SingleEvent(W, owner, delay, descriptor, s) {
            @Override
            public void action() {
                act(key, getOwner(), program, this::stop, this::stop);
            }
        };
        made.put(key, e);
        keys.put(e, key);
        return e;
    }

    static GameTickEvent delayed(String key, Player owner, long delay, String descriptor, DuplicationStrategy s, String program) {
        GameTickEvent e = s == null ? new DelayedEvent(W, owner, delay, descriptor) {
            @Override
            public void run() {
                act(key, getOwner(), program, this::stop, () -> running = false);
            }
        } : new DelayedEvent(W, owner, delay, descriptor, s) {
            @Override
            public void run() {
                act(key, getOwner(), program, this::stop, () -> running = false);
            }
        };
        made.put(key, e);
        keys.put(e, key);
        return e;
    }

    static GameTickEvent immediate(String key, String descriptor, String program) {
        GameTickEvent e = new fastrsc.content.api.event.rsc.ImmediateEvent(W, descriptor) {
            @Override
            public void action() {
                act(key, null, program, this::stop, this::stop);
            }
        };
        made.put(key, e);
        keys.put(e, key);
        return e;
    }

    static GameTickEvent restartable(String key, Player owner, int delay, String descriptor, String program) {
        GameTickEvent e = new fastrsc.content.api.event.RestartableDelayedEvent(W, owner, delay, descriptor) {
            @Override
            public void run() {
                act(key, getOwner(), program, this::stop, this::stop);
            }

            @Override
            public void reset() {
                out.println("fire " + key + " reset");
            }
        };
        made.put(key, e);
        keys.put(e, key);
        return e;
    }

    /**
     * An event of one of two anonymous classes with one superclass: the store tells events apart by their class alone
     * (GameEvent.java:71), so two classes under one descriptor are two kinds and one class under two descriptors one.
     */
    static GameTickEvent classed(String key, Player owner, String cls, String descriptor, DuplicationStrategy s) {
        GameTickEvent e = cls.equals("a") ? new DelayedEvent(W, owner, 1280, descriptor, s) {
            @Override
            public void run() {
                act(key, getOwner(), "log", this::stop, this::stop);
            }
        } : new DelayedEvent(W, owner, 1280, descriptor, s) {
            @Override
            public void run() {
                act(key, getOwner(), "log", this::stop, this::stop);
            }
        };
        made.put(key, e);
        keys.put(e, key);
        return e;
    }

    static void classes() {
        int k = 0;
        for (DuplicationStrategy s : DuplicationStrategy.values()) {
            String[][] rows = {{"a", "0", "same"}, {"b", "0", "same"}, {"a", "0", "other"}, {"b", "1", "other"}, {"a", "1", "same"},
                    {"b", "1", "same"}, {"a", "2", "third"}};
            int first = k;
            for (String[] row : rows) {
                String key = "c" + k++;
                Player o = p[Integer.parseInt(row[1])];
                call("Event.classed", () -> handler().add(classed(key, o, row[0], row[2], s)), key, o, row[0], row[2], s.name());
            }
            ticks(3);
            for (int i = first; i < k; i++) {
                int at = i;
                call("Event.stop", of(() -> made.get("c" + at).stop()), "c" + i);
            }
            ticks(2);
        }
    }

    /**
     * A state event by its program: {@code state=action} parts, comma separated, each state writing its line and then
     * doing its action: {@code nextN} names the next state after N ticks, {@code null} ends the event, {@code throw}
     * throws, {@code stop} stops the event and names the next state at once.
     */
    static GameTickEvent stateEvent(String key, Player owner, int delay, String program) {
        GameTickEvent e = new fastrsc.content.api.event.rsc.GameStateEvent(W, owner, delay, "states") {
            @Override
            public void init() {
                for (String part : program.split(",")) {
                    int state = Integer.parseInt(part.substring(0, part.indexOf('=')));
                    String action = part.substring(part.indexOf('=') + 1);
                    addState(state, () -> {
                        out.println("fire " + key + " state=" + state);
                        if (action.startsWith("next")) {
                            return invokeNextState(Integer.parseInt(action.substring(4)));
                        }
                        if (action.equals("throw")) {
                            throw new IllegalStateException(key);
                        }
                        if (action.equals("stop")) {
                            stop();
                            return invokeNextState(0);
                        }
                        return null;
                    });
                }
            }
        };
        made.put(key, e);
        keys.put(e, key);
        return e;
    }

    static void states() {
        String[] programs = {"0=next2,1=next0,2=next1,3=null", "0=next0,1=next0,2=null", "0=null", "0=next1", "0=next1,1=throw,2=null",
                "0=next3,1=stop,2=next1,3=null", "-4=null,0=next1,1=next1,2=null", "1=null", "0=next-1,1=next1,2=null", "0=throw"};
        int k = 0;
        for (String program : programs) {
            for (int delay : new int[] {0, 2}) {
                String key = "g" + k++;
                Player o = p[k % PLAYERS];
                call("Event.state", () -> handler().add(stateEvent(key, o, delay, program)), key, o, delay, program);
            }
            ticks(9);
        }
        // One stopped from outside between its states, and one taken out of the store.
        call("Event.state", () -> handler().add(stateEvent("gs", p[0], 1, "0=next3,1=next3,2=null")), "gs", p[0], 1, "0=next3,1=next3,2=null");
        call("Event.state", () -> handler().add(stateEvent("gr", p[1], 1, "0=next3,1=next3,2=null")), "gr", p[1], 1, "0=next3,1=next3,2=null");
        ticks(2);
        call("Event.stop", of(() -> made.get("gs").stop()), "gs");
        call("Handler.remove", of(() -> handler().remove(made.get("gr"))), "gr");
        ticks(5);
        for (String program : new String[] {"log", "throw"}) {
            String key = "u" + program;
            call("Handler.submit", of(() -> handler().submit(() -> {
                out.println("fire " + key);
                if (program.equals("throw")) {
                    throw new IllegalStateException(key);
                }
            }, "submitted")), key, program);
        }
        ticks(3);
    }

    static void crossings() {
        var all = fastrsc.content.api.content.ResumableCrossings.Crossing.values();
        Point[] places = {Point.location(680, 3445), Point.location(688, 3451), Point.location(681, 3445), Point.location(0, 0), null};
        for (int who = 0; who < PLAYERS; who++) {
            Player q = p[who];
            for (var c : all) {
                for (int step : new int[] {-1, 0, 1, 4, 12, 13}) {
                    call("Crossings.reached", of(() -> fastrsc.content.api.content.ResumableCrossings.reached(q, c, step)), q, c.name(), step);
                }
                for (Point place : places) {
                    call("Crossings.reachedAt", of(() -> fastrsc.content.api.content.ResumableCrossings.reached(q, c, 2, place)), q, c.name(), 2,
                            place);
                }
                call("Crossings.crossed", of(() -> fastrsc.content.api.content.ResumableCrossings.crossed(q)), q);
            }
        }
        call("Crossings.reached", of(() -> fastrsc.content.api.content.ResumableCrossings.reached(null, all[0], 1)), null, all[0].name(), 1);
        call("Crossings.crossed", of(() -> fastrsc.content.api.content.ResumableCrossings.crossed(null)), (Object) null);
        String[] records = {"", ":", "lava_to_kbd", "lava_to_kbd:", "lava_to_kbd:1", "lava_to_kbd:4", "lava_to_kbd:5", "lava_to_kbd:0",
                "lava_to_kbd:-1", "lava_to_kbd:+2", "lava_to_kbd: 2", "lava_to_kbd:2:", "lava_to_kbd:2:680,3445", "lava_to_kbd:x", "LAVA_TO_KBD:1",
                "nothing:1", "shilo_raft:12", "shilo_raft:13", "glider_to_karamja:1", "glider_to_karamja:2", "wilderness_ledge:5:",
                "underground_pass_grill_trap:1", "underground_pass_grill_trap:1:680,3445", "underground_pass_grill_trap:4:688,3451",
                "underground_pass_grill_trap:5:688,3451", "underground_pass_grill_trap:2:681,3445", "underground_pass_grill_trap:2:680",
                "underground_pass_grill_trap:2:680,3445,1", "underground_pass_grill_trap:2:+680,3445", "underground_pass_grill_trap:2:680,x",
                "underground_pass_grill_trap:2:680,3445:", "underground_pass_swinging_passage:3", "bervirius_handholds_fall:3:680,3445",
                "lava_to_dungeon:2147483648", "lava_to_dungeon:00003"};
        for (String record : records) {
            call("Crossings.parse", () -> {
                var saved = fastrsc.content.api.content.ResumableCrossings.parse(record);
                return saved == null ? "none" : saved.crossing().name() + " " + saved.step() + " " + show(saved.place());
            }, record);
        }
    }

    /** Every key of every bundle, and one of none, in each language a player can have. */
    static void languages() {
        java.util.TreeSet<String> keys = new java.util.TreeSet<>();
        try (var files = java.nio.file.Files.list(root.resolve("conf").resolve("server").resolve("languages"))) {
            for (Path file : files.sorted().toList()) {
                java.util.Properties read = new java.util.Properties();
                try (var in = java.nio.file.Files.newBufferedReader(file)) {
                    read.load(in);
                }
                keys.addAll(read.stringPropertyNames());
            }
        } catch (java.io.IOException e) {
            throw new java.io.UncheckedIOException(e);
        }
        keys.add("NoSuchMessageKey");
        fastrsc.server.model.player.Player e = engine[owner];
        Player q = p[owner];
        String[][] speakers = {{"1", "None"}, {"0", "None"}, {"0", "en_UK_male"}, {"1", "en_UK_female"}, {"1", "en_UK_female_no_misgender"},
                {"1", "en_UK_gender_neutral"}, {"1", "en_UK_male_proper"}};
        for (String[] speaker : speakers) {
            boolean male = speaker[0].equals("1");
            for (String key : keys) {
                call("Player.getText", () -> {
                    boolean wasMale = e.male;
                    String was = e.preferredLanguage;
                    e.male = male;
                    e.preferredLanguage = speaker[1];
                    try {
                        return q.getText(key);
                    } finally {
                        e.male = wasMale;
                        e.preferredLanguage = was;
                    }
                }, male, speaker[1], key);
                call("Functions.mez", of(() -> {
                    boolean wasMale = e.male;
                    String was = e.preferredLanguage;
                    e.male = male;
                    e.preferredLanguage = speaker[1];
                    try {
                        Functions.mez(S, key, "null", key);
                    } finally {
                        e.male = wasMale;
                        e.preferredLanguage = was;
                    }
                }), male, speaker[1], key);
            }
        }
    }

    /** A combat odyssey tier as one line: its master, its rewards, its tasks and their counts. */
    static String tier(fastrsc.content.api.content.minigame.combatodyssey.Tier t) {
        if (t == null) {
            return "null";
        }
        StringBuilder sb = new StringBuilder("master=" + t.getTierMasterId() + " total=" + t.getTotalTasks() + " rewards=");
        for (var r : t.getRewards()) {
            sb.append(r.getLeft()).append(',').append(r.getRight()).append('|');
        }
        sb.append(" counts=").append(String.join(";", t.getTasksAndCounts())).append(" tasks=");
        for (var task : t.getTasks()) {
            sb.append(task.getTaskId()).append('|').append(task.getDescription()).append('|').append(ints(task.getNpcIds())).append('|')
                    .append(task.getKills()).append('|').append(String.join("/", task.getMonsterInfoDialog())).append(';');
        }
        for (int id : new int[] {-1, 0, 1, t.getTotalTasks() - 1, t.getTotalTasks()}) {
            var task = t.getTask(id);
            sb.append(" task").append(id).append('=').append(task == null ? "null" : task.getDescription());
        }
        return sb.toString();
    }

    /** Library members content calls, the client's limits, the capes' and crowns' gates, the combat odyssey. */
    static void extras() {
        for (int c : new int[] {'a', 'Z', '0', ' ', '_', '~', '@', 0xe9, 0xc9, 0xdf, 0x3a3, 0x3c2, 0x130, 0xb5, 0x1c5, 0x2160, 0x3042, 0xff21}) {
            call("Character.isLetter", () -> Character.isLetter((char) c), c);
            call("Character.toLowerCase", () -> (int) Character.toLowerCase((char) c), c);
        }
        call("Integer.MAX_VALUE", () -> Integer.MAX_VALUE);
        call("Integer.MIN_VALUE", () -> Integer.MIN_VALUE);
        for (int a : INTS) {
            call("Integer.toUnsignedString", () -> Integer.toUnsignedString(a), a);
        }
        String[] strings = {"", "a", "A", "hello world", " lead", "two  spaces", "\u00e9lan vital", "\u00dfstra\u00dfe", "x@red@y",
                "MiXeD cAsE", "123 abc", "a.b-c_d e"};
        for (String s : strings) {
            call("StringUtils.capitalize", () -> org.apache.commons.lang.StringUtils.capitalize(s), s);
            call("WordUtils.capitalize", () -> org.apache.commons.lang.WordUtils.capitalize(s), s);
            for (int[] r : new int[][] {{'a', 'o'}, {' ', '_'}, {'_', ' '}, {'z', 'a'}}) {
                call("StringUtils.replaceChars", () -> org.apache.commons.lang.StringUtils.replaceChars(s, (char) r[0], (char) r[1]), s, r[0], r[1]);
            }
        }
        for (int k = 0; k < PLAYERS; k++) {
            Player q = p[k];
            call("ClientLimitations.maxDialogueOptions", () -> q.getClientLimitations().maxDialogueOptions, q);
        }
        int[] capes = {ItemId.ATTACK_CAPE.id(), ItemId.THIEVING_CAPE.id(), ItemId.STRENGTH_CAPE.id(), ItemId.MINING_CAPE.id(),
                ItemId.FIREMAKING_CAPE.id(), ItemId.PRAYER_CAPE.id(), ItemId.COOKING_CAPE.id(), ItemId.CROWN_OF_DEW.id(),
                ItemId.CROWN_OF_THE_OCCULT.id(), ItemId.BRONZE_AXE.id()};
        for (int id : capes) {
            Player q = p[owner];
            call("SkillCapes.shouldActivate", () -> fastrsc.content.api.content.SkillCapes.shouldActivate(q, ItemId.getById(id)), q, id);
            call("SkillCapes.shouldActivateInt", () -> fastrsc.content.api.content.SkillCapes.shouldActivateInt(q, ItemId.getById(id)), q, id);
            for (boolean parameter : new boolean[] {true, false}) {
                call("SkillCapes.shouldActivate", () -> fastrsc.content.api.content.SkillCapes.shouldActivate(q, ItemId.getById(id), parameter),
                        q, id, parameter);
            }
            call("EnchantedCrowns.shouldActivate", () -> fastrsc.content.api.content.EnchantedCrowns.shouldActivate(q, ItemId.getById(id)), q, id);
        }
        for (String word : new String[] {"darn", "Heck", "x y"}) {
            call("MessageFilter.badwordsContains", () -> fastrsc.content.api.util.MessageFilter.badwordsContains(word), word);
            call("MessageFilter.addBadWord", () -> fastrsc.content.api.util.MessageFilter.addBadWord(word), word);
            call("MessageFilter.addBadWord", () -> fastrsc.content.api.util.MessageFilter.addBadWord(word), word);
            call("MessageFilter.badwordsContains", () -> fastrsc.content.api.util.MessageFilter.badwordsContains(word), word);
            call("MessageFilter.goodwordsContains", () -> fastrsc.content.api.util.MessageFilter.goodwordsContains(word), word);
            call("MessageFilter.addGoodWord", () -> fastrsc.content.api.util.MessageFilter.addGoodWord(word), word);
            call("MessageFilter.goodwordsContains", () -> fastrsc.content.api.util.MessageFilter.goodwordsContains(word), word);
            call("MessageFilter.alertwordsContains", () -> fastrsc.content.api.util.MessageFilter.alertwordsContains(word), word);
            call("MessageFilter.addAlertWord", () -> fastrsc.content.api.util.MessageFilter.addAlertWord(word), word);
            call("MessageFilter.alertwordsContains", () -> fastrsc.content.api.util.MessageFilter.alertwordsContains(word), word);
        }
        for (String message : new String[] {"", "hello", "darn it", "DARN it", "d a r n", "what the heck", "x y z", "darnheck"}) {
            Player q = p[owner];
            call("MessageFilter.filter", () -> fastrsc.content.api.util.MessageFilter.filter(q, message, "Global"), q, message, "Global");
        }
        call("MessageFilter.filter", () -> fastrsc.content.api.util.MessageFilter.filter(null, "darn", "Global"), null, "darn", "Global");
        for (String word : new String[] {"darn", "nothing"}) {
            call("MessageFilter.removeBadWord", () -> fastrsc.content.api.util.MessageFilter.removeBadWord(word), word);
            call("MessageFilter.removeGoodWord", () -> fastrsc.content.api.util.MessageFilter.removeGoodWord(word), word);
            call("MessageFilter.removeAlertWord", () -> fastrsc.content.api.util.MessageFilter.removeAlertWord(word), word);
            call("MessageFilter.badwordsContains", () -> fastrsc.content.api.util.MessageFilter.badwordsContains(word), word);
        }
        call("MessageFilter.loadGoodAndBadWordsFromDisk", () -> {
            var counts = fastrsc.content.api.util.MessageFilter.loadGoodAndBadWordsFromDisk();
            return counts.getLeft() + "," + counts.getMiddle() + "," + counts.getRight();
        });
        call("MessageFilter.badwordsContains", () -> fastrsc.content.api.util.MessageFilter.badwordsContains("Heck"), "Heck");
        int[][] halves = {{}, {1}, {1, 2, 3}, {-1, Integer.MAX_VALUE}};
        for (int[] a : halves) {
            for (int[] b : halves) {
                call("Functions.concat", () -> Functions.concat(a, b), a, b);
            }
        }
        call("CollisionFlag.FULL_BLOCK", () -> fastrsc.content.api.util.rsc.CollisionFlag.FULL_BLOCK);
        call("CollisionFlag.WEST_BLOCKED", () -> fastrsc.content.api.util.rsc.CollisionFlag.WEST_BLOCKED);
        call("CollisionFlag.SOUTH_BLOCKED", () -> fastrsc.content.api.util.rsc.CollisionFlag.SOUTH_BLOCKED);
        call("CollisionFlag.NORTH_BLOCKED", () -> fastrsc.content.api.util.rsc.CollisionFlag.NORTH_BLOCKED);
        call("CollisionFlag.EAST_BLOCKED", () -> fastrsc.content.api.util.rsc.CollisionFlag.EAST_BLOCKED);
        {
            Player q = p[owner];
            call("Cache.set", of(() -> q.getCache().set("vec_int", 7)), q, "vec_int", 7);
            call("Cache.store", of(() -> q.getCache().store("vec_bool", true)), q, "vec_bool", true);
            call("Cache.store", of(() -> q.getCache().store("vec_long", 1L << 40)), q, "vec_long", 1L << 40);
            call("Cache.store", of(() -> q.getCache().store("vec_str", "text")), q, "vec_str", "text");
            for (String key : new String[] {"vec_int", "vec_bool", "vec_long", "vec_str", "vec_none"}) {
                call("Cache.getCacheMap", () -> String.valueOf(q.getCache().getCacheMap().get(key)), q, key);
            }
            call("Cache.getCacheMap", () -> String.join(",", q.getCache().getCacheMap().keySet()), q);
        }
        var odyssey = W.getCombatOdyssey();
        for (int t = -1; t <= 7; t++) {
            int tier = t;
            call("CombatOdysseyData.getTier", () -> tier(odyssey.getTier(tier)), tier);
        }
    }

    static void library() {
        for (java.util.concurrent.TimeUnit unit : java.util.concurrent.TimeUnit.values()) {
            for (long d : new long[] {0, 1, -1, 999, 1000, -1000, 1500000, 1000000000L, Long.MAX_VALUE / 1000, Long.MAX_VALUE / 1000 + 1,
                    106751991167L, 106751991168L, -106751991168L, Long.MAX_VALUE, Long.MIN_VALUE}) {
                call("TimeUnit.toMillis", () -> unit.toMillis(d), unit.name(), d);
            }
        }
        for (String text : new String[] {"ა ბ გ", "ǆ ǉ ǌ ǳ", "Ǆ Ǉ Ǌ Ǳ", "ǅ ǈ ǋ ǲ", "ჽ ჾ ჿ ჻", "Ა Ბ", "ᾀ ᾈ ῳ ῼ", "ß ŉ ǰ", "i̇ İ ı", "ａ Ａ", "σ ς Σ"}) {
            call("StringUtil.convertToTitleCase", () -> fastrsc.content.api.util.rsc.StringUtil.convertToTitleCase(text), text);
        }
        for (String[] line : new String[][] {{"p0", "hello"}, {"Nobody Here", ""}}) {
            call("World.addEntryToSnapshots", of(() -> W.addEntryToSnapshots(new fastrsc.content.api.model.snapshot.Chatlog(line[0], line[1]))),
                    line[0], line[1]);
        }
        var database = W.getServer().getDatabase();
        Object[][] characters = {{9001L, "Index One", 10, 5000L, Long.MIN_VALUE}, {9002L, "index_two", 10, Long.MIN_VALUE, -1L},
                {9003L, "Index%Three", 1, 0L, 77L}, {9004L, "IndexXTwo", 10, Long.MIN_VALUE, Long.MIN_VALUE}};
        for (Object[] c : characters) {
            long id = (Long) c[0];
            long first = (Long) c[3];
            long second = (Long) c[4];
            call("index.put", of(() -> world.staffIndex.put(new fastrsc.server.persist.StaffIndex.Entry(id, (String) c[1], (Integer) c[2], 0,
                    null, null, 0, 3, first == Long.MIN_VALUE ? null : first, second == Long.MIN_VALUE ? null : second))), id, c[1], c[2], first,
                    second);
        }
        for (int id : new int[] {9001, 9002, 9003, 9004, 9005, 0, -1}) {
            for (int type : new int[] {0, 1, 2, -1}) {
                call("GameDatabase.queryCheckPlayerMute", () -> database.queryCheckPlayerMute(id, type), id, type);
                call("GameDatabase.checkPlayerMute", () -> database.checkPlayerMute(id, type), id, type);
            }
        }
        for (String name : new String[] {"Index One", "index one", "INDEX ONE", "index_two", "indexXtwo", "index%three", "Index%", "Index____",
                "index", "", "p0", "index\\_two"}) {
            call("GameDatabase.playerIdFromUsername", () -> database.playerIdFromUsername(name), name);
        }
        for (String names : new String[] {"", "Index One", "INDEX ONE,index_two,Index%Three,indexxtwo,nobody", "index_two,index_two", "Index%",
                "indexXtwo,Index One"}) {
            for (int type : new int[] {0, 1}) {
                call("GameDatabase.queryCheckPlayerMutesByUsernames", () -> {
                    java.util.List<String> list = names.isEmpty() ? java.util.List.of() : java.util.List.of(names.split(","));
                    return new java.util.TreeMap<>(database.queryCheckPlayerMutesByUsernames(list, type)).toString();
                }, names, type);
            }
        }
        call("Server.getDiscordService", () -> W.getServer().getDiscordService() == null);
        for (int[] v : new int[][] {{1, 3}, {0, 0}, {1, -2}}) {
            call("config.staffSet", () -> {
                cfg.MAX_PLAYERS_PER_IP = v[1];
                cfg.SERVER_SIDED_WORD_SPACE_FILTERING = v[0] == 1;
                cfg.SHOW_TUTORIAL_SKIP_OPTION = v[0] == 0;
                return cfg.MAX_PLAYERS_PER_IP + " " + cfg.SERVER_SIDED_WORD_SPACE_FILTERING + " " + cfg.SHOW_TUTORIAL_SKIP_OPTION;
            }, v[0], v[1]);
        }
        for (int[] a : new int[][] {{}, {5}, {3, 1, 2}, {7, 7, -1, 0, 7, 3}, {Integer.MAX_VALUE, Integer.MIN_VALUE, 0, -1, 1}, {1, 2, 3, 4, 5, 6, 7, 8}}) {
            call("Arrays.sort", () -> {
                int[] copy = a.clone();
                java.util.Arrays.sort(copy);
                StringBuilder sb = new StringBuilder(ints(copy));
                for (int key : new int[] {-2, 0, 3, 7, 8, Integer.MAX_VALUE}) {
                    sb.append(' ').append(java.util.Arrays.binarySearch(copy, key));
                }
                return sb.toString();
            }, a);
        }
        call("Collections.singletonMap", () -> {
            Map<String, Integer> one = java.util.Collections.singletonMap("key", 7);
            Map<String, Integer> view = java.util.Collections.unmodifiableMap(one);
            return one.get("key") + " " + one.get("other") + " " + one.size() + " " + view.get("key") + " " + view.size();
        });
        for (String name : new String[] {"p0", "p1", "nobody", "", "P 0", "big_bob"}) {
            call("Elsewhere.online", () -> fastrsc.content.api.util.Elsewhere.online(p[0], name), p[0], name);
        }
        call("Elsewhere.online", () -> fastrsc.content.api.util.Elsewhere.online(p[0], null), p[0], null);
        for (int k = 0; k < PLAYERS; k++) {
            Player q = p[k];
            call("World.getFishingTrawler", () -> W.getFishingTrawler(q) == null, q);
        }
        call("World.getFishingTrawler", () -> W.getFishingTrawler((Player) null) == null, (Object) null);
        for (int tier : new int[] {-1, 0, 1, 50}) {
            call("World.getCombatOdyssey", () -> W.getCombatOdyssey().getTier(tier) == null, tier);
        }
        call("Logger.generic", of(() -> W.getServer().getGameLogger().addQuery(
                new fastrsc.content.api.database.impl.mysql.queries.logging.GenericLog(W, p[1], "a line"))), p[1], "a line");
        call("Logger.generic", of(() -> W.getServer().getGameLogger().addQuery(
                new fastrsc.content.api.database.impl.mysql.queries.logging.GenericLog(W, null, "of the world"))), null, "of the world");
        for (String sender : new String[] {"p2", "nobody"}) {
            call("Logger.chat", of(() -> W.getServer().getGameLogger().addQuery(
                    new fastrsc.content.api.database.impl.mysql.queries.logging.ChatLog(W, sender, "(Global) hello"))), sender, "(Global) hello");
        }
        call("Server.restart", () -> W.getServer().restart(-5), -5);
        ticks(2);
        call("Server.shutdown", () -> W.getServer().shutdown(30), 30);
        ticks(2);
        call("Server.shutdown", () -> W.getServer().shutdown(10), 10);
        call("Server.restart", () -> W.getServer().restart(10), 10);
        call("Server.closeProcess", () -> W.getServer().closeProcess(10, "Closing: % %soon"), 10, "Closing: % %soon");
        ticks(3);
    }

    static void addSingle(String key, Player owner, int delay, String descriptor, DuplicationStrategy s, String program) {
        call("Event.single", () -> handler().add(single(key, owner, delay, descriptor, s, program)), key, owner, delay, descriptor,
                s == null ? "-" : s.name(), program);
    }

    static void addDelayed(String key, Player owner, long delay, String descriptor, DuplicationStrategy s, String program) {
        call("Event.delayed", () -> handler().add(delayed(key, owner, delay, descriptor, s, program)), key, owner, delay, descriptor,
                s == null ? "-" : s.name(), program);
    }

    static void ticks(int n) {
        for (int i = 0; i < n; i++) {
            call("tick", of(FunctionVectors::worldTick));
        }
    }

    static void eventReads(String key) {
        DelayedEvent e = (DelayedEvent) made.get(key);
        call("Event.running", () -> e.running(), key);
        call("Event.shouldRemove", () -> e.shouldRemove(), key);
        call("Event.getOwner", () -> e.getOwner(), key);
    }

    static void events() {
        int k = 0;
        for (int delay : new int[] {-640, -1, 0, 1, 639, 640, 641, 1280, 1921, 3000}) {
            Player o = k % 3 == 0 ? null : p[k % 3];
            addSingle("s" + k++, o, delay, "delay", null, "log");
        }
        ticks(7);
        for (long delay : new long[] {-1, 0, 1, 640, 641, 1300}) {
            Player o = k % 3 == 0 ? null : p[k % 3];
            addDelayed("d" + k++, o, delay, "repeat", null, "log");
        }
        ticks(5);
        for (int i = 10; i < 16; i++) {
            eventReads("d" + i);
            int at = i;
            call("Event.stop", of(() -> made.get("d" + at).stop()), "d" + i);
            eventReads("d" + i);
        }
        ticks(2);
        // The order among events added in one tick: players' in the player pass, the others in insertion order.
        addSingle("o0", null, 0, "order", null, "log");
        addSingle("o1", p[2], 0, "order", null, "log");
        addDelayed("o2", null, 0, "order", null, "stop");
        addSingle("o3", p[0], 0, "order", null, "draw");
        addSingle("o4", null, 640, "order", null, "draw");
        addSingle("o5", p[1], 640, "order", null, "detached");
        addSingle("o6", null, 0, "order", null, "add");
        addSingle("o7", p[1], 0, "order", null, "add");
        addSingle("o8", null, 0, "order", null, "throw");
        addDelayed("o9", p[2], 0, "order", null, "throw");
        addDelayed("o10", p[0], 1280, "order", null, "unrun");
        addDelayed("o11", null, 1280, "order", null, "unrun");
        addDelayed("o12", null, 640, "order", null, "draw");
        ticks(6);
        call("Event.stop", of(() -> made.get("o12").stop()), "o12");
        ticks(2);
        // One per mob and one per server, by the event's class and its owner.
        for (DuplicationStrategy s : DuplicationStrategy.values()) {
            for (int owner : new int[] {0, 0, 1, 0}) {
                addDelayed("m" + k++, p[owner], 1280, "strategy", s, "log");
            }
            ticks(3);
            for (int i = k - 4; i < k; i++) {
                int at = i;
                call("Event.stop", of(() -> made.get("m" + at).stop()), "m" + i);
            }
            ticks(1);
            for (int owner : new int[] {0, 0}) {
                addSingle("m" + k++, owner == 0 && s == DuplicationStrategy.ALLOW_MULTIPLE ? null : p[owner], 640, "strategy", s, "log");
            }
            ticks(3);
        }
        // Out of the store and in again.
        addDelayed("r0", p[1], 640, "remove", null, "log");
        addDelayed("r1", null, 640, "remove", null, "log");
        ticks(2);
        call("Handler.getEvents", () -> {
            StringBuilder sb = new StringBuilder();
            for (GameTickEvent e : handler().getEvents()) {
                sb.append(keys.get(e)).append(' ');
            }
            return sb.toString();
        });
        for (String key : new String[] {"r0", "r1"}) {
            call("Handler.remove", of(() -> handler().remove(made.get(key))), key);
            eventReads(key);
        }
        ticks(2);
        for (String key : new String[] {"r0", "r1", "r0"}) {
            call("Handler.add", () -> handler().add(made.get(key)), key);
        }
        ticks(2);
        for (String key : new String[] {"r0", "r1"}) {
            call("Event.stop", of(() -> made.get(key).stop()), key);
        }
        ticks(2);
        call("Handler.add", () -> handler().add(null), "-");
        // A single run in the next pass, one per mob with no mob.
        for (String program : new String[] {"log", "draw", "add", "throw", "stop"}) {
            String key = "i" + program;
            call("Event.immediate", () -> handler().add(immediate(key, "now", program)), key, "now", program);
        }
        ticks(3);
        for (int i = 1; i < 3; i++) {
            String key = "t" + i;
            Player o = p[i];
            String program = i == 1 ? "log" : "stop";
            call("Event.restartable", () -> handler().add(restartable(key, o, 1280, "again", program)), key, o, 1280, "again", program);
        }
        ticks(5);
        for (String key : new String[] {"t1", "t2"}) {
            call("Event.reset", of(() -> ((fastrsc.content.api.event.RestartableDelayedEvent) made.get(key)).reset()), key);
        }
        ticks(3);
        call("Event.stop", of(() -> made.get("t1").stop()), "t1");
        ticks(2);
        call("Event.reset", of(() -> ((fastrsc.content.api.event.RestartableDelayedEvent) made.get("t1")).reset()), "t1");
    }

    static GameObject boundary(int x, int y, int dir) {
        fastrsc.server.model.WorldObject o = world.sceneryChanges.boundaryAt(x, y, dir);
        return o == null ? null : W.gameObject(o);
    }

    /** A verb on what stands on the tile now, which the verb before it may have replaced. */
    static void onBoundary(String member, int dir, java.util.function.Consumer<GameObject> verb, Object... more) {
        GameObject d = boundary(121, 660, dir);
        if (d != null) {
            Object[] args = new Object[more.length + 1];
            args[0] = d;
            System.arraycopy(more, 0, args, 1, more.length);
            call(member, of(() -> verb.accept(d)), args);
        }
    }

    static void onScenery(String member, java.util.function.Consumer<GameObject> verb, Object... more) {
        GameObject g = at(126, 662);
        if (g != null) {
            Object[] args = new Object[more.length + 1];
            args[0] = g;
            System.arraycopy(more, 0, args, 1, more.length);
            call(member, of(() -> verb.accept(g)), args);
        }
    }

    /** A player put back on the map by hand: an off-map teleport leaves one holding a region no move can leave. */
    static void place(int k, int x, int y) {
        fastrsc.server.model.player.Player q = engine[k];
        q.region = -1;
        q.x = x;
        q.y = y;
        world.regions.moved(q);
        out.println("place " + k + " " + x + " " + y);
        dump();
    }

    static void doors() {
        Player q = p[0];
        for (int k = 0; k < PLAYERS; k++) {
            place(k, 120 + k, 650);
        }
        // A door on each side of a tile, the player on it, beyond it and away from it.
        for (int dir = 0; dir < 4; dir++) {
            GameObjectLoc door = new GameObjectLoc(2, 121, 660, dir, 1);
            call("Functions.addloc", of(() -> Functions.addloc(W, door, 0)), door, 0);
            for (int[] from : new int[][] {{121, 660}, {121, 659}, {120, 660}, {122, 661}}) {
                call("Functions.teleport", of(() -> Functions.teleport(q, from[0], from[1])), q, from[0], from[1]);
                onBoundary("Functions.doDoor", dir, d -> Functions.doDoor(d, q), q);
                ticks(1);
                call("Functions.teleport", of(() -> Functions.teleport(q, from[0], from[1])), q, from[0], from[1]);
                onBoundary("Functions.doDoor3", dir, d -> Functions.doDoor(d, q, 11), q, 11);
                ticks(6);
                call("Functions.teleport", of(() -> Functions.teleport(q, from[0], from[1])), q, from[0], from[1]);
                onBoundary("Functions.doDoor3", dir, d -> Functions.doDoor(d, q, -1), q, -1);
                ticks(6);
                call("Functions.teleport", of(() -> Functions.teleport(q, from[0], from[1])), q, from[0], from[1]);
                onBoundary("Functions.doTentDoor", dir, d -> Functions.doTentDoor(d, q), q);
                ticks(1);
            }
            onBoundary("Functions.delloc", dir, d -> Functions.delloc(d));
        }
        // A gate facing each way, the player on each side of it.
        for (int dir : new int[] {0, 2, 4, 6}) {
            GameObjectLoc gate = new GameObjectLoc(60, 126, 662, dir, 0);
            call("Functions.addloc", of(() -> Functions.addloc(W, gate, 0)), gate, 0);
            for (int[] from : new int[][] {{126, 662}, {126, 661}, {125, 662}, {127, 662}, {126, 663}}) {
                call("Functions.teleport", of(() -> Functions.teleport(q, from[0], from[1])), q, from[0], from[1]);
                onScenery("Functions.doGate", g -> Functions.doGate(S, q, g), q);
                ticks(3);
                call("Functions.teleport", of(() -> Functions.teleport(q, from[0], from[1])), q, from[0], from[1]);
                onScenery("Functions.doGate4", g -> Functions.doGate(S, q, g, 181), q, 181);
                ticks(3);
            }
            onScenery("Functions.openCupboard", g -> Functions.openCupboard(g, q, 56), q, 56);
            onScenery("Functions.closeCupboard", g -> Functions.closeCupboard(g, q, 57), q, 57);
            onScenery("Functions.delloc", g -> Functions.delloc(g));
        }
        call("Functions.teleport", of(() -> Functions.teleport(q, 120, 650)), q, 120, 650);
    }

    static void pauses() {
        Player q = p[owner];
        for (int n : new int[] {-1, 0, 1, 2, 5}) {
            call("Functions.delay", of(() -> Functions.delay(S, n)), n);
        }
        call("Functions.delay0", of(() -> Functions.delay(S)));
        for (String line : new String[] {"Hello", "A longer line, said aloud to nobody in particular and long enough to hold the plugin a while"}) {
            call("Functions.say", of(() -> Functions.say(S, q, line)), q, line);
        }
        call("pauses.npc", () -> Functions.addnpc(W, 11, 121, 651));
        fastrsc.server.model.Npc x = world.npcs[world.npcCount - 1];
        Npc n = x == null ? null : W.npc(x);
        if (n != null) {
            call("Functions.npcsay", of(() -> Functions.npcsay(S, q, n, "Hello there", "null", "And goodbye")), q, n, "Hello there", "null", "And goodbye");
            call("Functions.delnpc", of(() -> Functions.delnpc(n, false)), n, false);
        }
    }

    static String part(String name, Object def, Answer... getters) {
        if (def == null) {
            return "";
        }
        StringBuilder sb = new StringBuilder(" " + name + "=");
        for (Answer g : getters) {
            try {
                sb.append(show(g.get())).append(',');
            } catch (RuntimeException e) {
                sb.append('!').append(name(e)).append(',');
            }
        }
        return sb.toString();
    }

    static String skillingLine(int id) {
        StringBuilder sb = new StringBuilder();
        var wc = defs.getObjectWoodcuttingDef(id);
        sb.append(part("wc", wc, () -> wc.getExp(), () -> wc.getFell(), () -> wc.getLogId(), () -> wc.getReqLevel(), () -> wc.getRespawnTime(),
                () -> wc.getRate(1, 87), () -> wc.getRate(50, 12), () -> wc.getRate(98, 88), () -> wc.getRate(20, 428), () -> wc.getRate(30, 203),
                () -> wc.getRate(40, 204), () -> wc.getRate(60, 405), () -> wc.getRate(99, 1480), () -> wc.getRate(-1, 87), () -> wc.getRate(500, 87)));
        var mine = defs.getObjectMiningDef(id);
        sb.append(part("mine", mine, () -> mine.getExp(), () -> mine.getOreId(), () -> mine.getReqLevel(), () -> mine.getDepletion(),
                () -> mine.getRespawnTime()));
        var rc = defs.getObjectRunecraftDef(id);
        sb.append(part("rc", rc, () -> rc.getRequiredLvl(), () -> rc.getExp(), () -> rc.getRuneId(), () -> rc.getRuneName()));
        var harvest = defs.getObjectHarvestingDef(id);
        sb.append(part("harvest", harvest, () -> harvest.getExp(), () -> harvest.getExhaust(), () -> harvest.getProdId(),
                () -> harvest.getReqLevel(), () -> harvest.getRespawnTime()));
        var certer = defs.getCerterDef(id);
        sb.append(part("certer", certer, () -> certer.getType(), () -> String.join("|", certer.getCertNames()),
                () -> String.join("|", certer.getFromCertOpts()), () -> String.join("|", certer.getToCertOpts()), () -> certer.getCertID(-1),
                () -> certer.getCertID(0), () -> certer.getCertID(1), () -> certer.getCertID(9), () -> certer.getItemID(-1),
                () -> certer.getItemID(0), () -> certer.getItemID(2), () -> certer.getItemID(9)));
        var craft = defs.getCraftingDef(id);
        sb.append(part("craft", craft, () -> craft.itemID, () -> craft.getExp(), () -> craft.getItemID(), () -> craft.getReqGem(),
                () -> craft.getReqLevel()));
        var fire = defs.getFiremakingDef(id);
        sb.append(part("fire", fire, () -> fire.getExp(), () -> fire.getLength(), () -> fire.getRequiredLevel()));
        var arrow = defs.getItemArrowHeadDef(id);
        sb.append(part("arrow", arrow, () -> arrow.getArrowID(), () -> arrow.getExp(), () -> arrow.getReqLevel()));
        var bow = defs.getItemBowStringDef(id);
        sb.append(part("bow", bow, () -> bow.getBowID(), () -> bow.getExp(), () -> bow.getReqLevel()));
        var dart = defs.getItemDartTipDef(id);
        sb.append(part("dart", dart, () -> dart.getDartID(), () -> dart.getExp()));
        var gem = defs.getItemGemDef(id);
        sb.append(part("gem", gem, () -> gem.getExp(), () -> gem.getGemID(), () -> gem.getReqLevel()));
        var herb = defs.getItemHerbDef(id);
        sb.append(part("herb", herb, () -> herb.getPotionId(), () -> herb.getReqLevel()));
        var log = defs.getItemLogCutDef(id);
        sb.append(part("log", log, () -> log.getLongbowExp(), () -> log.getLongbowID(), () -> log.getLongbowLvl(), () -> log.getShaftExp(),
                () -> log.getShaftLvl(), () -> log.getShortbowExp(), () -> log.getShortbowID(), () -> log.getShortbowLvl()));
        var smith = defs.getSmithingDef(id);
        sb.append(part("smith", smith, () -> smith.getAmount(), () -> smith.getItemID(), () -> smith.getRequiredBars(),
                () -> smith.getRequiredLevel()));
        for (int click = 0; click < 2; click++) {
            int c = click;
            try {
                var fish = defs.getObjectFishingDef(id, c);
                sb.append(part("fish" + c, fish, () -> fish.getBaitId(), () -> fish.getNetId(), () -> fish.getDepletion(),
                        () -> fish.getRespawnTime(), () -> fish.getReqLevel(W), () -> fish.getFishDefs().length));
                if (fish != null) {
                    for (var f : fish.getFishDefs()) {
                        sb.append(part("f", f, () -> f.getExp(), () -> f.getId(), () -> f.getReqLevel(), () -> f.rate.length, () -> f.rate[1],
                                () -> f.rate[f.rate.length - 1]));
                    }
                }
            } catch (RuntimeException e) {
                sb.append(" fish").append(c).append("=!").append(name(e));
            }
        }
        return sb.toString();
    }

    static void skilling() {
        for (int id = -1; id < 1500; id++) {
            int at = id;
            call("Defs.skilling", () -> skillingLine(at), at);
        }
        for (int second : new int[] {-1, 0, 219, 220, 270, 469, 471, 472, 473, 501, 815, 936}) {
            for (int unfinished : new int[] {-1, 454, 455, 456, 457, 458, 459, 460, 461, 462, 463, 935}) {
                call("Defs.herbSecond", () -> {
                    var h = defs.getItemHerbSecond(second, unfinished);
                    return h == null ? "-" : h.getExp() + " " + h.getPotionID() + " " + h.getReqLevel() + " " + h.getUnfinishedID();
                }, second, unfinished);
            }
        }
        for (fastrsc.content.api.constants.Spells spell : fastrsc.content.api.constants.Spells.values()) {
            call("Defs.spell", () -> {
                var d = defs.getSpellDef(spell);
                return d == null ? "-" : d.getName();
            }, spell.name());
        }
        call("Defs.items", () -> defs.items.size());
        for (int fish : new int[] {192, 193, 194, 261, 271, 351, 376, 493, 557}) {
            for (int click = 0; click < 2; click++) {
                for (int level : new int[] {1, 15, 40, 76, 99}) {
                    int c = click;
                    call("Defs.fishingAttempt", () -> {
                        var d = defs.getObjectFishingDef(fish, c);
                        if (d == null) {
                            return "-";
                        }
                        var caught = d.fishingAttemptResult(S, level);
                        return caught == null ? "none" : String.valueOf(caught.getId());
                    }, fish, click, level);
                }
            }
        }
        for (int id : new int[] {-1, 0, 14, 632, 633, 634, 635, 636, 637}) {
            for (int level : new int[] {1, 30, 60, 99}) {
                call("Formulae.lightCustomLogs", () -> Formulae.lightCustomLogs(S, defs.getFiremakingDef(id), level), id, level);
            }
        }
        for (int food : new int[] {-1, 0, 133, 349, 351, 366, 369, 372, 545, 1191}) {
            for (int level : new int[] {1, 30, 60, 99}) {
                call("Formulae.burnFood", () -> Formulae.burnFood(S, p[owner], food, level), food, level);
            }
        }
        fastrsc.content.api.constants.Skills skills = W.getServer().getConstants().getSkills();
        call("Skills.getSkillsCount", () -> skills.getSkillsCount());
        for (int i = -1; i < 27; i++) {
            int at = i;
            call("Skills.getSkillName", () -> skills.getSkillName(at), at);
        }
        for (String name : new String[] {"attack", "ATTACK", "Woodcut", "woodcutting", "Hits", "prayer", "PrayGood", "influence", "tailoring",
                "Runecraft", "Harvesting", "", "nothing"}) {
            call("Skills.getSkillIndex", () -> skills.getSkillIndex(name), name);
        }
        for (String ip : new String[] {"1.2.3.4", "255.255.255.255", "256.1.1.1", "01.02.03.004", "1.2.3", "1.2.3.4.5", "a.b.c.d", "1..2.3",
                "203.0.113.25", "260.1.1.1", "1.2.3.4 ", "", "::", "::1", "1::", "1:2:3:4:5:6:7:8", "1:2:3:4:5:6:7", "12345::1", "g::1",
                "1::2::3", "fe80::1:2", "1:::2", "0:0:0:0:0:0:0:0:0", "ABCD:ef01:2:3:4:5:6:7"}) {
            call("StringUtil.isIPv4Address", () -> fastrsc.content.api.util.rsc.StringUtil.isIPv4Address(ip), ip);
            call("StringUtil.isIPv6Address", () -> fastrsc.content.api.util.rsc.StringUtil.isIPv6Address(ip), ip);
        }
        for (String text : new String[] {"", "hello world", "HELLO WORLD", "mIxEd cAsE  two", "a", "x-ray vision", "été à paris",
                "straße ßa", "no break", "ǆemal", "o'neil mc-donald", "123 abc"}) {
            call("StringUtil.convertToTitleCase", () -> fastrsc.content.api.util.rsc.StringUtil.convertToTitleCase(text), text);
        }
        for (long time : new long[] {-1, 0, 999, 1000, 59999, 60000, 3599999, 3600000, 86399999, 86400000, 90061001, Long.MAX_VALUE}) {
            call("StringUtil.convertLongToShortDuration", () -> fastrsc.content.api.util.rsc.StringUtil.convertLongToShortDuration(time, true), time, true);
            call("StringUtil.convertLongToShortDuration", () -> fastrsc.content.api.util.rsc.StringUtil.convertLongToShortDuration(time, false), time, false);
        }
        call("ServerConfiguration.rockRespawnPercent", () -> cfg.rockRespawnPercent());
        call("NpcDrops.getDropTable", () -> W.getNpcDrops().getDropTable(1), 1);
    }

    static void parts() {
        for (int[] at : new int[][] {{120, 650}, {0, 0}, {-1, 5}, {126, 655}, {220, 440}, {133, 700}, {5000, 5000}, {72, 3300}}) {
            call("World.getTile", () -> {
                var t = W.getTile(at[0], at[1]);
                return t == null ? "-" : t.traversalMask + " " + t.projectileAllowed + " " + t.overlay + " " + t.diagWallVal + " "
                        + t.horizontalWallVal + " " + t.verticalWallVal + " " + t.originalProjectileAllowed;
            }, at[0], at[1]);
        }
        call("World.getMarket", () -> W.getMarket() == null ? "-" : "market");
        call("World.parts", () -> (W.getRegionManager() == W.getRegionManager()) + " " + (W.getClanManager() == W.getClanManager()));
        call("World.getNpcDrops", () -> W.getNpcDrops() != null);
        var server = W.getServer();
        call("Server.getGameEpoch", () -> server.getGameEpoch());
        call("Server.parts", () -> (server.getPidShuffler() != null) + " " + (server.getGameLogger() == server.getGameLogger()) + " "
                + (server.getDatabase() == server.getDatabase()) + " " + (server.getGameUpdater() != null) + " "
                + (server.getPacketFilter() != null) + " " + (server.getPlayerService() != null) + " "
                + (server.getAchievementSystem() == server.getAchievementSystem()));
        for (int i = 0; i < 3; i++) {
            call("PidShuffler.shuffle", () -> {
                server.getPidShuffler().shuffle();
                return ints(server.getPidShuffler().getPidProcessingOrder());
            });
        }
        // RuneScript's verbs at the active coordinate: the owner's place, then one a script set.
        call("RuneScript.nodefault", of(() -> RuneScript.nodefault(S)));
        call("RuneScript.addnpc", of(() -> RuneScript.addnpc(S, 19)), 19);
        call("RuneScript.setcoord+addnpc", of(() -> {
            RuneScript.setcoord(S, new Point(124, 652));
            RuneScript.addnpc(S, 3);
        }), 3);
        call("RuneScript.setcoord+teleport", of(() -> {
            RuneScript.setcoord(S, new Point(123, 653));
            RuneScript.teleport(S);
        }));
        call("RuneScript.teleport", of(() -> RuneScript.teleport(S)));
        call("RuneScript.addnpc", of(() -> RuneScript.addnpc(S, -1)), -1);
    }

    static final int[] INTS = {Integer.MIN_VALUE, -945, -1, 0, 1, 2, 3, 17, 31, 32, 943, 944, 945, 1887, 1888, 2831, 2832, 3776, 100000,
            Integer.MAX_VALUE};

    static void pure() {
        for (int a : INTS) {
            for (int b : new int[] {-1, 0, 1, 5, 31, 32, 33, Integer.MAX_VALUE}) {
                call("MathUtil.maxUnsigned", () -> MathUtil.maxUnsigned(a, b), a, b);
                call("MathUtil.isKthBitSet", () -> MathUtil.isKthBitSet(a, b), a, b);
                call("MathUtil.toggleKthBit", () -> MathUtil.toggleKthBit(a, b), a, b);
            }
            call("Formulae.getNewY", () -> Formulae.getNewY(a, true), a, true);
            call("Formulae.getNewY", () -> Formulae.getNewY(a, false), a, false);
            call("Formulae.getEmptyJug", () -> Formulae.getEmptyJug(a), a);
            call("DataConversions.numberFormat", () -> DataConversions.numberFormat(a), a);
            for (int x : new int[] {-1, 0, 48, 203, 335, 343, 397, 431, 436, 457, 719, 720, 1007, 1008}) {
                Point at = new Point(x, a);
                call("Formulae.isF2PLocation", () -> Formulae.isF2PLocation(at), at);
            }
            call("Formulae.getHeight", () -> Formulae.getHeight(new Point(3, a)), new Point(3, a));
            call("Formulae.isGeneralMeat", () -> Formulae.isGeneralMeat(new Item(a, 1)), new Item(a, 1));
            for (double low : new double[] {0, 1, 16.5, 64, 255, 256, 400, -3}) {
                for (double high : new double[] {0, 48, 128.25, 256, 512}) {
                    call("Formulae.interp", () -> Formulae.interp(low, high, a), low, high, a);
                }
            }
        }
        call("Formulae.getHeight", () -> Formulae.getHeight((Point) null), (Object) null);
        for (int id = 130; id <= 142; id++) {
            int food = id;
            call("Formulae.isGeneralMeat", () -> Formulae.isGeneralMeat(new Item(food, 1)), new Item(food, 1));
        }
        for (long ms : new long[] {Long.MIN_VALUE, -1, 0, 999, 1000, 59_999, 60_000, 3_599_999, 3_600_000, 86_399_999, 86_400_000,
                90_061_001L, 1_750_000_000_000L, Long.MAX_VALUE}) {
            call("DataConversions.getDateFromMsec", () -> DataConversions.getDateFromMsec(ms), ms);
        }
        String[] strings = {"", "a", "A", "hello world", "Hello. world! how ARE you? fine", "  spaced  out  ", "x@red@y", "ünïcödé £$%",
                "a_b-c d", "zezima", "Mod Mark", "12 chars long", "this name is far too long", "ant", "Elf", "orange", "Umbrella", "ice",
                "~tilde~", "null", "1234567890", "i.am.here"};
        for (String s : strings) {
            call("DataConversions.stripBadCharacters", () -> DataConversions.stripBadCharacters(s), s);
            call("DataConversions.upperCaseAllFirst", () -> DataConversions.upperCaseAllFirst(s), s);
            call("DataConversions.usernameToHash", () -> DataConversions.usernameToHash(s), s);
            call("Functions.startsWithVowel", () -> Functions.startsWithVowel(s), s);
        }
        for (Field f : Skill.class.getFields()) {
            if (Modifier.isStatic(f.getModifiers()) && f.getType() == Skill.class) {
                call("Skill." + f.getName(), () -> {
                    try {
                        Skill s = (Skill) f.get(null);
                        return s.id() + " " + s.name();
                    } catch (IllegalAccessException e) {
                        throw new IllegalStateException(e);
                    }
                });
            }
        }
        int[][] arrays = {{}, {1}, {1, 2, 3}, {5, 5, 5}, {-1, 0, Integer.MAX_VALUE}};
        for (int[] array : arrays) {
            for (int needle : new int[] {-1, 0, 1, 3, 5, Integer.MAX_VALUE}) {
                call("Functions.inArray", () -> Functions.inArray(needle, array), needle, array);
            }
        }
        call("Formulae.fishingToolIDs", () -> Formulae.fishingToolIDs);
        call("Formulae.woodcuttingAxeIDs", () -> Formulae.woodcuttingAxeIDs);
        call("Formulae.miningAxeIDs", () -> Formulae.miningAxeIDs);
        call("Formulae.miningAxeLvls", () -> Formulae.miningAxeLvls);
        for (int a : new int[] {1, 2, 3, 4}) {
            for (int b : new int[] {1, 2, 3, 4}) {
                Item one = new Item(a, 1);
                Item two = new Item(b, 1);
                call("Functions.compareItemsIds", () -> Functions.compareItemsIds(one, two, 1, 2), one, two, 1, 2);
                call("Functions.compareItemsIds", () -> Functions.compareItemsIds(one, two, 3, 3), one, two, 3, 3);
            }
        }
    }

    /** Every public field of the configuration, by its name; the Rust side answers the ones it has a body for. */
    static void config() throws Exception {
        for (Field f : ServerConfiguration.class.getFields()) {
            if (Modifier.isStatic(f.getModifiers())) {
                continue;
            }
            Object v = f.get(cfg);
            if (v instanceof Boolean || v instanceof Integer || v instanceof Long || v instanceof String || v instanceof Double) {
                call("config." + f.getName(), () -> v);
            }
        }
        for (long ms : new long[] {Long.MIN_VALUE, -640, -1, 0, 1, 100, 420, 600, 639, 640, 641, 1000, 64000, 1L << 40, Long.MAX_VALUE}) {
            call("config.scaledGameMs", () -> cfg.scaledGameMs(ms), ms);
        }
        call("config.onJagexTick", () -> cfg.onJagexTick());
        call("config.respawnPopulation", () -> cfg.respawnPopulation());
        for (int[] v : new int[][] {{1, 7}, {0, 0}, {1, -3}, {0, 100000}}) {
            call("config.set", () -> {
                cfg.SHUFFLE_PID_ORDER = v[0] == 1;
                cfg.SHUFFLE_PID_ORDER_INTERVAL = v[1];
                cfg.PIDLESS_CATCHING = v[0] == 1;
                cfg.MAX_CONNECTIONS_PER_IP = v[1];
                cfg.MAX_CONNECTIONS_PER_SECOND = v[1] + 1;
                cfg.BABY_MODE_LEVEL_THRESHOLD = v[1] + 2;
                cfg.GLOBAL_MESSAGE_COOLDOWN = v[1] + 3;
                cfg.GLOBAL_MESSAGE_TOTAL_LEVEL_REQ = v[1] + 4;
                return cfg.SHUFFLE_PID_ORDER + " " + cfg.SHUFFLE_PID_ORDER_INTERVAL + " " + cfg.PIDLESS_CATCHING + " "
                        + cfg.MAX_CONNECTIONS_PER_IP + " " + cfg.MAX_CONNECTIONS_PER_SECOND + " " + cfg.BABY_MODE_LEVEL_THRESHOLD + " "
                        + cfg.GLOBAL_MESSAGE_COOLDOWN + " " + cfg.GLOBAL_MESSAGE_TOTAL_LEVEL_REQ + " " + world.shufflePidOrder.getAsBoolean()
                        + " " + world.maxConnectionsPerIp.getAsInt() + " " + world.globalMessageCooldown.getAsInt();
            }, v[0], v[1]);
        }
        for (int[] l : new int[][] {{1, 126, 655, 0, 0}, {-1, -5, 4000, 9, 1}, {97, 0, 0, 7, 0}}) {
            GameObjectLoc loc = new GameObjectLoc(l[0], l[1], l[2], l[3], l[4]);
            call("GameObjectLoc", () -> loc.getX() + " " + loc.getY() + " " + show(loc.getLocation()), loc);
        }
        call("Server.getName", () -> W.getServer().getName());
        call("Server.gameTime", () -> W.getServer().gameTime());
        call("World.gameTime", () -> W.gameTime());
        call("World.wallTime", () -> W.wallTime());
    }

    static void definitions() {
        for (int id = -2; id <= 1600; id++) {
            int at = id;
            call("item", () -> {
                var d = defs.getItemDef(at);
                if (d == null) {
                    return "none";
                }
                return show(d.getName()) + "|" + d.getId() + "|" + d.getRequiredSkillIndex() + "|" + d.getMeleeBonus() + "|" + show(d.getCommand())
                        + "|" + d.isStackable() + "|" + d.isWieldable() + "|" + d.isUntradable() + "|" + d.isNoteable()
                        + "|" + d.getWearableId() + "|" + d.getWieldPosition() + "|" + d.getAppearanceId() + "|" + d.getArmourBonus() + "|"
                        + d.getWeaponAimBonus() + "|" + d.getWeaponPowerBonus() + "|" + d.getMagicBonus() + "|" + d.getPrayerBonus();
            }, at);
            call("npc", () -> {
                var d = defs.getNpcDef(at);
                if (d == null) {
                    return "none";
                }
                return show(d.getName()) + "|" + d.combatLevel + "|" + d.hits + "|" + d.getHits() + "|" + d.getRanged() + "|" + d.isMembers()
                        + "|" + ints(new int[] {d.getSprite(0), d.getSprite(5), d.getSprite(11)});
            }, at);
            call("object", () -> {
                var d = defs.getGameObjectDef(at);
                if (d == null) {
                    return "none";
                }
                return show(d.getName()) + "|" + show(d.command1) + "|" + show(d.command2) + "|" + d.getHeight() + "|"
                        + show(d.getObjectModel());
            }, at);
        }
        for (String s : new String[] {"Man", "man", "GOBLIN", "king black dragon", "no such npc", "", "Banker"}) {
            call("EntityHandler.getNpcNameLowerCase", () -> defs.getNpcNameLowerCase(s), s);
        }
    }

    static void draws() {
        for (int low : new int[] {-5, 0, 1, 7}) {
            for (int high : new int[] {-5, 0, 1, 7, 100, 255, Integer.MAX_VALUE - 8}) {
                call("Functions.random", () -> Functions.random(S, low, high), low, high);
                call("DataConversions.random", () -> DataConversions.random(S, low, high), low, high);
                call("Detached.random", () -> Detached.random(low, high), low, high);
            }
        }
        for (int i = 0; i < 40; i++) {
            call("DataConversions.randomDouble", () -> DataConversions.randomDouble(S));
            call("DataConversions.getRandom", () -> {
                java.util.Random r = DataConversions.getRandom(S);
                return r.nextInt(100) + " " + r.nextBoolean() + " " + r.nextInt(1);
            });
            call("Formulae.cutWeb", () -> Formulae.cutWeb(S));
            call("Formulae.cutCacti", () -> Formulae.cutCacti(S));
            call("Formulae.calculateHerbDrop", () -> Formulae.calculateHerbDrop(S));
            call("Formulae.calculateGemDrop", () -> Formulae.calculateGemDrop(S, p[0]), p[0]);
        }
        for (int level : new int[] {-1, 0, 1, 2, 10, 34, 35, 36, 50, 69, 70, 71, 98, 99, 100, 135, 255}) {
            for (int i = 0; i < 6; i++) {
                call("Formulae.chopLogs", () -> Formulae.chopLogs(S, level), level);
                call("Formulae.goodWine", () -> Formulae.goodWine(S, level), level);
                call("Formulae.lightLogs", () -> Formulae.lightLogs(S, level), level);
            }
            for (int req : new int[] {-3, 0, 1, 20, 40, 60, 99, 120}) {
                call("Formulae.crackPot", () -> Formulae.crackPot(S, req, level), req, level);
                call("Formulae.breakGoldenItem", () -> Formulae.breakGoldenItem(S, req, level), req, level);
                for (int gem : new int[] {889, 890, 891, 157, 0}) {
                    call("Formulae.smashGem", () -> Formulae.smashGem(S, gem, req, level), gem, req, level);
                }
                call("Formulae.calcGatheringSuccessfulLegacy", () -> Formulae.calcGatheringSuccessfulLegacy(S, req, level), req, level);
                for (int bonus : new int[] {-200, -1, 0, 4, 64, 500}) {
                    call("Formulae.calcGatheringSuccessfulLegacy4", () -> Formulae.calcGatheringSuccessfulLegacy(S, req, level, bonus), req,
                            level, bonus);
                }
                for (int stop : new int[] {-1, 1, 35, 60, 99, 255}) {
                    call("Formulae.calcProductionSuccessfulLegacy", () -> Formulae.calcProductionSuccessfulLegacy(S, req, level, true, stop),
                            req, level, true, stop);
                    call("Formulae.calcProductionSuccessfulLegacy", () -> Formulae.calcProductionSuccessfulLegacy(S, req, level, false, stop),
                            req, level, false, stop);
                    call("Formulae.calcProductionSuccessfulLegacy6", () -> Formulae.calcProductionSuccessfulLegacy(S, req, level, false, stop,
                            40), req, level, false, stop, 40);
                }
            }
        }
        int[][][] choices = {{{1, 2, 3}, {1, 1, 1}}, {{10, 20}, {0, 5}}, {{7}, {1}}, {{4, 5, 6}, {100, 1, 0}}, {{1, 2}, {1}}, {{}, {}},
                {{9, 8}, {-3, 4}}, {{1, 2, 3, 4, 5, 6}, {63, 32, 16, 8, 4, 2}}};
        for (int[][] choice : choices) {
            for (int i = 0; i < 12; i++) {
                call("Formulae.weightedRandomChoice", () -> Formulae.weightedRandomChoice(S, choice[0], choice[1]), choice[0], choice[1]);
            }
        }
        String[] tongues = {"", "hello", "Hello there, how are you?", "ZZZ zzz", "a b c d e f g h i j k l m n o p q r s t u v w x y z", "123 !?"};
        for (String s : tongues) {
            call("DataConversions.speakTongues", () -> DataConversions.speakTongues(S, s), s);
            call("scope.tongues", () -> {
                try (Scope scope = Rng.scope(Streams.TONGUES, p[1])) {
                    return DataConversions.speakTongues(S, s) + "|" + Functions.random(S, 0, 99);
                }
            }, s);
            call("scope.nested", () -> {
                try (Scope outer = Rng.scope(Streams.MINING_GEM, p[2])) {
                    int first = Functions.random(S, 0, 999);
                    int second;
                    try (Scope inner = Rng.scope(Streams.TONGUES, p[0])) {
                        second = Functions.random(S, 0, 999);
                    }
                    return first + " " + second + " " + Functions.random(S, 0, 999);
                }
            });
        }
        // Tables as content builds them: items, an empty weight by a zero item, a table of tables.
        for (boolean wealth : new boolean[] {false, true}) {
            for (int i = 0; i < 60; i++) {
                call("drops.flat", () -> {
                    DropTable t = new DropTable();
                    t.addItemDrop(10, 25, 60);
                    t.addItemDrop(11, 1, 30, true);
                    t.addItemDrop(1277, 1, 8);
                    t.addItemDrop(42, 3, 2);
                    return t.rollItem(S, wealth, p[0]);
                }, wealth);
                call("drops.nested", () -> {
                    DropTable gems = new DropTable();
                    gems.addItemDrop(160, 1, 8);
                    gems.addItemDrop(159, 1, 4);
                    gems.addItemDrop(158, 1, 2);
                    gems.addItemDrop(157, 1, 1);
                    DropTable herbs = new DropTable();
                    herbs.addItemDrop(165, 1, 10);
                    herbs.addItemDrop(435, 2, 5);
                    DropTable t = new DropTable();
                    t.addItemDrop(10, 100, 20);
                    t.addTableDrop(gems, 30);
                    t.addTableDrop(herbs, 30);
                    t.addTableDrop(gems, 5);
                    return t.rollItem(S, wealth, p[1]);
                }, wealth);
                call("drops.tables", () -> {
                    DropTable a = new DropTable();
                    a.addItemDrop(20, 1, 1);
                    a.addItemDrop(21, 1, 3);
                    DropTable b = new DropTable();
                    b.addItemDrop(30, 5, 7);
                    DropTable both = new DropTable();
                    both.addTableDrop(a, 0);
                    both.addTableDrop(b, 0);
                    DropTable t = new DropTable();
                    t.addTableDrop(both, 1);
                    return t.rollItem(S, wealth, p[2]);
                }, wealth);
            }
        }
        call("drops.empty", () -> new DropTable().rollItem(S, false, p[0]));
        call("drops.nobody", () -> {
            DropTable t = new DropTable();
            t.addItemDrop(10, 1, 1);
            return t.rollItem(S, false, null);
        });
        call("drops.nulltable", () -> {
            DropTable t = new DropTable();
            t.addTableDrop(null, 1);
            return t.rollItem(S, false, p[0]);
        });
    }

    static void players() {
        int[] skills = {-1, 0, 1, 2, 3, 4, 5, 6, 10, 17, 18, 40};
        for (int who = 0; who < PLAYERS; who++) {
            Player q = p[who];
            owner = who;
            out.println("owner " + who);
            for (int skill : skills) {
                for (int level : new int[] {-5, 0, 1, 10, 50, 99, 135}) {
                    call("Functions.setCurrentLevel", of(() -> Functions.setCurrentLevel(q, skill, level)), q, skill, level);
                    call("Functions.getCurrentLevel", () -> Functions.getCurrentLevel(q, skill), q, skill);
                    call("Functions.getMaxLevel", () -> Functions.getMaxLevel(q, skill), q, skill);
                    call("Functions.isstatup", () -> Functions.isstatup(q, skill), q, skill);
                    call("Formulae.getRepeatTimes", () -> Formulae.getRepeatTimes(q, skill), q, skill);
                    call("Formulae.failCalculation", () -> Formulae.failCalculation(S, q, skill, 5), q, skill, 5);
                    call("RuneScript.ifstatabove", () -> RuneScript.ifstatabove(S, skill, 9), skill, 9);
                }
                for (int[] by : new int[][] {{0, 0}, {1, 0}, {3, 10}, {0, 50}, {-2, 0}, {100, 100}, {0, -10}}) {
                    call("Functions.addstat", of(() -> Functions.addstat(q, skill, by[0], by[1])), q, skill, by[0], by[1]);
                    call("Functions.substat", of(() -> Functions.substat(q, skill, by[0], by[1])), q, skill, by[0], by[1]);
                    call("Functions.healstat", of(() -> Functions.healstat(q, skill, by[0], by[1])), q, skill, by[0], by[1]);
                }
                for (int[] xp : new int[][] {{0, 0}, {25, 0}, {100, 4}, {4000, 100}, {-10, 0}}) {
                    call("Functions.incStat", of(() -> Functions.incStat(q, skill, xp[0], xp[1])), q, skill, xp[0], xp[1]);
                    call("Functions.incStat5", of(() -> Functions.incStat(q, skill, xp[0], xp[1], true)), q, skill, xp[0], xp[1], true);
                    call("Functions.incStat5", of(() -> Functions.incStat(q, skill, xp[0], xp[1], false)), q, skill, xp[0], xp[1], false);
                }
            }
            // A frozen player is told what it passed on, the world's rates applied (Player.java:1674-1684).
            call("Cache.store", of(() -> q.getCache().store("freezexp", true)), q, "freezexp", true);
            for (int skill : new int[] {0, 7, 10}) {
                call("Functions.incStat5", of(() -> Functions.incStat(q, skill, 100, 4, true)), q, skill, 100, 4, true);
                call("Functions.incStat", of(() -> Functions.incStat(q, skill, 4000, 100)), q, skill, 4000, 100);
            }
            call("Cache.store", of(() -> q.getCache().store("freezexp", false)), q, "freezexp", false);
            for (int quest : new int[] {-1, 0, 1, 17, 49, 50, 200}) {
                call("Functions.getQuestStage", () -> Functions.getQuestStage(q, quest), q, quest);
                for (int stage : new int[] {0, 1, 5, -1, -2}) {
                    call("quest.set", of(() -> q.engine().setQuestStage(quest, stage)), q, quest, stage);
                    call("Functions.getQuestStage", () -> Functions.getQuestStage(q, quest), q, quest);
                    call("Functions.atQuestStage", () -> Functions.atQuestStage(q, quest, stage), q, quest, stage);
                    call("Functions.atQuestStage", () -> Functions.atQuestStage(q, quest, 1), q, quest, 1);
                    call("Functions.atQuestStages", () -> Functions.atQuestStages(q, quest, 0, 5, -1), q, quest, new int[] {0, 5, -1});
                    call("Functions.atQuestStages", () -> Functions.atQuestStages(q, quest), q, quest, new int[] {});
                }
            }
            for (int points : new int[] {0, 1, 5, -3}) {
                call("Functions.incQP", of(() -> Functions.incQP(q, points, true)), q, points, true);
                call("Functions.incQP", of(() -> Functions.incQP(q, points, false)), q, points, false);
            }
            for (int[] at : new int[][] {{120, 650}, {121, 651}, {300, 500}, {0, 0}, {-1, -1}, {120, 1594}, {5000, 5000}, {133, 3500}}) {
                call("Functions.teleport", of(() -> Functions.teleport(q, at[0], at[1])), q, at[0], at[1]);
                call("Functions.displayTeleportBubble", of(() -> Functions.displayTeleportBubble(q, at[0], at[1], false)), q, at[0], at[1],
                        false);
                call("Functions.displayTeleportBubble", of(() -> Functions.displayTeleportBubble(q, at[0], at[1], true)), q, at[0], at[1],
                        true);
                Point to = new Point(at[0], at[1]);
                call("Functions.boundaryTeleport", of(() -> Functions.boundaryTeleport(q, to)), q, to);
            }
            call("Functions.teleport", of(() -> Functions.teleport(q, 120 + q.getIndex(), 650)), q, 120 + q.getIndex(), 650);
            for (Item item : new Item[] {new Item(10, 1), new Item(10, 5000), new Item(1, 1), new Item(1, 40), new Item(1263, 1),
                    new Item(11, 3, true)}) {
                call("Functions.canReceive", () -> Functions.canReceive(q, item), q, item);
                call("Functions.give", of(() -> Functions.give(q, item.getCatalogId(), item.getAmount())), q, item.getCatalogId(),
                        item.getAmount());
                call("Functions.thinkbubble", of(() -> Functions.thinkbubble(S, item)), item);
            }
            for (int[] held : new int[][] {{10, 1}, {10, 5001}, {10, 100000}, {1, 1}, {1, 3}, {1, 99}, {1263, 1}, {77, 0}, {77, 1}, {-1, 1}}) {
                call("RuneScript.ifheld", () -> RuneScript.ifheld(S, held[0], held[1]), held[0], held[1]);
                call("RuneScript.ifworn", () -> RuneScript.ifworn(S, held[0]), held[0]);
            }
            for (int[] give : new int[][] {{10, 7}, {1, 2}, {77, 1}, {2000000, 1}}) {
                call("RuneScript.give", of(() -> RuneScript.give(S, give[0], give[1])), give[0], give[1]);
            }
            for (int[] take : new int[][] {{10, 3}, {1, 1}, {1, 50}, {77, 1}, {10, 999999}, {2000000, 1}}) {
                call("RuneScript.remove", of(() -> RuneScript.remove(S, take[0], take[1])), take[0], take[1]);
            }
            // The inventory emptied behind the facade's back, so that what follows starts from the same pack whether
            // or not the calls above could be made.
            engine[who].inventory.clear();
            out.println("clearinv " + who);
            dump();
            for (int value : new int[] {-1, 0, 1, 7, 255, 256}) {
                call("RuneScript.setvar", of(() -> RuneScript.setvar(S, "vector_var", value)), "vector_var", value);
                call("RuneScript.ifvar", () -> RuneScript.ifvar(S, "vector_var", 7), "vector_var", 7);
                call("RuneScript.ifvar", () -> RuneScript.ifvar(S, "no_such_var", 0), "no_such_var", 0);
            }
            for (int chance : new int[] {-1, 0, 1, 64, 128, 254, 255, 256}) {
                for (int i = 0; i < 4; i++) {
                    call("RuneScript.ifrandom", () -> RuneScript.ifrandom(S, chance), chance);
                }
            }
            call("Functions.ifinterrupted", () -> Functions.ifinterrupted(S));
            for (int[] at : new int[][] {{120, 650}, {120, 1594}, {120, 2538}, {120, 3482}, {120, 0}}) {
                call("down", () -> {
                    Functions.teleport(q, at[0], at[1]);
                    RuneScript.changeleveldown(S);
                    return q.getX() + "," + q.getY();
                }, q, at[0], at[1]);
            }
            call("coord", () -> {
                RuneScript.setcoord(S, new Point(200, 600));
                RuneScript.setcoord(S, null);
                return "ok";
            });
            call("Functions.teleport", of(() -> Functions.teleport(q, 120 + q.getIndex(), 650)), q, 120 + q.getIndex(), 650);
            call("Detached.say", of(() -> Detached.say(q, "hello there")), q, "hello there");
            call("Detached.delay", of(() -> Detached.delay(3)), 3);
            call("Detached.ifnearvisnpc", () -> Detached.ifnearvisnpc(q, 11, 5), q, 11, 5);
        }
        owner = 0;
        out.println("owner 0");
        call("Functions.getCurrentLevel", () -> Functions.getCurrentLevel(null, 3), null, 3);
        call("Functions.getMaxLevel", () -> Functions.getMaxLevel(null, 3), null, 3);
    }

    static void npcs() {
        int[] ids = {0, 11, 95, 3, 65, 477, -1, 100000};
        int[][] tiles = {{122, 652}, {125, 648}, {119, 650}, {300, 500}, {0, 0}, {-1, 5}, {123, 1594}};
        List<Npc> made = new ArrayList<>();
        for (int id : ids) {
            for (int[] at : tiles) {
                call("Functions.addnpc4", () -> {
                    Npc n = Functions.addnpc(W, id, at[0], at[1]);
                    made.add(n);
                    return n;
                }, id, at[0], at[1]);
            }
            call("Functions.addnpc5", () -> Functions.addnpc(W, id, 124, 651, 3000), id, 124, 651, 3000);
            call("Functions.addnpc6", () -> Functions.addnpc(p[0], id, 121, 653, 2, 6000), p[0], id, 121, 653, 2, 6000);
            call("World.getNpcById", () -> W.getNpcById(id), id);
            call("World.getNpc", () -> W.getNpc(id, 100, 130, 640, 660), id, 100, 130, 640, 660);
            for (int who = 0; who < PLAYERS; who++) {
                Player q = p[who];
                for (int radius : new int[] {-1, 0, 1, 3, 8, 30}) {
                    call("Functions.ifnearvisnpc", () -> Functions.ifnearvisnpc(S, q, id, radius), q, id, radius);
                    call("Functions.lowestnearvisnpc", () -> Functions.lowestnearvisnpc(S, q, id, radius), q, id, radius);
                    call("Functions.zonefirstnearvisnpc", () -> Functions.zonefirstnearvisnpc(S, q, id, radius), q, id, radius);
                    call("Functions.ifnearvisnpcs", () -> Functions.ifnearvisnpc(S, q, radius, 95, id, 11), q, radius,
                            new int[] {95, id, 11});
                }
            }
            call("RuneScript.ifnearnpc", () -> RuneScript.ifnearnpc(S, id), id);
            call("RuneScript.ifnearvisnpc", () -> RuneScript.ifnearvisnpc(S, id), id);
            for (int i = 0; i < 4; i++) {
                call("tick", of(FunctionVectors::worldTick));
            }
        }
        for (int idx : new int[] {-1, 0, 1, 2, 5, 40, 3999, 4000, 100000}) {
            call("World.getNpcIndex", () -> W.getNpc(idx), idx);
        }
        for (int i = 0; i < made.size(); i++) {
            Npc n = made.get(i);
            if (n == null) {
                continue;
            }
            switch (i % 6) {
                case 0 -> call("Functions.delnpc", of(() -> Functions.delnpc(n, false)), n, false);
                case 1 -> call("Functions.delnpc", of(() -> Functions.delnpc(n, true)), n, true);
                case 2 -> call("Functions.changenpc", () -> Functions.changenpc(n, 11, false), n, 11, false);
                case 3 -> call("Functions.changenpc", () -> Functions.changenpc(n, 65, true), n, 65, true);
                case 4 -> call("World.hasNpc", () -> W.hasNpc(n), n);
                default -> call("Functions.npcYell", of(() -> Functions.npcYell(p[0], n, "Oi", "you there")), p[0], n, "Oi", "you there");
            }
            call("World.hasNpc", () -> W.hasNpc(n), n);
            if (i % 5 == 0) {
                call("Detached.npcsay", of(() -> Detached.npcsay(p[1], n, "one", "null", "two")), p[1], n, new String[] {"one", "null", "two"});
                call("near.delnpc", () -> {
                    boolean near = RuneScript.ifnearnpc(S, n.getID());
                    RuneScript.delnpc(S);
                    return near;
                }, n.getID());
                call("World.unregisterNpc", of(() -> W.unregisterNpc(n)), n);
            }
            call("tick", of(FunctionVectors::worldTick));
        }
        call("Functions.delnpc", of(() -> Functions.delnpc(null, false)), null, false);
        call("Functions.changenpc", () -> Functions.changenpc(null, 1, false), null, 1, false);
        call("World.hasNpc", () -> W.hasNpc(null), (Object) null);
        call("World.unregisterNpc", of(() -> W.unregisterNpc(null)), (Object) null);
        call("Detached.npcsay", of(() -> Detached.npcsay(p[1], null, "one")), p[1], null, new String[] {"one"});
        for (int i = 0; i < 12; i++) {
            call("tick", of(FunctionVectors::worldTick));
        }
    }

    static GameObject at(int x, int y) {
        fastrsc.server.model.WorldObject o = world.sceneryChanges.sceneryAt(x, y);
        return o == null ? null : W.gameObject(o);
    }

    static final int[][] TILES = {{126, 655}, {127, 655}, {128, 656}, {300, 510}};

    static void scenery() {
        int[][] tiles = TILES;
        int[] ids = {1, 0, 97, 4, 1200, 5};
        int step = 0;
        for (int id : ids) {
            for (int[] at : tiles) {
                for (int time : new int[] {0, 1200, 3000}) {
                    GameObjectLoc loc = new GameObjectLoc(id, at[0], at[1], step % 8, 0);
                    call("Functions.addloc", of(() -> Functions.addloc(W, loc, time)), loc, time);
                    step++;
                    call("tick", of(FunctionVectors::worldTick));
                }
                GameObject o = at(at[0], at[1]);
                if (o == null) {
                    continue;
                }
                call("Functions.isObject", () -> Functions.isObject(o, id), o, id);
                call("Functions.isObject", () -> Functions.isObject(o, 5), o, 5);
                switch (step % 4) {
                    case 0 -> call("Functions.delloc", of(() -> Functions.delloc(o)), o);
                    case 1 -> call("Functions.changeloc", of(() -> Functions.changeloc(o, 1800, 97)), o, 1800, 97);
                    case 2 -> call("World.unregisterGameObject", of(() -> W.unregisterGameObject(o)), o);
                    default -> call("World.delayedRemoveObject", of(() -> W.delayedRemoveObject(o, 1200)), o, 1200);
                }
                GameObjectLoc again = new GameObjectLoc(id, at[0], at[1], 2, 0);
                call("World.delayedSpawnObject", of(() -> W.delayedSpawnObject(again, 2400)), again, 2400);
                call("World.delayedSpawnObject3", of(() -> W.delayedSpawnObject(again, 600, true)), again, 600, true);
                for (int i = 0; i < 6; i++) {
                    call("tick", of(FunctionVectors::worldTick));
                }
            }
        }
        call("Functions.delloc", of(() -> Functions.delloc(null)), (Object) null);
        call("Functions.isObject", () -> Functions.isObject(null, 1), null, 1);
    }

    static void worldMembers() {
        call("World.countPlayers", () -> W.countPlayers());
        call("World.getPlayers", () -> W.getPlayers());
        for (long hash : new long[] {499, 500, 501, 502, 503, 0, -1}) {
            call("World.getPlayer", () -> W.getPlayer(hash), hash);
        }
        for (int pid : new int[] {-1, 0, 1, 2, 3, 50}) {
            for (int exclude : new int[] {-1, 0, 1, 2}) {
                call("World.getNextPlayer", () -> W.getNextPlayer(pid, exclude), pid, exclude);
            }
        }
        for (int i = 0; i < 30; i++) {
            call("World.getRandomPlayer", () -> W.getRandomPlayer(S));
        }
        for (int x : new int[] {-1, 0, 1, 500, 943, 944, 1007, 1008}) {
            for (int y : new int[] {-1, 0, 500, 943, 944, 3775, 3776, 5000}) {
                call("World.withinWorld", () -> W.withinWorld(x, y), x, y);
            }
        }
        for (int id : new int[] {-1, 0, 10, 1289, 1290, 1400, 2000, 100000}) {
            call("World.canYield", () -> W.canYield(new Item(id, 1)), new Item(id, 1));
        }
        call("World.events", () -> W.EVENT + " " + W.EVENT_X + " " + W.EVENT_Y + " " + W.EVENT_COMBAT_MIN + " " + W.EVENT_COMBAT_MAX + " "
                + W.membersWildStart + " " + W.membersWildMax + " " + W.godSpellsStart + " " + W.godSpellsMax + " " + W.eventChestRadius);
        call("World.setEvents", () -> {
            W.EVENT = true;
            W.EVENT_X = 5;
            W.EVENT_Y = 6;
            W.EVENT_COMBAT_MIN = 7;
            W.EVENT_COMBAT_MAX = 8;
            W.membersWildStart = 9;
            W.membersWildMax = 10;
            W.godSpellsStart = 11;
            W.godSpellsMax = 12;
            W.eventChestRadius = 13;
            return W.EVENT + " " + W.EVENT_X + " " + W.EVENT_Y + " " + W.EVENT_COMBAT_MIN + " " + W.EVENT_COMBAT_MAX + " "
                    + W.membersWildStart + " " + W.membersWildMax + " " + W.godSpellsStart + " " + W.godSpellsMax + " " + W.eventChestRadius;
        });
        for (String s : new String[] {"", "hello", "The server restarts soon"}) {
            call("World.sendWorldAnnouncement", of(() -> W.sendWorldAnnouncement(s)), s);
        }
    }

    /**
     * The library's objects as content prints and compares them, the dates in a zone set here (the Rust run's
     * {@code zone.set}, by the zone's rules there), and the custom events, the sleep words, the bank's quick open, the
     * spells' runes, the names and the reloads. A global message is left out: the generator's world has no server to
     * queue it.
     */
    static void facade5() {
        for (int k = 0; k < PLAYERS; k++) {
            Player q = p[k];
            call("ClientLimitations.toString", () -> q.getClientLimitations().toString(), q);
            call("Object.toString", () -> String.valueOf((Object) q), q);
            for (int j = 0; j < PLAYERS; j++) {
                Player r = p[j];
                call("Object.equals", () -> ((Object) q).equals(r), q, r);
            }
            call("Object.equals", () -> ((Object) q).equals(null), q, null);
            call("Object.equals", () -> ((Object) q).equals(new Point(q.getX(), q.getY())), q, new Point(q.getX(), q.getY()));
            for (int f = 0; f < 16; f++) {
                boolean a = (f & 8) != 0, b = (f & 4) != 0, c = (f & 2) != 0, d = (f & 1) != 0;
                call("Region.toString", () -> q.getRegion().toString(a, b, c, d), q, a, b, c, d);
            }
        }
        for (int[] at : new int[][] {{0, 0}, {120, 650}, {-3, 7}}) {
            Point pt = new Point(at[0], at[1]);
            call("Object.toString", () -> String.valueOf((Object) pt), pt);
            call("Object.equals", () -> ((Object) pt).equals(new Point(at[0], at[1])), pt, new Point(at[0], at[1]));
            call("Object.equals", () -> ((Object) pt).equals(new Point(at[0] + 1, at[1])), pt, new Point(at[0] + 1, at[1]));
            if (at[0] >= 0) {
                call("GroundItem.toString", () -> String.valueOf((Object) new fastrsc.content.api.model.entity.GroundItem(W, 10, at[0], at[1], 5,
                        null)), at[0], at[1]);
            }
        }
        long[] instants = {0L, 1_750_000_003_000L, 1_700_000_000_000L, -62_000_000_000_000L, 4_102_444_800_000L, -2_208_988_800_001L,
                1_711_846_799_999L, 1_711_846_800_000L, 1_729_990_799_999L, 1_729_990_800_000L, 1_000_000_000L, -1L};
        for (String zone : new String[] {"Europe/Amsterdam", "America/Sao_Paulo", "Asia/Kolkata", "GMT+05:30", "GMT"}) {
            call("zone.set", of(() -> java.util.TimeZone.setDefault(java.util.TimeZone.getTimeZone(zone))), zone);
            for (long t : instants) {
                call("Date.toString", () -> new java.util.Date(t).toString(), t);
                call("Object.toString.Date", () -> String.valueOf((Object) new java.util.Date(t)), t);
                call("DateFormat.format", () -> java.text.DateFormat.getInstance().format(t), t);
                call("DateFormat.format.Date", () -> java.text.DateFormat.getInstance().format(new java.util.Date(t)), t);
            }
        }
        call("DateFormat.format.int", () -> java.text.DateFormat.getInstance().format(86_400_000), 86_400_000);
        call("DateFormat.format.double", () -> java.text.DateFormat.getInstance().format(1.7e12), 1.7e12);
        call("DateFormat.format.string", () -> java.text.DateFormat.getInstance().format("1700000000000"), "1700000000000");
        call("DateFormat.format.null", () -> java.text.DateFormat.getInstance().format((Object) null));
        for (int id : new int[] {-1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 15, 16, 20, 33, 64, 65, 100, 1000}) {
            call("AppearanceRetroConverter.convert", () -> fastrsc.content.api.util.rsc.AppearanceRetroConverter.convert(id), id);
        }
        for (String name : new String[] {"", "admin", "Admin", "ADMIN", "mod", "Mod Bob", "jagex", "Jagex mod", "bob", "a d m i n", "owner",
                "staff", "x_admin"}) {
            call("AdminOnlyNames.holds", () -> fastrsc.server.login.AdminOnlyNames.holds(name), name);
        }
        String[] addresses = {"127.0.0.1", "10.0.0.1", "10.0.0.2", "192.168.1.5", "8.8.8.8", "8.8.4.4", "::1", "2001:db8::1", "2001:db8::2",
                "2001:db8:0:1::1", "not an address", ""};
        for (String a : addresses) {
            for (String b : addresses) {
                call("ClientAddresses.sameHold", () -> fastrsc.server.net.ClientAddresses.sameHold(a, b), a, b);
            }
            call("ClientAddresses.sameHold", () -> fastrsc.server.net.ClientAddresses.sameHold(a, null), a, null);
        }
        for (int i = 0; i < 4; i++) {
            call("RandomUsername.getRandomUnusedUsername", () -> fastrsc.content.api.util.RandomUsername.getRandomUnusedUsername(W.getServer()));
        }
        call("CaptchaGenerator.usingPrerenderedSleepwords", () -> fastrsc.content.api.util.rsc.CaptchaGenerator.usingPrerenderedSleepwords());
        call("CaptchaGenerator.usingPrerenderedSleepwordsSpecial",
                () -> fastrsc.content.api.util.rsc.CaptchaGenerator.usingPrerenderedSleepwordsSpecial());
        call("CaptchaGenerator.prerenderedSleepwordsSpecialSize",
                () -> fastrsc.content.api.util.rsc.CaptchaGenerator.prerenderedSleepwordsSpecialSize());
        call("Player.queuedSleepword", () -> p[0].queuedSleepword == null, p[0]);
        call("Player.queuedSleepwordSender", () -> p[0].queuedSleepwordSender, p[0]);
        call("Player.setQueuedSleepwordSender", of(() -> p[0].queuedSleepwordSender = p[1]), p[0], p[1]);
        call("Player.queuedSleepwordSender", () -> p[0].queuedSleepwordSender, p[0]);
        call("Player.setQueuedSleepwordSender", of(() -> p[0].queuedSleepwordSender = null), p[0], null);
        call("Player.queuedSleepwordSender", () -> p[0].queuedSleepwordSender, p[0]);
        call("Market.addPlayerCollectItemsTask", of(() -> W.getMarket().addPlayerCollectItemsTask(p[0])), p[0]);
        for (boolean auction : new boolean[] {false, true}) {
            call("Bank.quickFeature", of(() -> p[1].getBank().quickFeature(S, null, p[1], auction)), p[1], auction);
        }
        for (String spell : new String[] {"WIND_STRIKE", "LOW_LEVEL_ALCHEMY", "ENCHANT_LVL1_AMULET"}) {
            call("SpellHandler.checkAndRemoveRunes", () -> fastrsc.content.api.net.rsc.handlers.SpellHandler.checkAndRemoveRunes(p[2],
                    defs.getSpellDef(fastrsc.content.api.constants.Spells.valueOf(spell))), p[2], spell);
            call("SpellHandler.finalizeSpell", of(() -> fastrsc.content.api.net.rsc.handlers.SpellHandler.finalizeSpell(p[2],
                    defs.getSpellDef(fastrsc.content.api.constants.Spells.valueOf(spell)), "The spell works")), p[2], spell);
        }
        call("File.exists", () -> new java.io.File("/").exists(), "/");
        call("File.exists", () -> new java.io.File("/no-such-fastrsc-file").exists(), "/no-such-fastrsc-file");
        call("Server.refreshWebsocketSSLContext", of(() -> {
            try {
                W.getServer().refreshWebsocketSSLContext(p[0]);
            } catch (RuntimeException e) {
                throw e;
            } catch (Exception e) {
                throw new RuntimeException(e);
            }
        }), p[0]);
        java.util.ArrayList<Integer> items = new java.util.ArrayList<>(List.of(10, 11, 33));
        // The minute of the hour it is, so the drop is due at once.
        int now = (int) (W.getServer().wallTime() / 1000 % 3600 / 60);
        fastrsc.content.api.event.custom.HolidayDropEvent drop = new fastrsc.content.api.event.custom.HolidayDropEvent(W, 1, now, items);
        call("HolidayDropEvent.getMinute", () -> drop.getMinute());
        call("HolidayDropEvent.getLifeTime", () -> drop.getLifeTime());
        call("HolidayDropEvent.getElapsedHours", () -> drop.getElapsedHours());
        call("HolidayDropEvent.getLifeTimeLeft", () -> drop.getLifeTimeLeft());
        call("HolidayDropEvent.getItems", () -> drop.getItems());
        call("GameEventHandler.add.HolidayDropEvent", () -> handler().add(drop));
        for (int i = 0; i < 3; i++) {
            call("tick", of(FunctionVectors::worldTick));
        }
        call("HolidayDropEvent.getElapsedHours", () -> drop.getElapsedHours());
        call("HolidayDropEvent.getLifeTimeLeft", () -> drop.getLifeTimeLeft());
        for (int minute : new int[] {0, 5, 59, 60}) {
            fastrsc.content.api.event.custom.HolidayDropEvent later = new fastrsc.content.api.event.custom.HolidayDropEvent(W, 3, minute, items);
            call("HolidayDropEvent.getElapsedHours", () -> later.getElapsedHours(), minute);
            call("HolidayDropEvent.getLifeTimeLeft", () -> later.getLifeTimeLeft(), minute);
        }
        fastrsc.content.api.event.custom.HourlyNpcLootEvent hourly = new fastrsc.content.api.event.custom.HourlyNpcLootEvent(W, 2,
                "Chickens!", new Point(120, 648), 3, 5, 10, 100, 1);
        call("HourlyNpcLootEvent.getLocation", () -> hourly.getLocation());
        call("HourlyNpcLootEvent.getNpcId", () -> hourly.getNpcId());
        call("HourlyNpcLootEvent.getNpcAmount", () -> hourly.getNpcAmount());
        call("HourlyNpcLootEvent.getNpcLifetime", () -> hourly.getNpcLifetime());
        call("HourlyNpcLootEvent.getLifeTime", () -> hourly.getLifeTime());
        call("HourlyNpcLootEvent.getElapsedHours", () -> hourly.getElapsedHours());
        call("HourlyNpcLootEvent.getLifeTimeLeft", () -> hourly.getLifeTimeLeft());
        call("HourlyResetEvent.HourlyResetEvent", of(() -> new fastrsc.content.api.event.custom.HourlyResetEvent(W, 1, 5)));
        call("GameEventHandler.add.NpcLootEvent", () -> handler().add(new fastrsc.content.api.event.custom.NpcLootEvent(W,
                new Point(124, 652), 3, 6, 10, 100, 1)));
        for (int i = 0; i < 3; i++) {
            call("tick", of(FunctionVectors::worldTick));
        }
        call("World.getWorldLoader.loadWorld", of(() -> W.getWorldLoader().loadWorld()));
    }

    /**
     * The account commands' members for a target on another world, on a world that is alone: none is online elsewhere,
     * no account is known, no character is in the staff index, and the rename's part beyond the store is the server's.
     */
    static void accounts() {
        for (int group : new int[] {-1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12}) {
            call("Elsewhere.isDev", () -> fastrsc.content.api.util.Elsewhere.isDev(group), group);
        }
        for (String name : new String[] {"p1", "Big_Bob", "", null}) {
            call("Elsewhere.account", () -> fastrsc.content.api.util.Elsewhere.account(p[0], name), p[0], name);
            call("StoredWrites.heldElsewhere", () -> fastrsc.content.api.util.StoredWrites.heldElsewhere(p[0], name), p[0], name);
        }
        for (int id : new int[] {500, 0, -1}) {
            call("StoredWrites.move", () -> {
                String[] written = {"unanswered"};
                fastrsc.content.api.util.StoredWrites.move(p[0], id, new Point(130, 640), w -> written[0] = w.name());
                return written[0];
            }, p[0], id);
        }
        call("Elsewhere.tellOtherCharacters", of(() -> fastrsc.content.api.util.Elsewhere.tellOtherCharacters(p[0], "p1", List.of())),
                p[0], "p1");
        // Every rename names its character and its new name (Moderator.java:440, :471, :607, :639); the former name alone may
        // be null.
        String[][] names = {{"Old Name", "Bob", "Robert"}, {null, "Bob", "Robert"}, {"", "Bob", "Robert"}};
        for (int type = -1; type <= 6; type++) {
            for (String[] n : names) {
                int t = type;
                call("UsernameChange.rename", () -> fastrsc.content.api.util.UsernameChange.rename(7, n[0], n[1], n[2],
                        fastrsc.content.api.database.struct.UsernameChangeType.getById(t), 1_700_000_000L, "p0", "a reason").oldName(),
                        t, n[0], n[1], n[2]);
            }
        }
        call("UsernameChange.renamedHere", of(() -> fastrsc.content.api.util.UsernameChange.renamedHere(world,
                fastrsc.content.api.util.UsernameChange.rename(7, "Old Name", "Bob", "Robert",
                        fastrsc.content.api.database.struct.UsernameChangeType.VOLUNTARY, 1_700_000_000L, "p0", "a reason"))));
    }
}
