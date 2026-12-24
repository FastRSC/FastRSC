import fastrsc.server.feed.EngineWire;
import fastrsc.server.feed.FeedRecorder;
import fastrsc.server.login.Logins;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Party;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.EngineFrames;
import fastrsc.server.persist.GameLogRow;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.spawn.NpcLoc;
import fastrsc.world.spawn.SceneryLoc;
import java.io.OutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.TreeMap;

/**
 * Runs a world script against the Java server's own classes, the world's recorder made for the hosted engine alone
 * ({@code FeedRecorder.forEngine}), and writes each tick's WORLD section ({@code EngineWire}): its delta and, for a full
 * sample, its snapshot, which tests/engine_wire.rs holds the Rust port to. A deliberate deviation (design §2,
 * D-hosted-engine).
 *
 * <p>{@code java -cp <server jar> rust/server/tests/vectors/EngineWireVectors.java run <data root> <script> > <out>};
 * {@code fuzz <data root> <kind> <seed> <ticks>} writes a script, {@code kind} one of mixed, tab. Both files are kept
 * gzipped under tests/vectors/engine; the view's scripts (tests/vectors/view) run here too.
 *
 * <p>The steps are ViewVectors.java's, the view's own ({@code check}, {@code seed}) doing nothing, each player put in
 * the world's list at its index as it comes and out of it when gone; and {@code login <k> <x> <y>}, a player whose
 * username hash is its name's; {@code say <k> <text>}, {@code pm <k> <to> <text>} and {@code global <k> <text>}, game
 * log rows of chat; {@code clan <k> <clan> <text>}; {@code party <share> <k,...>} (the first the leader, sharing loot
 * when {@code share} is 1) and {@code unparty <k>}; {@code wield <k> <id> <amount>} (into the inventory, or onto the
 * equipment at the item's wield position on a world with the tab); {@code killer <slot> <k|-> <k|->} and
 * {@code restack <slot> <amount>}; {@code npckill <index>} and {@code npcback <index>} (the world's removal and its
 * respawn now); {@code full} (the next sample full) and {@code feedchat <0|1>}. Every 50th tick's sample is full too.
 *
 * <p>The output: {@code <tick> d <hex>} for a delta, {@code <tick> s <hex>} for a snapshot, {@code <tick> -} for
 * neither.
 */
public final class EngineWireVectors {
    static final long SEED = 20260112L;
    static final long CLOCK_ORIGIN = 1_750_000_000_000L;
    static final int PLAYERS = 320;
    static final int SLOTS = 64;
    static PrintStream out;
    static GameWorld world;
    static FeedRecorder feed;
    static EngineWire wire;
    static Player[] players;
    /** The world's list in join order: whom a game log row's name finds. */
    static List<Player> joined;
    static GroundItem[] items;
    static WorldObject[] objects;
    static int tick;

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
        players = new Player[PLAYERS];
        joined = new ArrayList<>();
        items = new GroundItem[SLOTS];
        objects = new WorldObject[SLOTS];
        tick = 0;
        world.onlinePlayer = hash -> {
            for (Player q : joined) {
                if (q.usernameHash == hash) {
                    return q;
                }
            }
            return null;
        };
        wire = new EngineWire();
        feed = FeedRecorder.forEngine(world, wire, line -> {});
        world.feed = feed;
        world.gameLogs.tap = feed::logged;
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

    static Npc npc(String s) {
        int i = n(s);
        return i >= 0 && i < world.npcCount ? world.npcs[i] : null;
    }

    /** {@code p<k>}, {@code n<index>} or {@code -}. */
    static Mob mob(String s) {
        if (s.equals("-")) {
            return null;
        }
        return s.charAt(0) == 'p' ? p(s.substring(1)) : npc(s.substring(1));
    }

    static String hex(byte[] bytes) {
        return HexFormat.of().formatHex(bytes);
    }

    /** A new player at index {@code k} of the hash, in the world's list. */
    static void enter(int k, long hash, int x, int y) {
        Player q = new Player("p" + k, hash, 18, 14);
        q.index = k;
        q.x = x;
        q.y = y;
        q.loggedIn = true;
        world.regions.moved(q);
        if (players[k] != null) {
            joined.remove(players[k]);
        }
        joined.add(q);
        players[k] = q;
    }

