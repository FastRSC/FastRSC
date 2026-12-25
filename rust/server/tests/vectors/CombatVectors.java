import fastrsc.server.action.Actions;
import fastrsc.server.action.Movement;
import fastrsc.server.action.Triggers;
import fastrsc.server.combat.Combat;
import fastrsc.server.combat.Poison;
import fastrsc.server.event.GameEvent;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Party;
import fastrsc.server.model.player.Player;
import fastrsc.server.npc.NpcAi;
import fastrsc.server.npc.NpcDeath;
import fastrsc.server.npc.NpcStatRestore;
import fastrsc.server.npc.Pathing;
import fastrsc.server.player.Crowns;
import fastrsc.server.player.Experience;
import fastrsc.server.player.Items;
import fastrsc.server.player.Skulls;
import fastrsc.server.player.Walking;
import fastrsc.server.player.Xp;
import fastrsc.server.protocol.Generator;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.rng.Streams;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.spawn.NpcLoc;
import java.io.PrintStream;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.UUID;

/**
 * Runs a combat script against the Java server's own classes, with players and NPCs built directly in a world of the
 * data root, and writes what happened, which tests/combat.rs holds the Rust port to line by line: the formulas' rolls,
 * fights tick by tick, poison, dragon breath, projectiles, experience and its party shares, NPC deaths with their
 * drops, loot owners and respawns, and the tick's combat vacuum. Each tick's lines end with the streams drawn in it.
 *
 * <p>What the engine's other packages do at a combat seam is written as a line: a packet sent ({@code sent}), a
 * player's death ({@code death}), an item shattered ({@code shatter}).
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/CombatVectors.java run <data root>
 * rust/server/tests/vectors/combat-fights.script > rust/server/tests/vectors/combat-fights.txt}
 */
public final class CombatVectors {
    static final long SEED = 20260112L;
    static final long CLOCK_ORIGIN = 1_750_000_000_000L;
    static final int PLAYERS = 8;
    static final String[] CACHE_KEYS = {"ringofrecoil", "ringoflife", "skull_remaining", "last_skull", "poisoned", "occultcrown",
            "herbalistcrown", "bl_kbd_1346", "bl_ultra_1346"};
    static PrintStream out;
    static GameWorld world;
    static Walking walking;
    static Movement movement;
    static Actions actions;
    static NpcAi npcAi;
    static Combat combat;
    static NpcDeath npcDeath;
    static Experience experience;
    static Items items;
    static fastrsc.server.login.WorldEntry entry;
    static Player[] players;
    static boolean[] online;
    static Object formula;
    static Object osrs;
    static final Class<?> RETREATS;

    static {
        try {
            RETREATS = Class.forName("fastrsc.server.combat.NpcRetreats");
        } catch (ClassNotFoundException e) {
            throw new IllegalStateException(e);
        }
    }

