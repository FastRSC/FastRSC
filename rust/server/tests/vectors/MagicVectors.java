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
 * Runs a magic, ranged or death script against the Java server's own {@code Packets}, {@code Death} and
 * {@code NpcDeath}: players built directly and placed in a world of the data root, each given parsed packets (the
 * spells and the attacks among them), fights started and mobs killed outright, and after each step and each tick
 * every player's and every made NPC's line where it changed, what each outbox took as the client's bytes, the ground
 * items of the tiles the script watches with their owners, the game log's rows and the streams drawn.
 * tests/magic.rs holds the Rust port to it line by line.
 *
 * <p>The plugin seam is the core's triggers with one recording class, which blocks the triggers the script names.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/MagicVectors.java run <data root>
 * rust/server/tests/vectors/magic-spells-uranium.script > rust/server/tests/vectors/magic-spells-uranium.txt}; the
 * scripts are magic_scripts.py's.
 */
public final class MagicVectors {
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
    static Combat combat;
    static final List<Npc> made = new ArrayList<>();
    static Player[] players;
    static final java.util.Set<String> nativeBlocks = new java.util.HashSet<>();
    static final Map<String, String> written = new HashMap<>();
    static final List<int[]> watched = new ArrayList<>();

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
        made.clear();
        nativeBlocks.clear();
        players = new Player[PLAYERS];
        walking = new Walking(world);
        Movement movement = new Movement(world, walking, new Pathing(world));
        actions = new Actions(movement);
        WorldEntry entry = new WorldEntry(world, new ViewUpdater(world));
        Settings settings = Settings.read(ConfSettings.empty(), config.game().gameTick(), true);
        packets = new Packets(world, settings, entry, walking, actions, i -> players[i], p -> true, p -> {});
        combat = (Combat) field(packets, "combat");
        Items items = (Items) field(packets, "items");
        NpcAi npcAi = new NpcAi(world);
        npcAi.wire(movement, combat, actions::resetAll, world.crowns);
        world.resetCombat = combat::resetCombatEvent;
        world.npcRetreat = npcAi::retreat;
        world.saveMaxSkill = (p, skill, level) -> {};
        world.globalChatEligible = p -> {};
        fastrsc.server.npc.NpcStatRestore statRestore = new fastrsc.server.npc.NpcStatRestore(world);
        world.npcRespawned = statRestore::respawned;
        world.npcStatSet = statRestore::resyncStat;
        world.onlinePlayer = MagicVectors::onlineByHash;
        world.saveTogether = (p, q) -> out.println("saveTogether " + p.username + " " + q.username);
        // The deaths' rows: the generic log, and the live feed's of a kill and of a rank lost.
        world.gameLogs.tap = row -> {
            String table = row.table().toString();
            String last = String.valueOf(row.values().get(row.values().size() - 1));
            if (table.equals("GENERIC_LOGS") || table.equals("LIVE_FEEDS") && (last.startsWith("has PKed ") || last.startsWith("has died "))) {
                out.println("gamelog " + table + " " + row.actor() + " " + row.target() + " "
                        + HEX.formatHex(String.valueOf(row.values()).getBytes(StandardCharsets.UTF_8)));
            }
        };
        Map<String, Content.Native> natives = new LinkedHashMap<>();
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
        Triggers core = new CoreTriggers(world, combat, items, natives);
        // "pass:TRIGGER" in the script's list: the content lets that trigger through to the engine.
        packets.triggers((trigger, player, data) -> !nativeBlocks.contains("pass:" + trigger.name()) && core.handle(trigger, player, data));
        fastrsc.server.npc.NpcDeath npcDeath = new fastrsc.server.npc.NpcDeath(world, packets.triggers(),
                new fastrsc.server.player.Experience(world), new fastrsc.server.npc.NpcDeath.Players() {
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
                        return new Player(fastrsc.server.login.Logins.hashToUsername(usernameHash), usernameHash,
                                fastrsc.server.login.SkillTable.of(world.config).count(), 0);
                    }

                    @Override
                    public boolean give(Player p, int id, int amount, boolean noted) {
                        return items.inventoryAdd(p, id, amount, noted, true);
                    }
                });
        fastrsc.server.player.Death death = new fastrsc.server.player.Death(world, items, entry, combat, actions, () -> {
            List<Player> in = new ArrayList<>();
            for (Player q : players) {
                if (q != null) {
                    in.add(q);
                }
            }
            return in;
        });
        death.duelDrop = packets::duelDropOnDeath;
        death.tutorialSkip = packets::skipTutorial;
        combat.deaths = (killed, killer) -> {
            if (killed instanceof Npc n) {
                npcDeath.killedBy(n, killer);
            } else {
                death.killedBy((Player) killed, killer);
            }
        };
    }

    static Player onlineByHash(long hash) {
        for (Player q : players) {
            if (q != null && q.usernameHash == hash) {
                return q;
            }
        }
        return null;
    }

    static Mob mob(String s) {
        return s.equals("-") ? null : s.charAt(0) == 'p' ? players[n(s.substring(1))] : world.npcs[n(s.substring(1))];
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
        sb.append(" killed=").append(q.killed).append(" kt=").append(q.killType).append(" skull=").append(q.skullEvent != null)
                .append(" charge=").append(q.chargeEvent != null).append(" pk=").append(q.pkKills).append('/').append(q.pkDeaths)
                .append(" cast=").append(q.lastSpellCast).append(" range=").append(q.canRangeAgain).append(" hc=").append(q.ironManHcDeath)
                .append(" re=").append(q.rangeEvent != null).append(" te=").append(q.throwingEvent != null).append(" dmg=")
                .append(q.damageUpdate == Mob.NO_DAMAGE ? "-" : "" + q.damageUpdate).append(" opp=").append(name(q.opponent))
                .append(" proj=").append(q.projectile == null ? "-" : name(q.projectile.victim()) + "/" + q.projectile.type())
                .append(" poison=").append(q.poisonDamage).append('/').append(q.poisonEvent != null).append(" attr=");
        for (String key : new java.util.TreeSet<>(q.attributes.keySet())) {
            sb.append(key).append(';');
        }
        sb.append(" duel=").append(q.duel.active).append('/').append(name(q.duel.recipient)).append('/').append(q.duel.offer.size());
        return sb.toString();
    }

    static String npcLine(Npc x) {
        StringBuilder sb = new StringBuilder("n" + x.index + " id=" + x.id + " at=" + x.x + "," + x.y + " sprite=" + x.sprite + " removed="
                + x.removed + " respawning=" + x.respawning + " busy=" + x.busy + " dmg=" + (x.damageUpdate == Mob.NO_DAMAGE ? "-" : "" + x.damageUpdate)
                + " opp=" + name(x.opponent) + " poison=" + x.poisonDamage + "/" + (x.poisonEvent != null) + " chat="
                + (x.chat == null ? "-" : HEX.formatHex(x.chat.message().getBytes(StandardCharsets.UTF_8)) + "/" + name(x.chat.recipient())) + " lv=");
        for (int s = 0; s < x.level.length; s++) {
            sb.append(x.level[s]).append('.');
        }
        return sb.toString();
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
            byte[] sent = q.out.take();
            if (sent.length != 0) {
                out.println("out p" + q.index + " " + HEX.formatHex(sent));
            }
        }
        for (Npc x : made) {
            changed("n" + x.index, npcLine(x));
        }
        for (int[] t : watched) {
            StringBuilder sb = new StringBuilder("ground " + t[0] + "," + t[1] + " ");
            for (GroundItem g : world.ground.at(t[0], t[1])) {
                sb.append(g.id).append('*').append(g.amount).append(g.noted ? "n" : "").append('/').append(g.owner).append('/').append(g.killedByMob)
                        .append('/').append(g.playerKill ? "k" : "").append(g.killerHash).append('.');
            }
            changed("g" + t[0] + "," + t[1], sb.toString());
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
            case "Spell" -> new Inbound.Spell(op, n(a[4]), n(a[5]), a[6].equals("-") ? null : point(a[6], a[7]), 0);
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
                    case "group" -> q.groupId = n(a[3]);
                    case "fatigue" -> q.fatigue = n(a[3]);
                    case "skins" -> {
                        q.unlockedSkinColours = new boolean[n(a[3])];
                        java.util.Arrays.fill(q.unlockedSkinColours, b(a[4]));
                    }
                    case "ctimer" -> q.combatTimer = world.gameTime() + Long.parseLong(a[3]);
                    case "ranaway" -> q.ranAwayTimer = world.tick() + Long.parseLong(a[3]);
                    case "skull" -> fastrsc.server.player.Skulls.addSkull(world, q, Long.parseLong(a[3]));
                    case "charge" -> {
                        var add = Class.forName("fastrsc.server.player.Magic").getDeclaredMethod("addCharge", GameWorld.class, Player.class, long.class);
                        add.setAccessible(true);
                        add.invoke(null, world, q, Long.parseLong(a[3]));
                    }
                    case "killtype" -> q.killType = n(a[3]);
                    case "lastcast" -> q.lastSpellCast = world.wallTime() + Long.parseLong(a[3]);
                    case "loggedin" -> q.loggedIn = b(a[3]);
                    case "restriction" -> q.ironManRestriction = n(a[3]);
                    default -> throw new IllegalArgumentException(a[2]);
                }
            }
            case "duel" -> {
                Player q = p(a[1]);
                q.duel.recipient = p(a[2]);
                q.duel.active = b(a[3]);
                for (int i = 0; i < 4; i++) {
                    q.duel.options[i] = a[4].charAt(i) == '1';
                }
            }
            case "stake" -> p(a[1]).duel.offer.add(new Item(n(a[2]), n(a[3]), b(a[4]), false));
            case "batch" -> {
                Player q = p(a[1]);
                switch (a[2]) {
                    case "new" -> q.batch = new fastrsc.server.player.Batch(world, q);
                    case "init" -> q.batch.initialize(n(a[3]));
                    case "start" -> q.batch.start();
                    case "update" -> q.batch.update();
                    case "stop" -> q.batch.stop();
                    case "loc" -> q.batch.setLocation(n(a[3]), n(a[4]));
                    case "op" -> q.npcInteraction = b(a[3]) ? Npc.Interaction.NPC_OP : null;
                    default -> throw new IllegalArgumentException(a[2]);
                }
                out.println("batch first=" + q.batch.isFirstInBatch() + " bar=" + q.batch.isShowingBar() + " done=" + q.batch.isComplete());
                dump();
            }
            case "fight" -> combat.startCombat(mob(a[1]), mob(a[2]));
            case "kill" -> {
                try {
                    combat.deaths.killed(mob(a[1]), mob(a[2]));
                    out.println("kill ok");
                } catch (RuntimeException e) {
                    out.println("kill " + thrown(e));
                }
                dump();
            }
            case "npcset" -> {
                Npc x = world.npcs[n(a[1])];
                switch (a[2]) {
                    case "busy" -> x.busy = b(a[3]);
                    case "level" -> x.level[n(a[3])] = n(a[4]);
                    case "ctimer" -> x.combatTimer = world.gameTime() + Long.parseLong(a[3]);
                    case "ranaway" -> x.ranAwayTimer = world.tick() + Long.parseLong(a[3]);
                    default -> throw new IllegalArgumentException(a[2]);
                }
            }
            case "cache" -> p(a[1]).cache.put(a[2].replace('+', ' '), a[3].equals("b") ? (Object) b(a[4]) : a[3].equals("s") ? (Object) a[4] : (Object) n(a[4]));
            case "uncache" -> p(a[1]).cache.remove(a[2]);
            case "pray" -> p(a[1]).prayers[n(a[2])] = b(a[3]);
            case "quest" -> p(a[1]).quests.put(n(a[2]), n(a[3]));
            case "npc" -> {
                int x = n(a[2]);
                int y = n(a[3]);
                int r = n(a[4]);
                Npc s = world.registerNpc(new NpcLoc(n(a[1]), x, y, x - r, x + r, y - r, y + r));
                made.add(s);
                out.println("npc " + s.index);
            }
            case "drop" -> {
                world.dropItem(n(a[1]), n(a[2]), b(a[3]), a[6].equals("-") ? null : p(a[6]), n(a[4]), n(a[5]), false, 100);
            }
            case "watch" -> watched.add(new int[] {n(a[1]), n(a[2])});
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