    static void exec(Path dataRoot, String[] a) throws Exception {
        switch (a[0]) {
            case "world" -> build(dataRoot, a);
            case "check", "seed" -> {}
            case "player" -> enter(n(a[1]), 500 + n(a[1]), n(a[3]), n(a[4]));
            case "login" -> enter(n(a[1]), Logins.usernameToHash("p" + a[1]), n(a[2]), n(a[3]));
            case "move", "tele" -> {
                Player q = p(a[1]);
                if (q != null) {
                    q.x = n(a[2]);
                    q.y = n(a[3]);
                    if (a[0].equals("move")) {
                        q.hasMoved = true;
                    } else {
                        q.teleporting = true;
                    }
                    world.regions.moved(q);
                }
            }
            case "sprite" -> {
                Player q = p(a[1]);
                if (q != null) {
                    q.sprite = n(a[2]);
                    q.spriteChanged = true;
                }
            }
            case "logout" -> {
                if (p(a[1]) != null) {
                    p(a[1]).loggedIn = false;
                }
            }
            case "unreg" -> {
                if (p(a[1]) != null) {
                    p(a[1]).unregistering = b(a[2]);
                }
            }
            case "gone" -> {
                Player q = p(a[1]);
                if (q != null) {
                    joined.remove(q);
                    world.regions.remove(q);
                    q.index = -1;
                    players[n(a[1])] = null;
                }
            }
            case "look" -> {
                Player q = p(a[1]);
                if (q != null) {
                    q.appearanceId = n(a[2]);
                    String[] worn = a[3].split(",");
                    for (int i = 0; i < q.wornItems.length; i++) {
                        q.wornItems[i] = n(worn[i]);
                    }
                    q.hairColour = n(a[4]);
                    q.topColour = n(a[5]);
                    q.trouserColour = n(a[6]);
                    q.skinColour = n(a[7]);
                    q.appearanceChanged = true;
                }
            }
            case "stats" -> {
                Player q = p(a[1]);
                if (q != null) {
                    for (int i = 0; i < q.level.length; i++) {
                        q.level[i] = (n(a[2]) + i * 7) % 99 + 1;
                        q.maxLevel[i] = q.level[i];
                    }
                }
            }
            case "chat" -> {
                Player q = p(a[1]);
                if (q != null) {
                    q.chat = new Mob.ChatLine(a[2], mob(a[3]), b(a[4]), !b(a[5]));
                    q.pluginChat = b(a[5]);
                }
            }
            case "bubble" -> {
                if (p(a[1]) != null) {
                    p(a[1]).actionBubble = n(a[2]);
                }
            }
            case "damage" -> {
                if (p(a[1]) != null) {
                    p(a[1]).damageUpdate = n(a[2]);
                }
            }
            case "hp" -> {
                if (p(a[1]) != null) {
                    p(a[1]).hpUpdate = p(a[1]).index;
                }
            }
            case "shot" -> {
                Player q = p(a[1]);
                Mob victim = mob(a[2]);
                if (q != null && victim != null) {
                    q.projectile = new Mob.Projectile(victim, n(a[3]));
                }
            }
            case "fight" -> {
                Player q = p(a[1]);
                Mob other = mob(a[2]);
                if (q != null && other != null) {
                    q.opponent = other;
                    q.sprite = n(a[3]);
                    q.spriteChanged = true;
                }
            }
            case "unfight" -> {
                Player q = p(a[1]);
                if (q != null) {
                    q.opponent = null;
                    q.sprite = n(a[2]);
                    q.spriteChanged = true;
                }
            }
            case "group" -> {
                if (p(a[1]) != null) {
                    p(a[1]).groupId = n(a[2]);
                }
            }
            case "cache" -> {
                if (p(a[1]) != null) {
                    if (a[3].equals("b")) {
                        p(a[1]).cache.put(a[2], b(a[4]));
                    } else {
                        p(a[1]).cache.put(a[2], n(a[4]));
                    }
                }
            }
            case "privacy" -> {
                if (p(a[1]) != null) {
                    p(a[1]).privacy[0] = n(a[2]);
                }
            }
            case "friend" -> {
                if (p(a[1]) != null) {
                    p(a[1]).friends.put(500L + n(a[2]), "p" + a[2]);
                }
            }
            case "ignore" -> {
                Player q = p(a[1]);
                if (q != null && !q.ignores.contains(500L + n(a[2]))) {
                    q.ignores.add(q.ignores.size(), 500L + n(a[2]));
                }
            }
            case "ironman" -> {
                if (p(a[1]) != null) {
                    p(a[1]).ironMan = n(a[2]);
                }
            }
            case "changing" -> {
                if (p(a[1]) != null) {
                    p(a[1]).changingAppearance = b(a[2]);
                }
            }
            case "icon" -> {
                if (p(a[1]) != null) {
                    p(a[1]).preferredIcon = n(a[2]);
                }
            }
            case "npcmove", "npctele" -> {
                Npc s = npc(a[1]);
                if (s != null) {
                    s.x = n(a[2]);
                    s.y = n(a[3]);
                    if (a[0].equals("npcmove")) {
                        s.hasMoved = true;
                    } else {
                        s.teleporting = true;
                    }
                    world.regions.moved(s);
                }
            }
            case "npcsprite" -> {
                Npc s = npc(a[1]);
                if (s != null) {
                    s.sprite = n(a[2]);
                    s.spriteChanged = true;
                }
            }
            case "npcchat" -> {
                if (npc(a[1]) != null) {
                    npc(a[1]).chat = Mob.ChatLine.said(a[2], mob(a[3]));
                }
            }
            case "npcdamage" -> {
                Npc s = npc(a[1]);
                if (s != null) {
                    s.damageUpdate = n(a[2]);
                    s.level[Npc.HITS] = Math.max(0, s.level[Npc.HITS] - Math.max(0, n(a[2])));
                }
            }
            case "npcshot" -> {
                Npc s = npc(a[1]);
                Mob victim = mob(a[2]);
                if (s != null && victim != null) {
                    s.projectile = new Mob.Projectile(victim, n(a[3]));
                }
            }
            case "npcfight" -> {
                Npc s = npc(a[1]);
                Mob other = mob(a[2]);
                if (s != null && other != null) {
                    s.opponent = other;
                    s.sprite = n(a[3]);
                    s.spriteChanged = true;
                }
            }
            case "npcunfight" -> {
                Npc s = npc(a[1]);
                if (s != null) {
                    s.opponent = null;
                    s.sprite = n(a[2]);
                    s.spriteChanged = true;
                }
            }
            case "npcrespawn" -> {
                if (npc(a[1]) != null) {
                    npc(a[1]).respawning = b(a[2]);
                }
            }
            case "npcgone" -> {
                if (npc(a[1]) != null) {
                    world.unregisterNpc(npc(a[1]));
                }
            }
            case "npcnew" -> {
                int x = n(a[2]);
                int y = n(a[3]);
                world.registerNpc(new NpcLoc(n(a[1]), x, y, x - 2, x + 2, y - 2, y + 2));
            }
            case "npckill" -> {
                if (npc(a[1]) != null) {
                    world.removeNpc(npc(a[1]));
                }
            }
            case "npcback" -> {
                if (npc(a[1]) != null) {
                    world.respawnNow(npc(a[1]));
                }
            }
            case "item" -> items[n(a[1])] = world.placeItem(n(a[2]), n(a[3]), b(a[4]), a[5].equals("-") ? null : p(a[5]), n(a[6]), n(a[7]));
            case "take" -> {
                GroundItem g = items[n(a[1])];
                if (g != null) {
                    world.unregisterItem(g);
                    items[n(a[1])] = null;
                }
            }
            case "killer" -> {
                GroundItem g = items[n(a[1])];
                if (g != null) {
                    g.killerHash = a[2].equals("-") || p(a[2]) == null ? -1 : p(a[2]).usernameHash;
                    g.killedByMob = a[3].equals("-") || p(a[3]) == null ? -1 : p(a[3]).usernameHash;
                }
            }
            case "restack" -> {
                GroundItem g = items[n(a[1])];
                if (g != null && !g.removed) {
                    g.amount = n(a[2]);
                    world.ground.touched(g);
                }
            }
            case "scenery" -> objects[n(a[1])] = world.sceneryChanges.register(new SceneryLoc(n(a[2]), n(a[3]), n(a[4]), n(a[5]), n(a[6])));
            case "rock" -> {
                WorldObject o = world.sceneryChanges.register(new SceneryLoc(98, n(a[2]), n(a[3]), 0, 0));
                o.permId = n(a[4]);
                objects[n(a[1])] = o;
            }
            case "unscenery" -> {
                WorldObject o = objects[n(a[1])];
                if (o != null && !o.removed()) {
                    world.sceneryChanges.unregister(o);
                }
                objects[n(a[1])] = null;
            }
            case "say" -> {
                Player q = p(a[1]);
                if (q != null) {
                    world.gameLog(GameLogRow.Table.CHAT_LOGS, q, null, q.username, a[2]);
                }
            }
            case "pm" -> {
                Player q = p(a[1]);
                if (q != null) {
                    world.gameLog(GameLogRow.Table.PRIVATE_MESSAGE_LOGS, q, null, q.username, a[3], a[2]);
                }
            }
            case "global" -> {
                Player q = p(a[1]);
                if (q != null) {
                    world.gameLog(GameLogRow.Table.PRIVATE_MESSAGE_LOGS, q, null, q.username, a[2], "Global$");
                }
            }
            case "clan" -> {
                if (p(a[1]) != null) {
                    feed.clanChat(p(a[1]), a[2], a[3]);
                }
            }
            case "party" -> {
                Party party = new Party();
                for (String k : a[2].split(",")) {
                    Player q = p(k);
                    if (q != null) {
                        Party.Member m = new Party.Member(q.username);
                        m.player = q;
                        party.members.add(m);
                        q.party = party;
                    }
                }
                if (!party.members.isEmpty()) {
                    party.leader = party.members.get(0);
                    party.leader.shareLoot = n(a[1]);
                }
            }
            case "unparty" -> {
                if (p(a[1]) != null) {
                    p(a[1]).party = null;
                }
            }
            case "wield" -> {
                Player q = p(a[1]);
                if (q != null) {
                    Item it = new Item(n(a[2]), n(a[3]), false, true);
                    if (world.config.custom().wantEquipmentTab()) {
                        int at = world.image.definitions().item(it.id).wornItemIndex();
                        if (at >= 0 && at < q.equipment.length) {
                            q.equipment[at] = it;
                        }
                    } else {
                        q.inventory.add(q.inventory.size(), it);
                    }
                }
            }
            case "full" -> feed.wantFull();
            case "feedchat" -> wire.chat(b(a[1]));
            case "tick" -> tick();
            case "skip" -> world.skipTicks(n(a[1]));
            default -> throw new IllegalArgumentException(String.join(" ", a));
        }
    }

