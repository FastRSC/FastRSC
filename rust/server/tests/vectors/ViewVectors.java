import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Isaac;
import fastrsc.server.rng.Streams;
import fastrsc.server.view.ViewSeed;
import fastrsc.server.view.ViewUpdater;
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
 * Runs a view script against the Java server's own classes, with players of every client family built directly and
 * placed in a world of the data root, and writes the bytes each player's outbox takes at each tick, which
 * tests/view.rs holds the Rust port to: the view update of every player, in index order, then the cleanup of the
 * update flags, as the server's tick runs them.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/ViewVectors.java run <data root>
 * view-mixed.script > view-mixed.txt}; {@code fuzz <data root> <kind> <seed> <ticks>} writes a script, {@code kind} one
 * of mixed, cabbage, far, nocache, crowd. Both files are kept gzipped.
 *
 * <p>A script is a line a step. {@code world <conf> <populate> [key=value...]}; {@code check <0|1>} (the view's own
 * checks); {@code player <k> <version> <x> <y>} a new player at index k; {@code move}, {@code tele} and {@code sprite};
 * {@code logout}, {@code unreg} and {@code gone}; {@code look <k> <appearance id> <worn> <hair> <top> <trousers>
 * <skin>}; {@code stats <k> <v>}; {@code chat <k> <text> <to> <muted> <plugin>}, {@code bubble}, {@code damage},
 * {@code hp}, {@code shot <k> <victim> <type>}, {@code fight <k> <opponent> <sprite>} and {@code unfight} (a mob is
 * {@code p<k>} or {@code n<index>}, {@code -} none); {@code group}, {@code cache <k> <key> <b|i> <value>},
 * {@code privacy}, {@code friend}, {@code ignore}, {@code ironman}, {@code changing}, {@code icon}; the NPCs'
 * {@code npcmove}, {@code npctele}, {@code npcsprite}, {@code npcchat}, {@code npcdamage}, {@code npcshot},
 * {@code npcfight}, {@code npcunfight}, {@code npcrespawn}, {@code npcgone} and {@code npcnew <id> <x> <y>};
 * {@code item <slot> <id> <amount> <noted> <owner> <x> <y>} and {@code take <slot>}; {@code scenery <slot> <id> <x>
 * <y> <direction> <type>}, {@code rock <slot> <x> <y> <id it was>} and {@code unscenery <slot>}; {@code tick};
 * {@code skip <ticks>}; {@code seed <k>} (the player's view seed). A step naming a player, an NPC or a slot that is
 * not there does nothing.
 *
 * <p>The output: {@code <tick> <k> <hex>} for each player's take at each tick ({@code -} for nothing), before it
 * {@code ! <k> <class>} when its update threw, and {@code seed <k> <hex>}.
 */
public final class ViewVectors {
    static final long SEED = 20260112L;
    static final long CLOCK_ORIGIN = 1_750_000_000_000L;
    static final int PLAYERS = 320;
    static final int SLOTS = 64;
    static PrintStream out;
    static GameWorld world;
    static ViewUpdater updater;
    static Player[] players;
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
        updater = new ViewUpdater(world);
        players = new Player[PLAYERS];
        items = new GroundItem[SLOTS];
        objects = new WorldObject[SLOTS];
        tick = 0;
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
        return bytes.length == 0 ? "-" : HexFormat.of().formatHex(bytes);
    }

    static void exec(Path dataRoot, String[] a) throws Exception {
        switch (a[0]) {
            case "world" -> build(dataRoot, a);
            case "check" -> updater.checkPacked(b(a[1]));
            case "player" -> {
                int k = n(a[1]);
                Player q = new Player("p" + k, 500 + k, 18, 14);
                q.index = k;
                q.x = n(a[3]);
                q.y = n(a[4]);
                q.loggedIn = true;
                q.profile = ClientProfile.of(n(a[2]), ClientProfile.LoginLimits.NONE, false);
                ClientProfile.Family family = q.profile.family();
                Codecs.Framing framing = Codecs.framing(family);
                if (framing == Codecs.Framing.ISAAC) {
                    q.out.authentic(new Isaac(new int[4]), family);
                } else if (framing != Codecs.Framing.CUSTOM) {
                    q.out.plain(framing, Codecs.generator(family, world));
                }
                world.regions.moved(q);
                players[k] = q;
            }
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
            case "item" -> items[n(a[1])] = world.placeItem(n(a[2]), n(a[3]), b(a[4]), a[5].equals("-") ? null : p(a[5]), n(a[6]), n(a[7]));
            case "take" -> {
                GroundItem g = items[n(a[1])];
                if (g != null) {
                    world.unregisterItem(g);
                    items[n(a[1])] = null;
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
            case "tick" -> tick();
            case "skip" -> world.skipTicks(n(a[1]));
            case "seed" -> {
                if (p(a[1]) != null) {
                    out.println("seed " + a[1] + " " + hex(ViewSeed.of(world, p(a[1]), List.of())));
                }
            }
            default -> throw new IllegalArgumentException(String.join(" ", a));
        }
    }

    /** The update phase and the cleanup of the update flags (GameServer.tick's phases 8 and 9). */
    static void tick() {
        updater.startUpdates();
        for (int k = 0; k < players.length; k++) {
            Player q = players[k];
            if (q == null) {
                continue;
            }
            try {
                updater.sendUpdatePackets(q);
            } catch (RuntimeException e) {
                out.println("! " + k + " " + e.getClass().getName());
                q.out.dropFrame();
            }
            out.println(tick + " " + k + " " + hex(q.out.take()));
        }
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

    /** Client versions, the families the Rust port is held to first, each family at least once. */
    static final int[] VERSIONS = {10010, 235, 203, 177, 69, 38, 10010, 235, 203, 177, 69, 38, 140, 115, 196, 198, 199, 201, 202, 40, 233};
    static final String[] WORDS = {"hello", "selling_lobsters_200ea", "@red@wave:buying_gf", "a", "Flash2:the_quick_brown_fox_jumps_over_the_lazy_dog",
        "x".repeat(80), "ok?", "Zamorak!", "123_456"};
    static final int[] ITEM_IDS = {10, 20, 132, 156, 319, 381, 400, 575, 600, 795, 800, 1156, 1200, 1263, 1288};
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
            worn.append(i == 0 ? "" : ",").append(rnd.nextInt(8) == 0 ? rnd.nextInt(300) : rnd.nextInt(4) == 0 ? rnd.nextInt(230) : 0);
        }
        return rnd.nextInt(5000) + " " + worn + " " + rnd.nextInt(10) + " " + rnd.nextInt(15) + " " + rnd.nextInt(15) + " " + rnd.nextInt(5);
    }

    static void newPlayer(int k, int x, int y) throws Exception {
        emit("player " + k + " " + VERSIONS[k % VERSIONS.length] + " " + x + " " + y);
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
     * Players of every family wandering a box that straddles region edges on both axes, among the world's NPCs, scenery
     * and items: steps, teleports in the box and far out of it and back, logouts with the index taken again, looks, chat
     * with the privacy settings, bubbles, hits, shots, fights, ranks and invisibility, NPCs moved, shown and hidden, items
     * dropped, taken and left to turn visible, scenery and boundaries added, replaced and removed.
     */
    static void mixed(String world0, int count, int ticks) throws Exception {
        int x0 = 118;
        int x1 = 162;
        int y0 = 470;
        int y1 = 536;
        emit(world0);
        emit("check 1");
        for (int k = 0; k < count; k++) {
            newPlayer(k, x0 + rnd.nextInt(x1 - x0 + 1), y0 + rnd.nextInt(y1 - y0 + 1));
        }
        int[] back = new int[count];
        for (int t = 0; t < ticks; t++) {
            if (t == 3) {
                // Biggum Flodrot and Ash, each shown to some players only on a world with invisible NPCs.
                for (int j = 0; j < 6; j++) {
                    emit("npcnew " + (j % 2 == 0 ? 826 : 835) + " " + (136 + rnd.nextInt(8)) + " " + (500 + rnd.nextInt(8)));
                }
            }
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
                } else if (roll < 330) {
                    emit("sprite " + k + " " + rnd.nextInt(8));
                } else if (roll < 345) {
                    emit("tele " + k + " " + (x0 + rnd.nextInt(x1 - x0 + 1)) + " " + (y0 + rnd.nextInt(y1 - y0 + 1)));
                } else if (roll < 352) {
                    // Far out of the box: past the 128 tiles a removal's offset holds, or a region away.
                    emit("tele " + k + (rnd.nextBoolean() ? " 320 520" : " 125 648"));
                } else if (roll < 358) {
                    emit("logout " + k);
                } else if (roll < 362) {
                    emit("unreg " + k + " " + rnd.nextInt(2));
                } else if (roll < 380) {
                    emit("look " + k + " " + look());
                } else if (roll < 420) {
                    emit("chat " + k + " " + WORDS[rnd.nextInt(WORDS.length)] + " " + (rnd.nextInt(4) == 0 ? someMob(count, npcs) : "-") + " "
                            + (rnd.nextInt(8) == 0 ? 1 : 0) + " " + (rnd.nextInt(5) == 0 ? 1 : 0));
                } else if (roll < 435) {
                    emit("bubble " + k + " " + pick(ITEM_IDS));
                } else if (roll < 455) {
                    emit("damage " + k + " " + (rnd.nextInt(30) - 2));
                } else if (roll < 462) {
                    emit("hp " + k);
                } else if (roll < 480) {
                    emit("shot " + k + " " + someMob(count, npcs) + " " + (1 + rnd.nextInt(2)));
                } else if (roll < 492) {
                    emit("fight " + k + " " + someMob(count, npcs) + " " + (8 + rnd.nextInt(2)));
                } else if (roll < 510) {
                    emit("unfight " + k + " " + rnd.nextInt(8));
                } else if (roll < 516) {
                    emit("group " + k + " " + pick(new int[] {0, 1, 2, 3, 5, 7, 8, 10, 10, 10}));
                } else if (roll < 522) {
                    emit("cache " + k + " invisible b " + rnd.nextInt(2));
                } else if (roll < 528) {
                    emit("privacy " + k + " " + rnd.nextInt(3));
                } else if (roll < 534) {
                    emit("friend " + k + " " + rnd.nextInt(count));
                } else if (roll < 540) {
                    emit("ignore " + k + " " + rnd.nextInt(count));
                } else if (roll < 544) {
                    emit("ironman " + k + " " + rnd.nextInt(4));
                } else if (roll < 550) {
                    emit("changing " + k + " " + rnd.nextInt(2));
                } else if (roll < 554) {
                    emit("icon " + k + " " + (rnd.nextInt(6) - 1));
                } else if (roll < 558) {
                    emit("cache " + k + " setting_block_all_chat b " + rnd.nextInt(2));
                } else if (roll < 562) {
                    emit("cache " + k + (rnd.nextBoolean() ? " ned_hired" : " ned_fired") + " b 1");
                } else if (roll < 566) {
                    emit("cache " + k + (rnd.nextBoolean() ? " co_prestige i " + rnd.nextInt(3) : " army_of_obscurity i " + (rnd.nextInt(3) - 1)));
                }
            }
            for (int j = rnd.nextInt(8); j > 0 && !npcs.isEmpty(); j--) {
                int i = npcs.get(rnd.nextInt(npcs.size()));
                Npc s = world.npcs[i];
                if (s == null) {
                    continue;
                }
                int roll = rnd.nextInt(100);
                if (roll < 45) {
                    emit("npcmove " + i + " " + (s.x + rnd.nextInt(3) - 1) + " " + (s.y + rnd.nextInt(3) - 1));
                    emit("npcsprite " + i + " " + rnd.nextInt(8));
                } else if (roll < 52) {
                    emit("npcsprite " + i + " " + rnd.nextInt(8));
                } else if (roll < 57) {
                    emit("npctele " + i + " " + (x0 + rnd.nextInt(x1 - x0 + 1)) + " " + (y0 + rnd.nextInt(y1 - y0 + 1)));
                } else if (roll < 67) {
                    emit("npcchat " + i + " " + WORDS[rnd.nextInt(WORDS.length)] + " " + (rnd.nextBoolean() ? someMob(count, npcs) : "-"));
                } else if (roll < 75) {
                    emit("npcdamage " + i + " " + rnd.nextInt(12));
                } else if (roll < 81) {
                    emit("npcshot " + i + " " + someMob(count, npcs) + " " + (1 + rnd.nextInt(2)));
                } else if (roll < 86) {
                    int k = live(count);
                    if (k >= 0) {
                        emit("npcfight " + i + " p" + k + " " + (8 + rnd.nextInt(2)));
                        if (rnd.nextBoolean()) {
                            emit("fight " + k + " n" + i + " " + (8 + rnd.nextInt(2)));
                        }
                    }
                } else if (roll < 92) {
                    emit("npcunfight " + i + " " + rnd.nextInt(8));
                } else if (roll < 96) {
                    emit("npcrespawn " + i + " " + rnd.nextInt(2));
                } else if (roll < 98) {
                    emit("npcgone " + i);
                } else {
                    emit("npcnew " + pick(new int[] {0, 3, 11, 19, 95, 150, 160, 194, 250, 400, 826, 835}) + " " + (x0 + rnd.nextInt(x1 - x0 + 1))
                            + " " + (y0 + rnd.nextInt(y1 - y0 + 1)));
                }
            }
            for (int j = rnd.nextInt(4); j > 0; j--) {
                int slot = rnd.nextInt(SLOTS);
                if (rnd.nextInt(3) == 0) {
                    emit("take " + slot);
                } else if (items[slot] == null) {
                    int owner = rnd.nextInt(3) == 0 ? -1 : live(count);
                    emit("item " + slot + " " + pick(ITEM_IDS) + " " + (1 + rnd.nextInt(50)) + " " + (rnd.nextInt(6) == 0 ? 1 : 0) + " "
                            + (owner < 0 ? "-" : String.valueOf(owner)) + " " + (x0 + rnd.nextInt(x1 - x0 + 1)) + " " + (y0 + rnd.nextInt(y1 - y0 + 1)));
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
            if (t % 97 == 96) {
                emit("skip " + (20 + rnd.nextInt(60)));
            }
            emit("tick");
            if (t % 25 == 24) {
                for (int k = 0; k < count; k++) {
                    if (players[k] != null) {
                        emit("seed " + k);
                    }
                }
            }
        }
    }

    /**
     * A crowd on a few tiles that grows past each client's view (design §2, U45), one player a tick through 251 and 255
     * others, then thins and fills again; whole crowds changing their looks at once, logging in and teleporting in, so an
     * update's appearances pass the client's buffer and wait (U101); players who enter and speak in the same tick (U103).
     */
    static void crowd(int ticks) throws Exception {
        emit("world uranium.conf 0");
        emit("check 1");
        int cx = 132;
        int cy = 500;
        int count = 246;
        for (int k = 0; k < count; k++) {
            newPlayer(k, cx + rnd.nextInt(3), cy + rnd.nextInt(3));
        }
        for (int t = 0; t < ticks; t++) {
            if (t >= 4 && t < 24 && count < PLAYERS) {
                // One more a tick, speaking as it comes: 247 players is 246 others, and on through 251 and 255.
                newPlayer(count, cx + rnd.nextInt(3), cy + rnd.nextInt(3));
                emit("chat " + count + " " + WORDS[rnd.nextInt(WORDS.length)] + " - 0 0");
                count++;
            }
            if (t == 8) {
                // More NPCs than a view holds.
                for (int j = 0; j < 262; j++) {
                    emit("npcnew " + pick(new int[] {11, 19, 95}) + " " + (cx + rnd.nextInt(3)) + " " + (cy + rnd.nextInt(3)));
                }
            }
            if (t == 22) {
                for (int j = 0; j < 30; j++) {
                    emit("npcgone " + j * 3);
                }
            }
            if (t >= 9 && t < 30) {
                for (int j = 0; j < 6; j++) {
                    int i = rnd.nextInt(262);
                    if (world.npcs[i] != null) {
                        emit("npcmove " + i + " " + (cx + rnd.nextInt(3)) + " " + (cy + rnd.nextInt(3)));
                    }
                }
            }
            if (t == 30) {
                for (int k = 0; k < count; k++) {
                    emit("look " + k + " " + look());
                    if (k % 9 == 0) {
                        emit("bubble " + k + " " + pick(ITEM_IDS));
                    }
                }
            }
            if (t == 33) {
                for (int k = 0; k < 40; k++) {
                    emit("logout " + (k * 5));
                }
            }
            if (t == 34) {
                for (int k = 0; k < 40; k++) {
                    emit("gone " + (k * 5));
                }
            }
            if (t == 36) {
                for (int k = 0; k < 40; k++) {
                    newPlayer(k * 5, cx + rnd.nextInt(3), cy + rnd.nextInt(3));
                    if (k % 3 == 0) {
                        emit("chat " + (k * 5) + " " + WORDS[rnd.nextInt(WORDS.length)] + " - 0 0");
                    }
                }
            }
            if (t == 38) {
                for (int k = 0; k < count; k += 3) {
                    emit("tele " + k + " 200 440");
                }
            }
            if (t == 40) {
                for (int k = 0; k < count; k += 3) {
                    emit("tele " + k + " " + (cx + rnd.nextInt(3)) + " " + (cy + rnd.nextInt(3)));
                }
            }
            if (t >= 42) {
                for (int j = 0; j < 12; j++) {
                    int k = live(count);
                    if (k < 0) {
                        continue;
                    }
                    int roll = rnd.nextInt(10);
                    if (roll < 6) {
                        emit("move " + k + " " + (cx + rnd.nextInt(3)) + " " + (cy + rnd.nextInt(3)));
                    } else if (roll < 7) {
                        emit("chat " + k + " " + WORDS[rnd.nextInt(WORDS.length)] + " - 0 0");
                    } else if (roll < 8) {
                        emit("fight " + k + " p" + ((k + 1) % count) + " 8");
                    } else if (roll < 9) {
                        emit("unfight " + k + " " + rnd.nextInt(8));
                    } else {
                        emit("damage " + k + " " + rnd.nextInt(9));
                    }
                }
            }
            emit("tick");
            if (t % 10 == 9) {
                for (int k = 0; k < count; k += 37) {
                    emit("seed " + k);
                }
            }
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
                case "mixed" -> mixed("world uranium.conf 1", 30, ticks);
                case "cabbage" -> mixed("world rsccabbage.conf 1 army_of_obscurity=true", 30, ticks);
                case "nocache" -> mixed("world uranium.conf 1 break_npc_location_cache=true fermented_wine=true", 16, ticks);
                case "far" -> mixed("world uranium.conf 1 view_distance=3", 24, ticks);
                case "crowd" -> crowd(ticks);
                default -> throw new IllegalArgumentException(args[2]);
            }
            script.flush();
            return;
        }
        out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        for (String line : Files.readAllLines(Path.of(args[2]))) {
            if (!line.isEmpty() && !line.startsWith("#")) {
                exec(root, line.split(" "));
            }
        }
        out.flush();
    }
}