    static ServerConfig config(Path dataRoot, String conf, Map<String, String> overrides) throws Exception {
        return ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(dataRoot.resolve(conf))
                .override(overrides), dataRoot, conf);
    }

    static Object field(Object o, String name) throws Exception {
        var f = o.getClass().getDeclaredField(name);
        f.setAccessible(true);
        return f.get(o);
    }

    static Object call(Object target, Class<?> c, String name, Object... args) {
        try {
            for (Method m : c.getDeclaredMethods()) {
                if (m.getName().equals(name) && m.getParameterCount() == args.length) {
                    m.setAccessible(true);
                    return m.invoke(target, args);
                }
            }
        } catch (java.lang.reflect.InvocationTargetException e) {
            throw (RuntimeException) e.getCause();
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
        throw new IllegalStateException(name);
    }

    static void build(Path dataRoot, String[] a) throws Exception {
        Map<String, String> overrides = new TreeMap<>();
        for (int i = 3; i < a.length; i++) {
            overrides.put(a[i].substring(0, a[i].indexOf('=')), a[i].substring(a[i].indexOf('=') + 1));
        }
        ServerConfig config = config(dataRoot, a[1], overrides);
        written.clear();
        world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(SEED), CLOCK_ORIGIN, config.game().gameTick());
        if (a[2].equals("1")) {
            world.populate();
        }
        walking = new Walking(world);
        movement = new Movement(world, walking, new Pathing(world));
        actions = new Actions(movement);
        players = new Player[PLAYERS];
        online = new boolean[PLAYERS];
        entry = new fastrsc.server.login.WorldEntry(world, new ViewUpdater(world));
        var c = Items.class.getDeclaredConstructor(GameWorld.class, fastrsc.server.login.WorldEntry.class);
        c.setAccessible(true);
        items = c.newInstance(world, entry);
        combat = new Combat(world, actions, new Combat.Gear() {
            public boolean equipped(Player p, int id) {
                return items.hasEquipped(p, id);
            }

            public int[] points(Player p) {
                Outbound.EquipmentStats s = entry.equipmentStats(p);
                return new int[] {s.aim(), s.power(), s.armour()};
            }

            public int weapon(Player p) {
                if (world.config.custom().wantEquipmentTab()) {
                    Item w = p.equipment[4];
                    return w == null ? -1 : w.id;
                }
                for (Item i : p.inventory) {
                    if (i.wielded && world.image.definitions().item(i.id).wornItemIndex() == 4) {
                        return i.id;
                    }
                }
                return -1;
            }
        }, i -> players[i] != null && online[i] ? players[i] : null, false);
        formula = field(combat, "formula");
        osrs = field(combat, "osrs");
        npcAi = new NpcAi(world);
        npcAi.wire(movement, combat, actions::resetAll, new Crowns(world, items));
        world.crowns = new Crowns(world, items);
        experience = new Experience(world);
        NpcStatRestore statRestore = new NpcStatRestore(world);
        world.npcRespawned = statRestore::respawned;
        world.npcStatSet = statRestore::resyncStat;
        world.resetCombat = combat::resetCombatEvent;
        world.npcRetreat = npcAi::retreat;
        world.onlinePlayer = CombatVectors::onlineByHash;
        world.saveMaxSkill = (p, skill, level) -> {};
        world.globalChatEligible = p -> {};
        combat.shatter = (p, id) -> out.println("shatter " + p.username + " " + id);
        npcDeath = new NpcDeath(world, Triggers.none(world), experience, new NpcDeath.Players() {
            @Override
            public Player online(long usernameHash) {
                return onlineByHash(usernameHash);
            }

            @Override
            public boolean equipped(Player p, int id) {
                return items.hasEquipped(p, id);
            }

            @Override
            public Player offline(long usernameHash) {
                return new Player(fastrsc.server.login.Logins.hashToUsername(usernameHash), usernameHash, 18, 0);
            }

            @Override
            public boolean give(Player p, int id, int amount, boolean noted) {
                out.println("give " + p.username + " " + id + " " + amount + " " + noted);
                return true;
            }
        });
        combat.deaths = (killed, killer) -> {
            if (killed instanceof Npc n) {
                npcDeath.killedBy(n, killer);
            } else {
                out.println("death " + ((Player) killed).username + " by " + name(killer));
            }
        };
    }

    static Player onlineByHash(long hash) {
        for (int k = 0; k < PLAYERS; k++) {
            if (players[k] != null && online[k] && players[k].usernameHash == hash) {
                return players[k];
            }
        }
        return null;
    }

    static int n(String s) {
        return Integer.parseInt(s);
    }

    static boolean b(String s) {
        return s.equals("1");
    }

    static Player p(String s) {
        return players[n(s.charAt(0) == 'p' ? s.substring(1) : s)];
    }

    static Npc npc(String s) {
        return world.npcs[n(s.charAt(0) == 'n' ? s.substring(1) : s)];
    }

    static Mob mob(String s) {
        return s.equals("-") ? null : s.charAt(0) == 'p' ? p(s) : npc(s);
    }

    static String name(Mob m) {
        if (m == null) {
            return "-";
        }
        return m instanceof Player q ? q.username : "n" + ((Npc) m).index;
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

    interface Act {
        void run();
    }

    static String tried(Answer a) {
        try {
            return String.valueOf(a.get());
        } catch (RuntimeException e) {
            return "threw " + thrown(e);
        }
    }

    static void act(String what, Act a) {
        out.println(what + " " + tried(() -> {
            a.run();
            return "ok";
        }));
    }

    static String ints(int[] v) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < v.length; i++) {
            sb.append(i == 0 ? "" : ",").append(v[i]);
        }
        return sb.toString();
    }

    static String mobPart(Mob m) {
        String event = m.combatEvent == null ? "-" : m.combatEvent.running() ? "run" : "stopped";
        return " cs=" + m.combatState + " opp=" + name(m.opponent) + " last=" + name(m.lastOpponent) + " ce=" + event + " hm=" + m.hitsMade
                + " kt=" + m.killType + " dmg=" + (m.damageUpdate == Mob.NO_DAMAGE ? "-" : "" + m.damageUpdate) + " pois="
                + Poison.currentPower(m) + "/" + (m.poisonEvent != null) + " busy=" + m.busy + " removed=" + m.removed + " killed="
                + m.killed + " timer=" + m.combatTimer + " chat="
                + (m.chat == null ? "-" : m.chat.message() + "/" + name(m.chat.recipient())) + " proj="
                + (m.projectile == null ? "-" : name(m.projectile.victim()) + "/" + m.projectile.type());
    }

    static String playerLine(Player q) {
        StringBuilder sb = new StringBuilder(q.username + " at=" + q.x + "," + q.y + " lv=" + ints(q.level) + " max=" + ints(q.maxLevel)
                + " xp=");
        for (int i = 0; i < q.xp.length; i++) {
            sb.append(i == 0 ? "" : ",").append(q.xp[i]);
        }
        sb.append(" fat=" + q.fatigue + mobPart(q) + " skull=" + q.skulled() + " kills=" + q.npcKills + "/" + q.lastNpcKilledId + " pk="
                + q.openPkPoints + " app=" + q.appearanceChanged + " range=" + q.canRangeAgain + " cache=");
        for (String key : CACHE_KEYS) {
            if (q.cache.containsKey(key)) {
                sb.append(key).append('=').append(q.cache.get(key)).append(';');
            }
        }
        sb.append(" ev=");
        for (GameEvent e : world.events.playerEvents(q)) {
            sb.append(e.name()).append(';');
        }
        return sb.toString();
    }

    static String damagers(java.util.HashMap<UUID, long[]> map) {
        StringBuilder sb = new StringBuilder();
        for (Map.Entry<UUID, long[]> e : map.entrySet()) {
            sb.append(e.getKey().getLeastSignificantBits()).append(':').append(e.getValue()[0]).append(';');
        }
        return sb.toString();
    }

    static String npcLine(Npc x) {
        return "n" + x.index + " id=" + x.id + " at=" + x.x + "," + x.y + " lv=" + ints(x.level) + " state=" + x.state + " target="
                + name(x.target) + mobPart(x) + " resp=" + x.respawning + " exec=" + x.executedAggroScript + " cd=" + damagers(x.combatDamagers)
                + " rd=" + damagers(x.rangeDamagers) + " md=" + damagers(x.mageDamagers);
    }

    static void groundLines() {
        TreeMap<Long, List<GroundItem>> tiles = new TreeMap<>();
        world.ground.forEachTile((key, list) -> {
            if (!list.isEmpty()) {
                tiles.put(((long) list.get(0).x << 32) | list.get(0).y, new ArrayList<>(list));
            }
        });
        for (List<GroundItem> list : tiles.values()) {
            StringBuilder sb = new StringBuilder("ground " + list.get(0).x + "," + list.get(0).y);
            for (GroundItem g : list) {
                sb.append(' ').append(g.id).append('x').append(g.amount).append(g.noted ? "n" : "").append('@').append(g.owner)
                        .append(g.npcDrop ? "d" : "");
            }
            out.println(sb);
        }
    }

    static void eventLines() {
        StringBuilder sb = new StringBuilder("events");
        for (GameEvent e : world.events.tracked()) {
            sb.append(' ').append(e.name().replace(' ', '_')).append(':').append(e.ticksBeforeRun()).append(e.running() ? "" : "!");
        }
        out.println(sb);
    }

    static void rngLines() {
        for (Streams.Row r : world.streams.drawn(true)) {
            out.println("rng " + r.purpose() + " " + r.owner() + " " + r.counter());
        }
    }

    /** Each mob's line where it differs from the last one written for it in this world, then the streams drawn. */
    static void dump() {
        for (Player q : players) {
            if (q != null) {
                changed(q.username, playerLine(q));
            }
        }
        for (int i = 0; i < world.npcCount; i++) {
            if (world.npcs[i] != null) {
                changed("n" + i, npcLine(world.npcs[i]));
            }
        }
        rngLines();
    }

    static final Map<String, String> written = new java.util.HashMap<>();

    static void changed(String who, String line) {
        if (!line.equals(written.put(who, line))) {
            out.println(line);
        }
    }

    static void clear(Mob m) {
        m.hasMoved = false;
        m.spriteChanged = false;
        m.damageUpdate = Mob.NO_DAMAGE;
        m.chat = null;
        m.projectile = null;
    }

    static void tick(boolean ai) {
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
            } catch (RuntimeException e) {
                out.println(q.username + " threw " + thrown(e));
            }
        }
        if (ai) {
            npcAi.process();
        }
        world.events.runNonPlayer();
        world.events.cleanup();
        // The combat vacuum (GameServer's phase 10).
        for (int i = 0; i < world.npcCount; i++) {
            Npc x = world.npcs[i];
            if (x != null && x.combatEvent != null && !x.combatEvent.running() && x.opponent != null) {
                out.println("vacuum n" + x.index);
                if (x.level[Npc.HITS] <= 0) {
                    npcDeath.killedBy(x, x.opponent);
                }
                combat.resetCombatEvent(x);
            }
        }
        dump();
        for (Player q : players) {
            if (q != null) {
                clear(q);
                q.teleporting = false;
                q.appearanceChanged = false;
            }
        }
        for (int i = 0; i < world.npcCount; i++) {
            if (world.npcs[i] != null) {
                clear(world.npcs[i]);
            }
        }
        world.advanceTick();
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
                q.loggedIn = true;
                java.util.Arrays.fill(q.level, 1);
                java.util.Arrays.fill(q.maxLevel, 1);
                q.level[3] = 10;
                q.maxLevel[3] = 10;
                q.xp[3] = 4616;
                var restore = fastrsc.server.player.PlayerStatRestore.class.getDeclaredConstructor(GameWorld.class, Player.class,
                        fastrsc.server.login.SkillTable.class);
                restore.setAccessible(true);
                q.statRestore = restore.newInstance(world, q, fastrsc.server.login.SkillTable.of(world.config));
                q.out.plain(fastrsc.server.protocol.Codecs.Framing.values()[0], new Generator() {
                    public int opcode(Outbound p) {
                        return -1;
                    }

                    public boolean write(Outbound p, Outbox o) {
                        return false;
                    }

                    @Override
                    public void send(Outbound p, Outbox o) {
                        String s = p.toString();
                        int at = s.indexOf('[');
                        String kind = at < 0 ? s : s.substring(0, at);
                        boolean whole = kind.equals("ServerMessage") || kind.equals("PlaySound") || kind.equals("Stat")
                                || kind.equals("Fatigue") || kind.equals("ExperienceChange") || kind.equals("NpcKills")
                                || kind.equals("OpenPkPoints") || kind.equals("WorldInfo");
                        out.println("sent " + q.username + " " + (whole ? s : kind));
                    }
                });
                world.regions.moved(q);
                players[k] = q;
                online[k] = true;
            }
            case "offline" -> online[n(a[1])] = false;
            case "place" -> {
                Mob m = mob(a[1]);
                m.x = n(a[2]);
                m.y = n(a[3]);
                if (m instanceof Player q) {
                    world.regions.moved(q);
                } else {
                    world.regions.moved((Npc) m);
                }
            }
            case "stat" -> {
                Player q = p(a[1]);
                q.level[n(a[2])] = n(a[3]);
                q.maxLevel[n(a[2])] = n(a[4]);
                q.xp[n(a[2])] = Long.parseLong(a[5]);
            }
            case "nstat" -> npc(a[1]).level[n(a[2])] = n(a[3]);
            case "style" -> p(a[1]).combatStyle = n(a[2]);
            case "pray" -> p(a[1]).prayers[n(a[2])] = b(a[3]);
            case "fatigue" -> p(a[1]).fatigue = n(a[2]);
            case "ip" -> p(a[1]).loginIp = a[2];
            case "iron" -> p(a[1]).ironMan = n(a[2]);
            case "busy" -> mob(a[1]).busy = b(a[2]);
            case "cache" -> p(a[1]).cache.put(a[2], b(a[3]));
            case "cacheint" -> p(a[1]).cache.put(a[2], n(a[3]));
            case "quest" -> p(a[1]).quests.put(n(a[2]), n(a[3]));
            case "wear" -> {
                Player q = p(a[1]);
                int id = n(a[2]);
                if (world.config.custom().wantEquipmentTab()) {
                    q.equipment[world.image.definitions().item(id).wornItemIndex()] = new Item(id, 1, false, true);
                } else {
                    q.inventory.add(q.inventory.size(), new Item(id, 1, false, true));
                }
            }
            case "inv" -> {
                Player q = p(a[1]);
                q.inventory.add(q.inventory.size(), new Item(n(a[2]), n(a[3]), b(a[4]), false));
            }
            case "party" -> {
                Party party = new Party();
                for (int i = 1; i < a.length; i++) {
                    Player q = p(a[i]);
                    Party.Member m = new Party.Member(q.username);
                    m.player = q;
                    party.members.add(m);
                    q.party = party;
                }
            }
            case "npc" -> {
                int x = n(a[2]);
                int y = n(a[3]);
                int r = n(a[4]);
                Npc s = world.registerNpc(new NpcLoc(n(a[1]), x, y, x - r, x + r, y - r, y + r));
                out.println("npc " + s.index);
            }
            case "dmg" -> {
                Npc x = npc(a[1]);
                long hash = Long.parseLong(a[3]);
                switch (a[2]) {
                    case "m" -> x.addCombatDamage(hash, n(a[4]));
                    case "r" -> x.addRangeDamage(hash, n(a[4]));
                    default -> x.addMageDamage(hash, n(a[4]));
                }
            }
            case "psn" -> {
                Mob m = mob(a[1]);
                m.poisonDamage = n(a[2]);
                act("psn", () -> combat.poison.start(m));
            }
            case "cure" -> Poison.cure(mob(a[1]));
            case "fight" -> act("fight", () -> combat.startCombat(mob(a[1]), mob(a[2])));
            case "duel" -> act("duel", () -> combat.startDuelFight(p(a[1]), p(a[2])));
            case "reset" -> act("reset", () -> combat.resetCombatEvent(mob(a[1])));
            case "fire" -> act("fire", () -> combat.projectiles.fire(mob(a[1]), mob(a[2]), n(a[3]), n(a[4]), b(a[5])));
            case "nrange" -> act("nrange", () -> {
                Npc x = npc(a[1]);
                combat.npcRanging.start(x, combat.npcRanging.event(x, mob(a[2])));
            });
            case "breath" -> act("breath", () -> combat.breatheAtShooter(p(a[1]), npc(a[2])));
            case "kill" -> act("kill", () -> npcDeath.killedBy(npc(a[1]), mob(a[2])));
            case "pdmg" -> act("pdmg", () -> combat.damage(p(a[1]), n(a[2])));
            case "ndmg" -> act("ndmg", () -> combat.damage(npc(a[1]), n(a[2])));
            case "xp" -> act("xp", () -> experience.award(p(a[1]), n(a[2]), n(a[3]), b(a[4]), b(a[5])));
            case "xpq" -> act("xpq", () -> experience.awardQuest(p(a[1]), n(a[2]), n(a[3]), b(a[4])));
            case "xpd" -> act("xpd",
                    () -> experience.award(p(a[1]), new int[] {n(a[3]), n(a[4]), n(a[5]), n(a[6])}, n(a[2]), b(a[7])));
            case "setxp" -> act("setxp", () -> experience.setExperience(p(a[1]), n(a[2]), Long.parseLong(a[3])));
            case "setlevel" -> act("setlevel", () -> Experience.setLevel(world, p(a[1]), n(a[2]), n(a[3]), b(a[4])));
            case "skull" -> act("skull", () -> Skulls.setSkulledOn(world, p(a[1]), p(a[2])));
            case "unskull" -> Skulls.removeSkull(p(a[1]));
            case "melee" -> {
                StringBuilder sb = new StringBuilder("melee");
                for (int i = 0; i < n(a[3]); i++) {
                    sb.append(' ').append(tried(() -> world.config.game().osrsCombatMelee()
                            ? call(osrs, osrs.getClass(), "meleeDamage", mob(a[1]), mob(a[2]))
                            : call(formula, formula.getClass(), "doMeleeDamage", mob(a[1]), mob(a[2]))));
                }
                out.println(sb);
                rngLines();
            }
            case "ranged" -> {
                StringBuilder sb = new StringBuilder("ranged");
                for (int i = 0; i < n(a[6]); i++) {
                    sb.append(' ').append(tried(() -> combat.rangedDamage(mob(a[1]), n(a[2]), n(a[3]), mob(a[4]), b(a[5]))));
                }
                out.println(sb);
                rngLines();
            }
            case "retreats" -> {
                StringBuilder sb = new StringBuilder("retreats");
                Npc x = npc(a[1]);
                int hits = x.level[Npc.HITS];
                for (int h = hits; h >= 0; h--) {
                    x.level[Npc.HITS] = h;
                    sb.append(' ').append(tried(() -> call(null, RETREATS,
                            "shouldRetreat", world, x)));
                }
                x.level[Npc.HITS] = hits;
                out.println(sb);
            }
            case "xptab" -> {
                long[] values = {0, 1, 200, -1, Integer.MAX_VALUE, Integer.MIN_VALUE, 0xFFFF_FFFFL, 0x1_0000_0000L, Long.MAX_VALUE,
                        Long.MAX_VALUE - 5, 2_000_000_000L, -2_000_000_000L, 4_000_000_000L};
                long[] deltas = {0, 1, -1, 400, Integer.MAX_VALUE, Integer.MIN_VALUE, 2_000_000_000L};
                for (long v : values) {
                    StringBuilder sb = new StringBuilder("xptab " + v);
                    for (boolean u : new boolean[] {false, true}) {
                        sb.append(" set=" + Xp.set(u, v) + " from=" + Xp.fromInt(u, (int) v) + " loaded=" + Xp.loaded(u, Math.abs(v)));
                        for (long d : deltas) {
                            sb.append(" " + Xp.add(u, Xp.set(u, v), d));
                        }
                    }
                    long held = Xp.set(true, v);
                    sb.append(" int=" + Xp.asInt(held) + " auth=" + Xp.authenticWire(held) + " custom=" + Xp.customWire(held) + " stored="
                            + Xp.stored((int) v));
                    out.println(sb);
                }
            }
            case "tick" -> {
                for (int i = 0; i < (a.length > 1 ? n(a[1]) : 1); i++) {
                    out.println("tick " + world.tick());
                    tick(a.length > 2 && b(a[2]));
                }
            }
            case "attack" -> {
                // Default.onAttackNpc and onAttackPlayer, as the core's triggers queue them.
                var triggers = new fastrsc.server.action.CoreTriggers(world, combat, items, Map.of());
                Mob target = mob(a[2]);
                out.println("attack " + tried(() -> triggers.handle(
                        target instanceof Npc ? Triggers.Trigger.ATTACK_NPC : Triggers.Trigger.ATTACK_PLAYER, p(a[1]), target)));
            }
            case "stopfight" -> {
                // A fight's event stopped under its mobs, which keep each other: what the tick's vacuum finds.
                if (mob(a[1]).combatEvent != null) {
                    mob(a[1]).combatEvent.stop();
                }
            }
            case "rng" -> rngLines();
            case "state" -> dump();
            case "ground" -> groundLines();
            case "events" -> eventLines();
            default -> throw new IllegalArgumentException(String.join(" ", a));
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
        for (String line : Files.readAllLines(Path.of(args[2]))) {
            if (line.isEmpty() || line.startsWith("#")) {
                continue;
            }
            out.println("> " + line);
            exec(dataRoot, line.split(" "));
        }
        out.flush();
        System.exit(0);
    }
}