    /** The cleanup phase (GameServer.tick's phase 9): the sample and its sections, then the update flags reset. */
    static void tick() {
        if (tick % 50 == 49) {
            feed.wantFull();
        }
        if (feed.begin(world.tick())) {
            for (Player q : players) {
                if (q != null) {
                    feed.player(q);
                }
            }
            for (int i = 0; i < world.npcCount; i++) {
                feed.npc(i, world.npcs[i]);
            }
            feed.end();
        }
        boolean any = false;
        if (wire.hasDelta()) {
            EngineFrames.Out o = new EngineFrames.Out();
            wire.appendDelta(o);
            out.println(tick + " d " + hex(o.toByteArray()));
            any = true;
        }
        if (wire.hasSnapshot()) {
            EngineFrames.Out o = new EngineFrames.Out();
            wire.appendSnapshot(o);
            out.println(tick + " s " + hex(o.toByteArray()));
            any = true;
        }
        if (!any) {
            out.println(tick + " -");
        }
        wire.sent();
        for (Player q : players) {
            if (q != null) {
                q.hasMoved = false;
                q.spriteChanged = false;
                q.appearanceChanged = false;
                q.teleporting = false;
                q.chat = null;
                q.pluginChat = false;
                q.projectile = null;
                q.damageUpdate = Mob.NO_DAMAGE;
                q.actionBubble = -1;
                q.hpUpdate = -1;
            }
        }
        for (int i = 0; i < world.npcCount; i++) {
            Npc s = world.npcs[i];
            if (s != null) {
                s.hasMoved = false;
                s.spriteChanged = false;
                s.teleporting = false;
                s.damageUpdate = Mob.NO_DAMAGE;
                s.chat = null;
                s.pluginChat = false;
                s.projectile = null;
            }
        }
        world.advanceTick();
        tick++;
    }

