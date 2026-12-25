import fastrsc.server.Settings;
import fastrsc.server.action.Actions;
import fastrsc.server.action.Content;
import fastrsc.server.action.CoreTriggers;
import fastrsc.server.action.Movement;
import fastrsc.server.action.Triggers;
import fastrsc.server.combat.Combat;
import fastrsc.server.event.GameEvent;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.npc.NpcAi;
import fastrsc.server.npc.Pathing;
import fastrsc.server.player.Items;
import fastrsc.server.player.Packets;
import fastrsc.server.player.Walking;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.Isaac;
import fastrsc.server.rng.Streams;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.spawn.NpcLoc;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * Runs a packet script against the Java server's own {@code Packets}: players built directly and placed in a world of
 * the data root, each given parsed packets, and after each packet and each tick every player's line where it changed
 * (place, carried and worn items, bank, look, prayers, levels, cache, events, what its outbox took as the client's
 * bytes), the ground items of the tiles the script watches and the streams drawn. tests/packets.rs holds the Rust
 * port to it line by line.
 *
 * <p>The plugin seam is the core's triggers with one recording class, which blocks the triggers the script names.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/PacketVectors.java run <data root>
 * rust/server/tests/vectors/packets-items.script > rust/server/tests/vectors/packets-items.txt}; the scripts are
 * packet_scripts.py's. The fixtures' scripts (testsetup-*.script, testsetup_scripts.py's, over the bodies of
 * testsetup-corpus.txt) switch on the engine's own {@code TestSetup} and the lines of what it changes; they run with
 * {@code -XX:-ShowCodeDetailsInExceptionMessages -XX:-OmitStackTraceInFastThrow}, so that a logged
 * {@code NullPointerException} carries no text of the JVM's about the Java code, and an exception thrown often at one
 * place keeps its message.
 */
public final class PacketVectors {
    static final long SEED = 20260112L;
    static final long CLOCK_ORIGIN = 1_750_000_000_000L;
    /** The server's player slots, which an index past them throws on. */
    static final int PLAYERS = 2000;
    static final HexFormat HEX = HexFormat.of();
    static PrintStream out;
    static GameWorld world;
    static Walking walking;
    static Actions actions;
    static Packets packets;
    static Player[] players;
    static final java.util.Set<String> nativeBlocks = new java.util.HashSet<>();
    static final Map<String, String> written = new HashMap<>();
    static final List<int[]> watched = new ArrayList<>();
    static Combat combat;
    static Items items;
    static WorldEntry entry;
    static ViewUpdater updater;
    static final Map<String, Content.Native> natives = new LinkedHashMap<>();
    /** Whether the fixtures' lines are written too: what a player's line leaves out, the NPCs and the objects. */
    static boolean extended;
    /**
     * Whether what the plugins' scripts change is written too: each player's menu, shop and line said, and the watched NPCs'
     * talk; and each line said forgotten at a tick's end, as the view's cleanup forgets it.
     */
    static boolean scripted;

    static Object field(Object o, String name) throws Exception {
        var f = o.getClass().getDeclaredField(name);
        f.setAccessible(true);
        return f.get(o);
    }