    // ---- the scripts' generator ----

    static final String[] WORDS = {"hello", "selling_lobsters_200ea", "@red@wave:buying_gf", "a", "x".repeat(80), "ok?", "Zamorak!",
        "(Global)", "\u00e9t\u00e9"};
    static final int[] ITEM_IDS = {10, 20, 132, 156, 319, 381, 400, 575, 600, 795, 800, 1156, 1200, 1263, 1288};
    static final int[] WIELDED = {0, 1, 4, 11, 13, 76, 81, 101, 108, 115, 117, 190, 314, 316, 401, 1288};
    static final int[] SCENERY_IDS = {0, 1, 5, 19, 97, 98, 100, 176, 250, 400, 1100};
    static final int[] BOUNDARY_IDS = {0, 1, 2, 11, 45, 60, 110, 200};
    static Random rnd;
    static PrintStream script;
    static Path root;

    static void emit(String line) throws Exception {
        script.println(line);
        exec(root, line.split(" "));
    }

    static int pick(int[] of) {
        return of[rnd.nextInt(of.length)];
    }

    static String look() {
        StringBuilder worn = new StringBuilder();
        for (int i = 0; i < 12; i++) {
            worn.append(i == 0 ? "" : ",").append(rnd.nextInt(4) == 0 ? rnd.nextInt(230) : 0);
        }
        return rnd.nextInt(5000) + " " + worn + " " + rnd.nextInt(10) + " " + rnd.nextInt(15) + " " + rnd.nextInt(15) + " " + rnd.nextInt(5);
    }

    static void newPlayer(int k, int x, int y) throws Exception {
        emit("login " + k + " " + x + " " + y);
        emit("look " + k + " " + look());
        emit("stats " + k + " " + rnd.nextInt(99));
    }

    /** A live player's index, -1 for none. */
    static int live(int count) {
        for (int tries = 0; tries < 8; tries++) {
            int k = rnd.nextInt(count);
            if (players[k] != null && players[k].loggedIn) {
                return k;
            }
        }
        return -1;
    }

    static String someMob(int count, List<Integer> npcs) {
        if (rnd.nextInt(3) == 0 && !npcs.isEmpty()) {
            return "n" + npcs.get(rnd.nextInt(npcs.size()));
        }
        int k = live(count);
        return k < 0 ? "-" : "p" + k;
    }

    static String someone(int count) {
        int k = live(count);
        return k < 0 ? "-" : String.valueOf(k);
    }

    /** The NPCs standing in the box. */
    static List<Integer> npcsIn(int x0, int y0, int x1, int y1) {
        List<Integer> in = new ArrayList<>();
        for (int i = 0; i < world.npcCount; i++) {
            Npc s = world.npcs[i];
            if (s != null && s.x >= x0 && s.x <= x1 && s.y >= y0 && s.y <= y1) {
                in.add(i);
            }
        }
        return in;
    }