    static void build(Path dataRoot, String[] a) throws Exception {
        Map<String, String> overrides = new TreeMap<>();
        for (int i = 3; i < a.length; i++) {
            overrides.put(a[i].substring(0, a[i].indexOf('=')), a[i].substring(a[i].indexOf('=') + 1));
        }
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(a[1])).override(overrides), dataRoot, a[1]);
        world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(SEED), CLOCK_ORIGIN, config.game().gameTick());
        if (a[2].equals("1")) {
            world.populate();
        }
        written.clear();
        watched.clear();
        nativeBlocks.clear();
        players = new Player[PLAYERS];
        walking = new Walking(world);
        Movement movement = new Movement(world, walking, new Pathing(world));
        actions = new Actions(movement);
        updater = new ViewUpdater(world);
        entry = new WorldEntry(world, updater);
        Settings settings = Settings.read(ConfSettings.empty(), config.game().gameTick(), true);
        packets = new Packets(world, settings, entry, walking, actions, i -> players[i], p -> true, p -> {});
        combat = (Combat) field(packets, "combat");
        items = (Items) field(packets, "items");
        extended = false;
        scripted = false;
        NpcAi npcAi = new NpcAi(world);
        npcAi.wire(movement, combat, actions::resetAll, world.crowns);
        world.resetCombat = combat::resetCombatEvent;
        world.npcRetreat = npcAi::retreat;
        world.saveMaxSkill = (p, skill, level) -> {};
        world.globalChatEligible = p -> {};
        // The world list's first player with the hash by server index (GameServer.java:356), the script's players.
        world.firstOnlineByIndex = hash -> {
            for (Player q : players) {
                if (q != null && q.usernameHash == hash) {
                    return q;
                }
            }
            return null;
        };
        natives.clear();
        natives.put("fastrsc.vectors.Recorder", new Content.Native() {
            public boolean block(Triggers.Trigger trigger, Player player, Object... data) {
                boolean blocks = nativeBlocks.contains(trigger.name());
                out.println("native block " + trigger + " " + player.username + " " + shown(data) + " " + blocks);
                return blocks;
            }

            public void run(Triggers.Trigger trigger, Player player, Object... data) {
                out.println("native run " + trigger + " " + player.username + " " + shown(data));
            }
        });
        packets.triggers(new CoreTriggers(world, combat, items, natives));
    }

    /** A trigger's data, each datum by its kind and what names it. */
    static String shown(Object[] data) {
        StringBuilder sb = new StringBuilder("[");
        for (Object d : data) {
            sb.append(switch (d) {
                case Npc n -> "n" + n.index;
                case Player p -> "p" + p.index;
                case Item i -> "i" + i.id + "*" + i.amount + (i.noted ? "n" : "") + (i.wielded ? "w" : "");
                case GroundItem g -> "g" + g.id + "*" + g.amount + "@" + g.x + "," + g.y;
                case WorldObject o -> "o" + o.id() + "@" + o.x() + "," + o.y();
                case Integer i -> "#" + i;
                case Boolean b -> b ? "t" : "f";
                case String s -> "s" + HEX.formatHex(s.getBytes(StandardCharsets.UTF_8));
                case String[] s -> "a" + s.length;
                case Items.Source s -> "S" + s;
                default -> "?" + d.getClass().getSimpleName();
            }).append(' ');
        }
        return sb.append(']').toString();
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

    static String name(Mob m) {
        if (m == null) {
            return "-";
        }
        return m instanceof Player q ? "p" + q.index : "n" + ((Npc) m).index;
    }

    static String thrown(RuntimeException e) {
        if (e instanceof fastrsc.server.Unreachable) {
            return "threw " + e.getClass().getName() + ": " + e.getMessage();
        }
        return "threw " + e.getClass().getName();
    }

    static void item(StringBuilder sb, Item i) {
        sb.append(i.id).append('*').append(i.amount).append(i.noted ? "n" : "").append(i.wielded ? "w" : "").append('.');
    }

    static String playerLine(Player q) {
        StringBuilder sb = new StringBuilder("p" + q.index + " at=" + q.x + "," + q.y + " sprite=" + q.sprite + " busy=" + q.busy + " wta="
                + (q.walkToAction != null) + " follow=" + name(q.following) + "/" + q.endFollowRadius + " inter=" + name(q.interactingNpc)
                + "/" + q.npcInteraction + " click=" + q.click + " chg=" + q.changingAppearance + " male=" + q.male + " iron=" + q.ironMan
                + " look=" + q.headSprite + "," + q.bodySprite + "," + q.hairColour + "," + q.topColour + "," + q.trouserColour + ","
                + q.skinColour + " drain=" + q.prayerDrain + " fat=" + q.fatigue + " drop=" + (q.dropItemEvent == null ? "-" : "" + q.dropItemEvent.id)
                + " q=" + q.walkQueue.size() + " worn=");
        for (int w : q.wornItems) {
            sb.append(w).append(',');
        }
        sb.append(" inv=");
        for (Item i : q.inventory) {
            item(sb, i);
        }
        sb.append(" eq=");
        for (int s = 0; s < q.equipment.length; s++) {
            if (q.equipment[s] != null) {
                sb.append(s).append(':');
                item(sb, q.equipment[s]);
            }
        }
        sb.append(" bank=");
        for (Item i : q.bank) {
            item(sb, i);
        }
        sb.append(" pray=");
        for (boolean on : q.prayers) {
            sb.append(on ? '1' : '0');
        }
        sb.append(" lv=");
        for (int s = 0; s < q.level.length; s++) {
            sb.append(q.level[s]).append('/').append(q.maxLevel[s]).append('.');
        }
        sb.append(" cache=");
        for (Map.Entry<String, Object> e : q.cache.entrySet()) {
            sb.append(e.getKey()).append('=').append(e.getValue()).append(';');
        }
        sb.append(" ev=");
        for (GameEvent e : world.events.playerEvents(q)) {
            sb.append(e.name().replace(' ', '_')).append(';');
        }
        return sb.toString();
    }

    /** What the fixtures change of a player that its line leaves out. */
    static String moreLine(Player q) {
        StringBuilder sb = new StringBuilder("more p" + q.index + " grp=" + q.groupId + " qp=" + q.questPoints + " ct=" + q.combatTimer + " shot="
                + q.lastShot + " skull=" + (q.skullEvent != null) + " psn=" + (q.poisonEvent != null) + " mute=" + q.flags.muteExpires()
                + " cannon=" + (q.cannonEvent != null) + " tele=" + q.teleporting + " app=" + q.appearanceChanged + " moved=" + q.lastMoved
                + " xp=");
        for (long xp : q.xp) {
            sb.append(xp).append('.');
        }
        sb.append(" quests=");
        for (Map.Entry<Integer, Integer> e : q.quests.entrySet()) {
            sb.append(e.getKey()).append('=').append(e.getValue()).append(';');
        }
        sb.append(" order=");
        for (int id : q.questIterationOrder()) {
            sb.append(id).append(',');
        }
        return sb.toString();
    }

    static String said(Mob.ChatLine chat) {
        return chat == null ? "-" : HEX.formatHex(chat.message().getBytes(StandardCharsets.UTF_8)) + ">" + name(chat.recipient());
    }

    /** What a script changes of a player that its line leaves out. */
    static String scriptedLine(Player q) {
        return "script p" + q.index + " menu=" + (q.menuHandler != null) + " opt=" + q.option + " cancel=" + q.canceledMenuHandler + " early="
                + q.multiEndedEarly + " shop=" + (q.shop == null ? "-" : "" + world.shops.indexOf(q.shop)) + " batch=" + (q.batch != null)
                + " said=" + said(q.chat);
    }

    /** A watched NPC's part in a script. */
    static String scriptedNpcLine(Npc n) {
        return "script n" + n.index + " id=" + n.id + " at=" + n.x + "," + n.y + " busy=" + n.busy + " with=" + name(n.interactingPlayer)
                + " wants=" + n.playerWantsNpc + " menu=" + n.multiTimeout + " said=" + said(n.chat);
    }

    /** The NPCs within 8 tiles of a watched tile, by index. */
    static List<Npc> watchedNpcs() {
        List<Npc> near = new ArrayList<>();
        for (Npc n : world.npcs) {
            if (n == null) {
                continue;
            }
            for (int[] t : watched) {
                if (Math.abs(n.x - t[0]) <= 8 && Math.abs(n.y - t[1]) <= 8) {
                    near.add(n);
                    break;
                }
            }
        }
        return near;
    }

    /** The NPCs within 8 tiles of a watched tile, by index. */
    static String npcsLine() {
        StringBuilder sb = new StringBuilder("npcs ");
        for (Npc n : world.npcs) {
            if (n == null) {
                continue;
            }
            for (int[] t : watched) {
                if (Math.abs(n.x - t[0]) <= 8 && Math.abs(n.y - t[1]) <= 8) {
                    sb.append(n.index).append(':').append(n.id).append('@').append(n.x).append(',').append(n.y).append(n.shouldRespawn ? "" : "/once")
                            .append(n.removed ? "/removed" : "").append(' ');
                    break;
                }
            }
        }
        return sb.toString();
    }

    static String object(WorldObject o) {
        return o == null ? "-" : o.id() + "/" + o.direction() + "/" + o.type();
    }

    static void changed(String who, String line) {
        if (!line.equals(written.put(who, line))) {
            out.println(line);
        }
    }

    /** Each player's line where it differs from the last one written for it, what its outbox took, the watched tiles and the streams drawn. */
    static void dump() {
        for (Player q : players) {
            if (q == null) {
                continue;
            }
            changed("p" + q.index, playerLine(q));
            if (extended) {
                changed("more p" + q.index, moreLine(q));
            }
            if (scripted) {
                changed("script p" + q.index, scriptedLine(q));
            }
            byte[] sent = q.out.take();
            if (sent.length != 0) {
                out.println("out p" + q.index + " " + HEX.formatHex(sent));
            }
        }
        for (int[] t : watched) {
            StringBuilder sb = new StringBuilder("ground " + t[0] + "," + t[1] + " ");
            for (GroundItem g : world.ground.at(t[0], t[1])) {
                sb.append(g.id).append('*').append(g.amount).append(g.noted ? "n" : "").append('/').append(g.owner).append('.');
            }
            changed("g" + t[0] + "," + t[1], sb.toString());
        }
        if (extended) {
            changed("npcs", npcsLine());
            for (int[] t : watched) {
                changed("o" + t[0] + "," + t[1], "obj " + t[0] + "," + t[1] + " " + object(world.sceneryChanges.at(t[0], t[1])) + " "
                        + object(world.sceneryChanges.sceneryAt(t[0], t[1])));
            }
        }
        if (scripted) {
            for (Npc n : watchedNpcs()) {
                changed("script n" + n.index, scriptedNpcLine(n));
            }
        }
        for (Streams.Row r : world.streams.drawn(true)) {
            out.println("rng " + r.purpose() + " " + r.owner() + " " + r.counter());
        }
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
                if (!(q.unregistering && q.loggedIn) && q.appearanceChanged) {
                    q.appearanceId++;
                }
            } catch (RuntimeException e) {
                // A turn that threw ends the player's events: the server would have stopped there.
                out.println("p" + q.index + " " + thrown(e));
                world.events.stopPlayer(q);
            }
        }
        world.events.runNonPlayer();
        world.events.cleanup();
        dump();
        for (Player q : players) {
            if (q != null) {
                q.hasMoved = false;
                q.teleporting = false;
                q.spriteChanged = false;
                q.appearanceChanged = false;
                if (scripted) {
                    q.chat = null;
                    q.pluginChat = false;
                }
            }
        }
        if (scripted) {
            for (Npc n : watchedNpcs()) {
                n.chat = null;
                n.pluginChat = false;
            }
        }
        world.advanceTick();
    }

    static Inbound.Op op(String s) {
        return Inbound.Op.valueOf(s);
    }

    static Inbound.Point point(String x, String y) throws Exception {
        var c = Inbound.Point.class.getDeclaredConstructors()[0];
        c.setAccessible(true);
        return (Inbound.Point) c.newInstance(n(x), n(y));
    }

    /** A parsed packet by its record's name, its operation and its fields in their order. */
    static Inbound inbound(String[] a) throws Exception {
        Inbound.Op op = op(a[3]);
        return switch (a[2]) {
            case "NoPayload" -> new Inbound.NoPayload(op);
            case "TargetMob" -> new Inbound.TargetMob(op, n(a[4]));
            case "TargetObject" -> new Inbound.TargetObject(op, point(a[4], a[5]), n(a[6]));
            case "TargetPosition" -> new Inbound.TargetPosition(op, point(a[4], a[5]), n(a[6]));
            case "ItemOnMob" -> new Inbound.ItemOnMob(op, n(a[4]), n(a[5]));
            case "ItemOnObject" -> new Inbound.ItemOnObject(op, point(a[4], a[5]), n(a[6]), n(a[7]), n(a[8]));
            case "ItemOnGroundItem" -> new Inbound.ItemOnGroundItem(op, point(a[4], a[5]), n(a[6]), n(a[7]));
            case "ItemOnItem" -> new Inbound.ItemOnItem(op, n(a[4]), n(a[5]));
            case "ItemCommand" -> new Inbound.ItemCommand(op, n(a[4]), n(a[5]), n(a[6]), n(a[7]));
            case "Equip" -> new Inbound.Equip(op, n(a[4]));
            case "Prayer" -> new Inbound.Prayer(op, n(a[4]));
            case "CombatStyle" -> new Inbound.CombatStyle(op, n(a[4]));
            case "Command" -> new Inbound.Command(op, new String(HEX.parseHex(a[4]), StandardCharsets.UTF_8));
            case "Report" -> new Inbound.Report(op, a[4].equals("-") ? "" : new String(HEX.parseHex(a[4]), StandardCharsets.UTF_8), n(a[5]),
                    n(a[6]));
            case "MenuOption" -> new Inbound.MenuOption(op, n(a[4]));
            case "Walk" -> new Inbound.Walk(op, point(a[4], a[5]), List.of());
            case "Shop" -> new Inbound.Shop(op, n(a[4]), n(a[5]), n(a[6]), n(a[7]));
            case "PlayerAppearance" -> new Inbound.PlayerAppearance(op, n(a[4]), n(a[5]), n(a[6]), n(a[7]), n(a[8]), n(a[9]), n(a[10]), n(a[11]),
                    n(a[12]), n(a[13]), n(a[14]), n(a[15]));
            default -> throw new IllegalArgumentException(a[2]);
        };
    }

    static void exec(Path dataRoot, String[] a) throws Exception {
        switch (a[0]) {
            case "world" -> build(dataRoot, a);
            case "player" -> {
                int k = n(a[1]);
                Player q = new Player("p" + k, 500 + k, fastrsc.server.login.SkillTable.of(world.config).count(), world.image.definitions().prayers().size());
                q.index = k;
                q.x = n(a[2]);
                q.y = n(a[3]);
                q.membership.admitted();
                q.loggedIn = true;
                java.util.Arrays.fill(q.level, 1);
                java.util.Arrays.fill(q.maxLevel, 1);
                q.profile = ClientProfile.of(n(a[4]), new ClientProfile.LoginLimits(1400, 800, 1200, 220, 300, 10, false), false);
                ClientProfile.Family f = q.profile.family();
                if (f == ClientProfile.Family.CUSTOM) {
                    // The limitations a custom client sends after its login (Logins.java:3416), the profile's ids and
                    // LoginRequest.worldLimits' lengths for the rest: content's view of the client reads them.
                    var d = world.image.definitions();
                    q.clientLimits = new fastrsc.server.login.LoginRequest.ClientLimits(300, 1400, 800, 1200, d.prayers().size() - 1,
                            d.spells().size() - 1, fastrsc.server.login.SkillTable.of(world.config).count() - 1, 100, 100,
                            d.tiles().size() - 1, 220, 1, 10, 10, 9, 14, 60, 40, 1, 20, 1200, "\n", false);
                }
                switch (Codecs.framing(f)) {
                    case CUSTOM -> {}
                    case ISAAC -> q.out.authentic(new Isaac(new int[] {k + 1, 2, 3, 4}), f);
                    case CLEAR, U16 -> q.out.plain(Codecs.framing(f), Codecs.generator(f, world));
                }
                var restore = fastrsc.server.player.PlayerStatRestore.class.getDeclaredConstructor(GameWorld.class, Player.class,
                        fastrsc.server.login.SkillTable.class);
                restore.setAccessible(true);
                q.statRestore = restore.newInstance(world, q, fastrsc.server.login.SkillTable.of(world.config));
                world.regions.moved(q);
                players[k] = q;
            }
            case "place" -> {
                Player q = p(a[1]);
                q.x = n(a[2]);
                q.y = n(a[3]);
                world.regions.moved(q);
            }
            case "stat" -> {
                Player q = p(a[1]);
                q.level[n(a[2])] = n(a[3]);
                q.maxLevel[n(a[2])] = n(a[4]);
            }
            case "inv" -> {
                Player q = p(a[1]);
                q.inventory.add(q.inventory.size(), new Item(n(a[2]), n(a[3]), b(a[4]), b(a[5])));
            }
            case "eq" -> p(a[1]).equipment[n(a[2])] = new Item(n(a[3]), n(a[4]), false, true);
            case "worn" -> p(a[1]).wornItems[n(a[2])] = n(a[3]);
            case "bank" -> {
                Player q = p(a[1]);
                q.bank.add(q.bank.size(), new Item(n(a[2]), n(a[3]), false, false));
            }
            case "set" -> {
                Player q = p(a[1]);
                switch (a[2]) {
                    case "busy" -> q.busy = b(a[3]);
                    case "changing" -> q.changingAppearance = b(a[3]);
                    case "male" -> q.male = b(a[3]);
                    case "iron" -> q.ironMan = n(a[3]);
                    case "lastlogin" -> q.lastLogin = Long.parseLong(a[3]);
                    case "ip" -> q.loginIp = a[3];
                    case "group" -> q.groupId = n(a[3]);
                    case "fatigue" -> q.fatigue = n(a[3]);
                    case "skins" -> {
                        q.unlockedSkinColours = new boolean[n(a[3])];
                        java.util.Arrays.fill(q.unlockedSkinColours, b(a[4]));
                    }
                    case "ctimer" -> q.combatTimer = world.gameTime() + Long.parseLong(a[3]);
                    case "ranaway" -> q.ranAwayTimer = world.tick() + Long.parseLong(a[3]);
                    default -> throw new IllegalArgumentException(a[2]);
                }
            }
            case "npcset" -> {
                Npc x = world.npcs[n(a[1])];
                switch (a[2]) {
                    case "busy" -> x.busy = b(a[3]);
                    case "ctimer" -> x.combatTimer = world.gameTime() + Long.parseLong(a[3]);
                    case "ranaway" -> x.ranAwayTimer = world.tick() + Long.parseLong(a[3]);
                    default -> throw new IllegalArgumentException(a[2]);
                }
            }
            case "cache" -> p(a[1]).cache.put(a[2], switch (a[3]) {
                case "b" -> (Object) b(a[4]);
                case "s" -> new String(HEX.parseHex(a[4]), StandardCharsets.UTF_8);
                case "l" -> Long.parseLong(a[4]);
                default -> n(a[4]);
            });
            case "uncache" -> p(a[1]).cache.remove(a[2]);
            case "pray" -> p(a[1]).prayers[n(a[2])] = b(a[3]);
            case "quest" -> p(a[1]).quests.put(n(a[2]), n(a[3]));
            case "stage" -> p(a[1]).setQuestStage(n(a[2]), n(a[3]));
            case "npc" -> {
                int x = n(a[2]);
                int y = n(a[3]);
                int r = n(a[4]);
                Npc s = world.registerNpc(new NpcLoc(n(a[1]), x, y, x - r, x + r, y - r, y + r));
                out.println("npc " + s.index);
            }
            case "drop" -> {
                world.dropItem(n(a[1]), n(a[2]), b(a[3]), a[6].equals("-") ? null : p(a[6]), n(a[4]), n(a[5]), false, 100);
            }
            case "watch" -> watched.add(new int[] {n(a[1]), n(a[2])});
            case "testsetup" -> {
                // The engine's own TestSetup after the recording class, with the test capability on or off.
                extended = true;
                Settings settings = Settings.read(ConfSettings.empty().override(Map.of("test_capability", a[1].equals("1") ? "true" : "false")),
                        world.config.game().gameTick(), true);
                Class<?> fixture = Class.forName("fastrsc.server.player.TestSetup");
                var make = fixture.getDeclaredConstructor(GameWorld.class, WorldEntry.class, Items.class);
                make.setAccessible(true);
                var commands = fastrsc.server.player.Commands.class.getDeclaredConstructor(GameWorld.class, Settings.class, fixture);
                commands.setAccessible(true);
                Object made = commands.newInstance(world, settings, make.newInstance(world, entry, items));
                var testSetup = made.getClass().getDeclaredMethod("testSetup");
                testSetup.setAccessible(true);
                Map<String, Content.Native> all = new LinkedHashMap<>(natives);
                all.put("com.openrsc.server.plugins.authentic.commands.TestSetup", (Content.Native) testSetup.invoke(made));
                packets.triggers(new CoreTriggers(world, combat, items, all));
            }
            case "skull" -> fastrsc.server.player.Skulls.addSkull(world, p(a[1]), Long.parseLong(a[2]));
            case "poison" -> {
                Player q = p(a[1]);
                q.poisonDamage = n(a[2]);
                combat.poison.start(q);
            }
            case "cure" -> fastrsc.server.combat.Poison.cure(p(a[1]));
            case "mute" -> {
                Player q = p(a[1]);
                q.flags = q.flags.with(fastrsc.server.persist.CharacterStore.Flag.MUTE_EXPIRES, a[2].equals("-") ? null : Long.valueOf(a[2]));
            }
            case "scenery" -> world.sceneryChanges.register(new fastrsc.world.spawn.SceneryLoc(n(a[1]), n(a[2]), n(a[3]), n(a[4]), n(a[5])));
            case "lab" -> out.println("lab " + fastrsc.server.player.LabCharacter.state(world, p(a[1])));
            case "labquests" -> out.println("labquests " + fastrsc.server.player.LabCharacter.quests());
            case "native" -> {
                nativeBlocks.clear();
                for (int i = 1; i < a.length; i++) {
                    nativeBlocks.add(a[i]);
                }
            }
            case "in" -> {
                Player q = p(a[1]);
                Inbound in = inbound(a);
                try {
                    packets.handle(q, in);
                    out.println("in ok");
                } catch (RuntimeException e) {
                    out.println("in " + thrown(e));
                }
                dump();
            }
            case "tick" -> {
                for (int i = a.length > 1 ? n(a[1]) : 1; i > 0; i--) {
                    tick();
                }
            }
            case "dump" -> dump();
            // The update phase (GameServer.tick's phase 8): each player's view brought up to date and sent.
            case "view" -> {
                updater.startUpdates();
                for (Player q : players) {
                    if (q != null) {
                        updater.sendUpdatePackets(q);
                    }
                }
                dump();
            }
            // What the join's "Login Player" event starts after sendLogin (LoginRequest.java:148).
            case "joined" -> fastrsc.server.player.PlayerEvents.joined(world, p(a[1]), combat, items);
            // An account of the players table, as the staff index loads it at boot.
            case "account" -> world.staffIndex.put(new fastrsc.server.persist.StaffIndex.Entry(Long.parseLong(a[1]),
                    new String(HEX.parseHex(a[2]), StandardCharsets.UTF_8), 10, 0, null, null, 0, 3, null, null));
            // What a logout does to the player's events (GameServer.java:1584).
            case "stopevents" -> world.events.stopPlayer(p(a[1]));
            case "shop" -> {
                fastrsc.server.model.Shop shop = world.shops.get(n(a[1]));
                StringBuilder sb = new StringBuilder("shop " + a[1] + " cycle=" + shop.onCycle() + " stock=");
                for (int i = 0; i < shop.getShopSize(); i++) {
                    sb.append(shop.getShopItem(i).id).append('*').append(shop.getShopItem(i).amount).append('.');
                }
                out.println(sb);
            }
            case "shops" -> out.println("shops " + world.shops.size());
            default -> throw new IllegalArgumentException("no such operation: " + a[0]);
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