    /**
     * Players wandering a box that straddles region edges, among the world's NPCs, scenery and items: logins and
     * logouts with the index taken again, steps, teleports (to Tutorial Island among them), fights, hits, chat over
     * their heads and in the game logs (public, private, global, clan), parties sharing loot or not, iron men,
     * invisibility, gear wielded; NPCs moved, fighting, hit, killed and respawned, made and unregistered; items dropped
     * (owned or not, a killer's pile), restacked, taken and left to turn visible to all; scenery and boundaries added,
     * replaced and removed; full samples asked for, and the chat off and on.
     */
    static void engine(String world0, int count, int ticks) throws Exception {
        int x0 = 118;
        int x1 = 162;
        int y0 = 470;
        int y1 = 536;
        emit(world0);
        for (int k = 0; k < count; k++) {
            newPlayer(k, x0 + rnd.nextInt(x1 - x0 + 1), y0 + rnd.nextInt(y1 - y0 + 1));
        }
        int[] back = new int[count];
        List<Integer> killed = new ArrayList<>();
        for (int t = 0; t < ticks; t++) {
            List<Integer> npcs = npcsIn(x0 - 16, y0 - 16, x1 + 16, y1 + 16);
            for (int k = 0; k < count; k++) {
                Player q = players[k];
                if (q == null) {
                    if (--back[k] <= 0) {
                        newPlayer(k, x0 + rnd.nextInt(x1 - x0 + 1), y0 + rnd.nextInt(y1 - y0 + 1));
                    }
                    continue;
                }
                if (!q.loggedIn) {
                    emit("gone " + k);
                    back[k] = 1 + rnd.nextInt(4);
                    continue;
                }
                int roll = rnd.nextInt(1000);
                if (roll < 300) {
                    emit("move " + k + " " + (q.x + rnd.nextInt(3) - 1) + " " + (q.y + rnd.nextInt(3) - 1));
                    emit("sprite " + k + " " + rnd.nextInt(8));
                } else if (roll < 320) {
                    emit("sprite " + k + " " + rnd.nextInt(8));
                } else if (roll < 335) {
                    emit("tele " + k + " " + (x0 + rnd.nextInt(x1 - x0 + 1)) + " " + (y0 + rnd.nextInt(y1 - y0 + 1)));
                } else if (roll < 340) {
                    emit("tele " + k + (rnd.nextBoolean() ? " 320 520" : " 215 745"));
                } else if (roll < 346) {
                    emit("logout " + k);
                } else if (roll < 360) {
                    emit("look " + k + " " + look());
                } else if (roll < 400) {
                    emit("chat " + k + " " + WORDS[rnd.nextInt(WORDS.length)] + " " + (rnd.nextInt(4) == 0 ? someMob(count, npcs) : "-") + " "
                            + (rnd.nextInt(8) == 0 ? 1 : 0) + " " + (rnd.nextInt(5) == 0 ? 1 : 0));
                } else if (roll < 412) {
                    emit("bubble " + k + " " + pick(ITEM_IDS));
                } else if (roll < 440) {
                    emit("damage " + k + " " + (rnd.nextInt(30) - 2));
                } else if (roll < 450) {
                    emit("stats " + k + " " + rnd.nextInt(99));
                } else if (roll < 465) {
                    emit("fight " + k + " " + someMob(count, npcs) + " " + (8 + rnd.nextInt(2)));
                } else if (roll < 480) {
                    emit("unfight " + k + " " + rnd.nextInt(8));
                } else if (roll < 486) {
                    emit("group " + k + " " + pick(new int[] {0, 1, 2, 3, 5, 7, 8, 10, 10, 10}));
                } else if (roll < 494) {
                    emit("cache " + k + " invisible b " + rnd.nextInt(2));
                } else if (roll < 498) {
                    emit("cache " + k + " setting_hide_online i " + rnd.nextInt(2));
                } else if (roll < 504) {
                    emit("ironman " + k + " " + rnd.nextInt(4));
                } else if (roll < 530) {
                    emit("say " + k + " " + WORDS[rnd.nextInt(WORDS.length)]);
                } else if (roll < 545) {
                    emit("pm " + k + " p" + rnd.nextInt(count) + " " + WORDS[rnd.nextInt(WORDS.length)]);
                } else if (roll < 552) {
                    emit("global " + k + " " + WORDS[rnd.nextInt(WORDS.length)]);
                } else if (roll < 560) {
                    emit("clan " + k + " " + (rnd.nextBoolean() ? "Zam" : "Sara") + " " + WORDS[rnd.nextInt(WORDS.length)]);
                } else if (roll < 568) {
                    StringBuilder members = new StringBuilder().append(k);
                    for (int j = rnd.nextInt(3); j > 0; j--) {
                        members.append(',').append(rnd.nextInt(count));
                    }
                    emit("party " + rnd.nextInt(2) + " " + members);
                } else if (roll < 572) {
                    emit("unparty " + k);
                } else if (roll < 582) {
                    emit("wield " + k + " " + pick(WIELDED) + " " + (rnd.nextInt(4) == 0 ? 1 + rnd.nextInt(200) : 1));
                }
            }
            for (int j = rnd.nextInt(8); j > 0 && !npcs.isEmpty(); j--) {
                int i = npcs.get(rnd.nextInt(npcs.size()));
                Npc s = world.npcs[i];
                if (s == null) {
                    continue;
                }
                int roll = rnd.nextInt(100);
                if (roll < 40) {
                    emit("npcmove " + i + " " + (s.x + rnd.nextInt(3) - 1) + " " + (s.y + rnd.nextInt(3) - 1));
                    emit("npcsprite " + i + " " + rnd.nextInt(8));
                } else if (roll < 45) {
                    emit("npcsprite " + i + " " + rnd.nextInt(8));
                } else if (roll < 50) {
                    emit("npctele " + i + " " + (x0 + rnd.nextInt(x1 - x0 + 1)) + " " + (y0 + rnd.nextInt(y1 - y0 + 1)));
                } else if (roll < 60) {
                    emit("npcchat " + i + " " + WORDS[rnd.nextInt(WORDS.length)] + " " + (rnd.nextBoolean() ? someMob(count, npcs) : "-"));
                } else if (roll < 70) {
                    emit("npcdamage " + i + " " + rnd.nextInt(12));
                } else if (roll < 76) {
                    int k = live(count);
                    if (k >= 0) {
                        emit("npcfight " + i + " p" + k + " " + (8 + rnd.nextInt(2)));
                        if (rnd.nextBoolean()) {
                            emit("fight " + k + " n" + i + " " + (8 + rnd.nextInt(2)));
                        }
                    }
                } else if (roll < 81) {
                    emit("npcunfight " + i + " " + rnd.nextInt(8));
                } else if (roll < 88) {
                    emit("npckill " + i);
                    killed.add(i);
                } else if (roll < 92) {
                    emit("npcrespawn " + i + " " + rnd.nextInt(2));
                } else if (roll < 95) {
                    emit("npcgone " + i);
                } else {
                    emit("npcnew " + pick(new int[] {0, 3, 11, 19, 95, 150, 160, 194, 250, 400}) + " " + (x0 + rnd.nextInt(x1 - x0 + 1)) + " "
                            + (y0 + rnd.nextInt(y1 - y0 + 1)));
                }
            }
            if (!killed.isEmpty() && rnd.nextInt(3) == 0) {
                emit("npcback " + killed.remove(rnd.nextInt(killed.size())));
            }
            for (int j = rnd.nextInt(5); j > 0; j--) {
                int slot = rnd.nextInt(SLOTS);
                int roll = rnd.nextInt(10);
                if (roll < 3) {
                    emit("take " + slot);
                } else if (roll < 4) {
                    emit("restack " + slot + " " + (1 + rnd.nextInt(500)));
                } else if (items[slot] == null) {
                    int owner = rnd.nextInt(3) == 0 ? -1 : live(count);
                    emit("item " + slot + " " + pick(ITEM_IDS) + " " + (1 + rnd.nextInt(50)) + " " + (rnd.nextInt(6) == 0 ? 1 : 0) + " "
                            + (owner < 0 ? "-" : String.valueOf(owner)) + " " + (x0 + rnd.nextInt(x1 - x0 + 1)) + " " + (y0 + rnd.nextInt(y1 - y0 + 1)));
                    if (rnd.nextInt(4) == 0) {
                        emit("killer " + slot + " " + someone(count) + " " + (rnd.nextBoolean() ? someone(count) : "-"));
                    }
                }
            }
            if (rnd.nextInt(3) == 0) {
                int slot = rnd.nextInt(SLOTS);
                int x = x0 + rnd.nextInt(x1 - x0 + 1);
                int y = y0 + rnd.nextInt(y1 - y0 + 1);
                int roll = rnd.nextInt(10);
                if (roll < 3) {
                    emit("unscenery " + slot);
                } else if (objects[slot] == null) {
                    if (roll < 6) {
                        emit("scenery " + slot + " " + pick(SCENERY_IDS) + " " + x + " " + y + " " + rnd.nextInt(8) + " 0");
                    } else if (roll < 9) {
                        emit("scenery " + slot + " " + pick(BOUNDARY_IDS) + " " + x + " " + y + " " + rnd.nextInt(4) + " 1");
                    } else {
                        emit("rock " + slot + " " + x + " " + y + " " + pick(new int[] {98, 100, 102, 110}));
                    }
                }
            }
            if (rnd.nextInt(40) == 0) {
                emit("full");
            }
            if (t % 60 == 30) {
                emit("feedchat 0");
            } else if (t % 60 == 40) {
                emit("feedchat 1");
            }
            if (t % 97 == 96) {
                emit("skip " + (20 + rnd.nextInt(60)));
            }
            emit("tick");
        }
    }

    public static void main(String[] args) throws Exception {
        root = Path.of(args[1]);
        if (args[0].equals("fuzz")) {
            out = new PrintStream(OutputStream.nullOutputStream());
            script = new PrintStream(System.out, false, StandardCharsets.UTF_8);
            rnd = new Random(Long.parseLong(args[3]));
            int ticks = n(args[4]);
            switch (args[2]) {
                case "mixed" -> engine("world uranium.conf 1", 24, ticks);
                case "tab" -> engine("world rsccabbage.conf 1 want_equipment_tab=true", 24, ticks);
                default -> throw new IllegalArgumentException(args[2]);
            }
            script.flush();
            return;
        }
        out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        for (String line : Files.readAllLines(Path.of(args[2]), StandardCharsets.UTF_8)) {
            if (!line.isEmpty() && !line.startsWith("#")) {
                exec(root, line.split(" "));
            }
        }
        out.flush();
    }
}
