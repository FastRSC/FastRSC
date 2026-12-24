import fastrsc.content.api.Server;
import fastrsc.content.api.ServerConfiguration;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.external.EntityHandler;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.Skills;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.Entity;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.world.World;
import fastrsc.server.Settings;
import fastrsc.server.action.Actions;
import fastrsc.server.action.Content;
import fastrsc.server.action.Movement;
import fastrsc.server.combat.Combat;
import fastrsc.server.event.GameEvent;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Player;
import fastrsc.server.npc.NpcAi;
import fastrsc.server.npc.Pathing;
import fastrsc.server.player.Items;
import fastrsc.server.player.Packets;
import fastrsc.server.player.Walking;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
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
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.TreeMap;

/**
 * Runs a script of facade calls against the Java content API: players built directly and placed in a world of the
 * data root, the content API's world over it, and each call's answer or the class it threw, then every player's and
 * every made NPC's line where it changed, what each outbox took as the client's bytes, the watched tiles' ground items
 * and the streams drawn. tests/facade_model.rs makes the same calls through the Rust facade and compares line by line.
 *
 * <p>From the checkout, on JDK 27, with the server's jar built ({@code :server:jar}):
 * {@code java -Xmx1500m -XX:-OmitStackTraceInFastThrow --add-exports java.base/jdk.internal.vm=ALL-UNNAMED -cp
 * server/build/libs/fastrsc-server.jar rust/content-api/tests/vectors/FacadeModelVectors.java <data root>
 * rust/content-api/tests/vectors/facade-model-cabbage.script > rust/content-api/tests/vectors/facade-model-cabbage.txt},
 * and the same of {@code facade-model-uranium}. The scripts are facade_scripts.py's
 * ({@code python3 rust/content-api/tests/vectors/facade_scripts.py rust/content-api/tests/vectors}), each naming its
 * own conf. An NPC is never killed: its death is its drops, which are the plugins' tables.
 */
public final class FacadeModelVectors {
    static final long SEED = 20260112L;
    static final long CLOCK_ORIGIN = 1_750_000_000_000L;
    static final int PLAYERS = 2000;
    static final HexFormat HEX = HexFormat.of();
    static PrintStream out;
    static GameWorld world;
    static World api;
    static Player[] players;
    static final Map<Integer, Npc> npcs = new TreeMap<>();
    static final Map<String, String> written = new HashMap<>();
    static final List<int[]> watched = new ArrayList<>();
    static final List<Item> items = new ArrayList<>();
    static final List<GameObject> objects = new ArrayList<>();
    static final List<GroundItem> grounds = new ArrayList<>();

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
        // The world list's lookup by name, as the server's own answers it for the players the script made.
        world.firstOnlineByIndex = hash -> {
            for (Player q : players) {
                if (q != null && q.usernameHash == hash) {
                    return q;
                }
            }
            return null;
        };
        if (a[2].equals("1")) {
            world.populate();
        }
        written.clear();
        watched.clear();
        npcs.clear();
        items.clear();
        objects.clear();
        grounds.clear();
        players = new Player[PLAYERS];
        Walking walking = new Walking(world);
        Movement movement = new Movement(world, walking, new Pathing(world));
        Actions actions = new Actions(movement);
        WorldEntry entry = new WorldEntry(world, new ViewUpdater(world));
        Settings settings = Settings.read(ConfSettings.empty(), config.game().gameTick(), true);
        Packets packets = new Packets(world, settings, entry, walking, actions, i -> players[i], p -> true, p -> {});
        Combat combat = (Combat) field(packets, "combat");
        Items engineItems = (Items) field(packets, "items");
        NpcAi npcAi = new NpcAi(world);
        npcAi.wire(movement, combat, actions::resetAll, world.crowns);
        fastrsc.server.player.Death death = new fastrsc.server.player.Death(world, engineItems, entry, combat, actions, () -> {
            List<Player> in = new java.util.ArrayList<>();
            for (Player q : players) {
                if (q != null) {
                    in.add(q);
                }
            }
            return in;
        });
        death.duelDrop = packets::duelDropOnDeath;
        death.tutorialSkip = packets::skipTutorial;
        // An NPC's death is its drops, which are the plugins' tables: no script here kills one.
        combat.deaths = (killed, killer) -> death.killedBy((Player) killed, killer);
        world.resetCombat = combat::resetCombatEvent;
        world.npcRetreat = npcAi::retreat;
        world.saveMaxSkill = (p, skill, level) -> {};
        world.globalChatEligible = p -> {};
        Skill.init(world.skills.names());
        Server server = new Server(new ServerConfiguration(world.config, settings), new EntityHandler(world.image.definitions()),
                new fastrsc.content.api.event.rsc.handler.GameEventHandler(world.events),
                new fastrsc.content.api.util.languages.I18NService(dataRoot),
                new fastrsc.content.api.constants.Constants(new fastrsc.content.api.constants.Skills(world.skills)));
        Content.Engine handlers = new Content.Engine(world, settings, engineItems, combat, actions, entry, i -> players[i], List::of, List.of(),
                Map.of(), dataRoot, null, null, null, null, null);
        api = new World(server, handlers);
    }

    static int n(String s) {
        return Integer.parseInt(s);
    }

    static boolean b(String s) {
        return s.equals("t");
    }

    static String text(String s) {
        return s.equals("-") ? null : new String(HEX.parseHex(s.substring(1)), StandardCharsets.UTF_8);
    }

    static fastrsc.content.api.model.entity.player.Player player(String s) {
        return s.equals("-") ? null : api.player(players[n(s.substring(1))]);
    }

    static fastrsc.content.api.model.entity.npc.Npc npc(String s) {
        return s.equals("-") ? null : api.npc(npcs.get(n(s.substring(1))));
    }

    static Mob mob(String s) {
        return s.equals("-") ? null : s.charAt(0) == 'p' ? player(s) : npc(s);
    }

    static Entity entity(String s) {
        return switch (s.charAt(0)) {
            case '-' -> null;
            case 'p', 'n' -> mob(s);
            case 'o' -> objects.get(n(s.substring(1)));
            default -> grounds.get(n(s.substring(1)));
        };
    }

    static Item item(String s) {
        return s.equals("-") ? null : items.get(n(s.substring(1)));
    }

    static Point point(String s) {
        if (s.equals("-")) {
            return null;
        }
        int comma = s.indexOf(',');
        return new Point(n(s.substring(0, comma)), n(s.substring(comma + 1)));
    }

    static Skill skill(String s) throws Exception {
        return (Skill) Skill.class.getField(s.substring(1)).get(null);
    }

    static Skills skills(String s) {
        return s.charAt(0) == 'p' ? player(s).getSkills() : npc(s).getSkills();
    }

    static String name(fastrsc.server.model.Mob m) {
        if (m == null) {
            return "-";
        }
        return m instanceof Player q ? "p" + q.index : "n" + ((Npc) m).index;
    }

    static void item(StringBuilder sb, fastrsc.server.model.player.Item i) {
        sb.append(i.id).append('*').append(i.amount).append(i.noted ? "n" : "").append(i.wielded ? "w" : "").append('.');
    }

    static String chat(fastrsc.server.model.Mob m) {
        return m.chat == null ? "-" : HEX.formatHex(m.chat.message().getBytes(StandardCharsets.UTF_8)) + ">" + name(m.chat.recipient()) + (m.chat.typed() ? "t" : "");
    }

    /**
     * Whose saves commit together, by player index: the world's {@code link} as the logins keep it (Logins.link), which a
     * bare world has none of. A player on its own is its own.
     */
    static int[] joint = new int[8];

    static void link(Player a, Player b) {
        int from = joint[a.index], to = joint[b.index];
        for (int i = 0; i < joint.length; i++) {
            if (joint[i] == from) {
                joint[i] = to;
            }
        }
    }

    /** The first of the run's players whose saves commit with {@code q}'s; "-" for a player on its own. */
    static String joint(Player q) {
        int members = 0, first = -1;
        for (int i = 0; i < joint.length; i++) {
            if (joint[i] == joint[q.index]) {
                members++;
                first = first == -1 ? i : first;
            }
        }
        return members == 1 ? "-" : "p" + first;
    }

    static String playerLine(Player q) {
        StringBuilder sb = new StringBuilder("p" + q.index + " at=" + q.x + "," + q.y + " sprite=" + q.sprite + " busy=" + q.busy + " tele="
                + q.teleporting + " app=" + q.appearanceChanged + " fat=" + q.fatigue + " grp=" + q.groupId + " opp=" + name(q.opponent)
                + " ce=" + (q.combatEvent != null) + " ct=" + q.combatTimer + " dmg=" + q.damageUpdate + " q=" + q.walkQueue.size() + " worn=");
        for (int w : q.wornItems) {
            sb.append(w).append(',');
        }
        sb.append(" inv=");
        for (fastrsc.server.model.player.Item i : q.inventory) {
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
        for (fastrsc.server.model.player.Item i : q.bank) {
            item(sb, i);
        }
        sb.append(" lv=");
        for (int s = 0; s < q.level.length; s++) {
            sb.append(q.level[s]).append('/').append(q.maxLevel[s]).append('/').append(q.xp[s]).append('.');
        }
        sb.append(" quests=");
        for (Map.Entry<Integer, Integer> e : q.quests.entrySet()) {
            sb.append(e.getKey()).append('=').append(e.getValue()).append(';');
        }
        sb.append(" ev=");
        for (GameEvent e : world.events.playerEvents(q)) {
            sb.append(e.name().replace(' ', '_')).append(';');
        }
        sb.append(" im=").append(q.ironMan).append('/').append(q.ironManRestriction).append(" ca=").append(q.changingAppearance);
        sb.append(" chat=").append(chat(q)).append(" joint=").append(joint(q)).append(" ho=");
        for (fastrsc.server.persist.Handover h : q.handovers == null ? List.<fastrsc.server.persist.Handover>of() : q.handovers) {
            sb.append(h.pair()).append(':').append(h.giver()).append('>').append(h.taker()).append(':').append(h.item()).append('*')
                    .append(h.amount()).append(h.noted() ? "n" : "").append(':').append(h.cause()).append(';');
        }
        return sb.toString();
    }

    static String npcLine(Npc x) {
        StringBuilder sb = new StringBuilder("n" + x.index + " id=" + x.id + " at=" + x.x + "," + x.y + " sprite=" + x.sprite + " busy=" + x.busy
                + " tele=" + x.teleporting + " moved=" + x.hasMoved + " aggro=" + (x.state == NpcAi.State.AGGRO) + " target=" + name(x.target)
                + " removed=" + x.removed + " respawn=" + x.shouldRespawn + " unreg=" + x.unregistering + " ip=" + name(x.interactingPlayer)
                + " opp=" + name(x.opponent) + " ce=" + (x.combatEvent != null) + " ct=" + x.combatTimer + " dmg=" + x.damageUpdate + " lv=");
        for (int s = 0; s < x.level.length; s++) {
            sb.append(x.level[s]).append('/').append(x.maxLevel[s]).append('.');
        }
        sb.append(" chat=").append(chat(x));
        return sb.toString();
    }

    static void changed(String who, String line) {
        if (!line.equals(written.put(who, line))) {
            out.println(line);
        }
    }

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
        for (Npc x : npcs.values()) {
            changed("n" + x.index, npcLine(x));
        }
        for (int[] t : watched) {
            StringBuilder sb = new StringBuilder("ground " + t[0] + "," + t[1] + " ");
            for (fastrsc.server.model.GroundItem g : world.ground.at(t[0], t[1])) {
                sb.append(g.id).append('*').append(g.amount).append(g.noted ? "n" : "").append('/').append(g.owner).append(g.from == null ? "" : "@").append('.');
            }
            changed("g" + t[0] + "," + t[1], sb.toString());
        }
        for (Streams.Row r : world.streams.drawn(true)) {
            out.println("rng " + r.purpose() + " " + r.owner() + " " + r.counter());
        }
    }

    static String shown(Object o) {
        return switch (o) {
            case null -> "null";
            case String s -> "s" + HEX.formatHex(s.getBytes(StandardCharsets.UTF_8));
            case Point p -> "(" + p.getX() + "," + p.getY() + ")";
            case Item i -> "item " + i.getCatalogId() + "*" + i.getAmount() + (i.getNoted() ? "n" : "") + (i.isWielded() ? "w" : "");
            case Skill s -> s.name();
            case int[] v -> java.util.Arrays.toString(v);
            case Skill[] v -> java.util.Arrays.stream(v).map(Skill::name).toList().toString();
            case List<?> v -> v.stream().map(FacadeModelVectors::shown).toList().toString();
            case Integer _, Long _, Boolean _ -> o.toString();
            case fastrsc.content.api.model.entity.player.Player _, fastrsc.content.api.model.entity.npc.Npc _ -> thing(o);
            default -> "ok";
        };
    }

    /** One facade call, by the member's name and its overload's argument count where a name has several. */
    /** The player the calls act for, as an event made for it does; null for none. */
    static Player acting;
    static int savesAsked;

    static Object value(String s) {
        return switch (s.charAt(0)) {
            case '-' -> null;
            case 'i' -> Integer.valueOf(s.substring(2));
            case 'l' -> Long.valueOf(s.substring(2));
            case 'b' -> s.endsWith("t");
            default -> s.substring(2);
        };
    }

    static String view(java.util.Collection<?> all) {
        StringBuilder sb = new StringBuilder("[");
        for (Object o : all) {
            sb.append(thing(o)).append(' ');
        }
        return sb.append(']').toString();
    }

    static String thing(Object o) {
        return switch (o) {
            case null -> "null";
            case fastrsc.content.api.model.entity.player.Player q -> "p" + q.getIndex();
            case fastrsc.content.api.model.entity.npc.Npc q -> "n" + q.getIndex() + ":" + q.getID();
            case GameObject q -> q.getID() + "@" + q.getX() + "," + q.getY();
            case GroundItem q -> q.getID() + "*" + q.getAmount() + "@" + q.getX() + "," + q.getY();
            default -> throw new IllegalArgumentException(o.toString());
        };
    }

    static fastrsc.content.api.model.entity.npc.NpcInteraction interaction(String s) {
        return s.equals("-") ? null : fastrsc.content.api.model.entity.npc.NpcInteraction.valueOf(s.substring(1));
    }

    static String appearance(fastrsc.content.api.model.PlayerAppearance pa) {
        return pa.getSkinColour() + " " + pa.getTopColour() + " " + pa.getTrouserColour() + " " + pa.getSprite(0) + " " + pa.getSprite(1) + " "
                + pa.getSprite(2) + " " + pa.getSprite(5) + " " + java.util.Arrays.toString(pa.getSprites());
    }

    static Object call(String m, String[] a) throws Exception {
        switch (m) {
            case "Player.isUsing38CompatibleClient": return player(a[0]).isUsing38CompatibleClient();
            case "Player.isUsing39CompatibleClient": return player(a[0]).isUsing39CompatibleClient();
            case "Player.isUsing69CompatibleClient": return player(a[0]).isUsing69CompatibleClient();
            case "Player.getBankPinOptOut": return player(a[0]).getBankPinOptOut();
            case "Player.getBankPinOption": return player(a[0]).getBankPinOption();
            case "Player.getDatabaseID": return player(a[0]).getDatabaseID();
            case "Player.getID": return player(a[0]).getID();
            case "Player.getGlobalBlock": return player(a[0]).getGlobalBlock();
            case "Player.getShowReceipts": return player(a[0]).getShowReceipts();
            case "Player.toggleCacheInvisible": return player(a[0]).toggleCacheInvisible();
            case "Player.toggleCacheInvulnerable": return player(a[0]).toggleCacheInvulnerable();
            case "Player.setCacheInvisible": return player(a[0]).setCacheInvisible(b(a[1]));
            case "Player.setCacheInvulnerable": return player(a[0]).setCacheInvulnerable(b(a[1]));
            case "Player.setShowReceipts": player(a[0]).setShowReceipts(b(a[1])); return "void";
            case "Player.setChangingAppearance": player(a[0]).setChangingAppearance(b(a[1])); return "void";
            case "Player.setIronMan": player(a[0]).setIronMan(n(a[1])); return "void";
            case "Player.setIronManRestriction": player(a[0]).setIronManRestriction(n(a[1])); return "void";
            case "Player.setQolOptOut": player(a[0]).setQolOptOut(); return "void";
            case "Player.setCertOptOut": player(a[0]).setCertOptOut(); return "void";
            case "Player.isIronMan0": return player(a[0]).isIronMan();
            case "Player.equals": return player(a[0]).equals(entity(a[1]));
            case "Skills.setLevelTo": skills(a[0]).setLevelTo(n(a[1]), n(a[2])); return "void";
            case "Player.sendMemberErrorMessage": player(a[0]).sendMemberErrorMessage(); return "void";
            case "Player.getBankPinOptIn": return player(a[0]).getBankPinOptIn();
            case "Player.isJailed": return player(a[0]).isJailed();
            case "Mob.setAttribute": mob(a[0]).setAttribute(a[1], value(a[2])); return "void";
            case "Mob.removeAttribute": mob(a[0]).removeAttribute(a[1]); return "void";
            case "Mob.getAttributeInt": { Integer v = mob(a[0]).getAttribute(a[1], n(a[2])); return v; }
            case "Mob.getAttributeBool": { Boolean v = mob(a[0]).getAttribute(a[1], b(a[2])); return v; }
            case "Mob.getAttributeString": { String v = mob(a[0]).getAttribute(a[1]); return v; }
            case "Mob.getAttribute": { Object v = mob(a[0]).getAttribute(a[1]); return v == null ? "null" : v.getClass().getSimpleName() + ":" + v; }
            case "Mob.setChat": mob(a[0]).getUpdateFlags().setChatMessage(a[1].equals("-") ? null : new fastrsc.content.api.model.entity.update.ChatMessage(mob(a[0]), text(a[1]), mob(a[2]))); return "void";
            case "Player.setTypedChat": player(a[0]).getUpdateFlags().setChatMessage(new fastrsc.content.api.model.entity.update.ChatMessage(player(a[0]), text(a[1]))); return "void";
            case "Mob.setDamage": mob(a[0]).getUpdateFlags().setDamage(new fastrsc.content.api.model.entity.update.Damage(mob(a[1]), n(a[2]))); return "void";
            case "Player.setAppearanceChanged": player(a[0]).getUpdateFlags().setAppearanceChanged(b(a[1])); return "void";
            case "View.objects": return view(mob(a[0]).getViewArea().getGameObjectsInView());
            case "View.npcs": return view(mob(a[0]).getViewArea().getNpcsInView());
            case "View.players": return view(mob(a[0]).getViewArea().getPlayersInView());
            case "View.objectAt": return thing(mob(a[0]).getViewArea().getGameObject(point(a[1])));
            case "View.objectOf": return thing(mob(a[0]).getViewArea().getGameObject(n(a[1]), n(a[2]), n(a[3])));
            case "View.groundItem": return thing(mob(a[0]).getViewArea().getGroundItem(point(a[1])));
            case "Skill.id": return skill(a[0]).id();
            case "Skill.name": return skill(a[0]).name();
            case "Skill.equals": return skill(a[0]).equals(skill(a[1]));
            case "Skills.getLevel": return skills(a[0]).getLevel(n(a[1]));
            case "Skills.getMaxStat": return skills(a[0]).getMaxStat(n(a[1]));
            case "Skills.getMaxStats": return skills(a[0]).getMaxStats();
            case "Skills.getExperience": return skills(a[0]).getExperience(n(a[1]));
            case "Skills.setLevel": skills(a[0]).setLevel(n(a[1]), n(a[2])); return "void";
            case "Skills.setLevel3": skills(a[0]).setLevel(n(a[1]), n(a[2]), b(a[3])); return "void";
            case "Skills.sendUpdateAll": skills(a[0]).sendUpdateAll(); return "void";
            case "Skills.subtractLevel": skills(a[0]).subtractLevel(n(a[1]), n(a[2])); return "void";
            case "Skills.decrementLevel": skills(a[0]).decrementLevel(n(a[1])); return "void";
            case "Skills.normalize": skills(a[0]).normalize(n(a[1])); return "void";
            case "Skills.setExperience": skills(a[0]).setExperience(n(a[1]), n(a[2])); return "void";
            case "Skills.setExperienceLong": skills(a[0]).setExperience(n(a[1]), Long.parseLong(a[2])); return "void";
            case "Skills.getMagicSkills": return skills(a[0]).getMagicSkills();
            case "Skills.getPrayerSkills": return skills(a[0]).getPrayerSkills();
            case "Player.teleport": player(a[0]).teleport(n(a[1]), n(a[2])); return "void";
            case "Player.teleport3": player(a[0]).teleport(n(a[1]), n(a[2]), b(a[3])); return "void";
            case "Player.getSkills": return player(a[0]).getSkills();
            case "Player.getBank": return player(a[0]).getBank();
            case "Player.getConfig": return player(a[0]).getConfig();
            case "Player.setQuestStage": player(a[0]).setQuestStage(n(a[1]), n(a[2])); return "void";
            case "Player.updateQuestStage": player(a[0]).updateQuestStage(n(a[1]), n(a[2])); return "void";
            case "Player.incExp": player(a[0]).incExp(n(a[1]), n(a[2]), b(a[3])); return "void";
            case "Player.damage": player(a[0]).damage(n(a[1])); return "void";
            case "Player.startCombat": player(a[0]).startCombat(mob(a[1])); return "void";
            case "Player.updateWornItems2": player(a[0]).updateWornItems(n(a[1]), n(a[2])); return "void";
            case "Player.updateWornItems4": player(a[0]).updateWornItems(n(a[1]), n(a[2]), n(a[3]), b(a[4])); return "void";
            case "Player.getGroupID": return player(a[0]).getGroupID();
            case "Player.getFatigue": return player(a[0]).getFatigue();
            case "Player.isIronMan": return player(a[0]).isIronMan(n(a[1]));
            case "Player.getIronMan": return player(a[0]).getIronMan();
            case "Player.isUsingClientBeforeQP": return player(a[0]).isUsingClientBeforeQP();
            case "Player.getClientVersion": return player(a[0]).getClientVersion();
            case "Player.isAdmin": return player(a[0]).isAdmin();
            case "Player.isSuperMod": return player(a[0]).isSuperMod();
            case "Player.isMod": return player(a[0]).isMod();
            case "Player.isDev": return player(a[0]).isDev();
            case "Player.isDefaultUser": return player(a[0]).isDefaultUser();
            case "Player.hasElevatedPriveledges": return player(a[0]).hasElevatedPriveledges();
            case "Player.isRemoved": return player(a[0]).isRemoved();
            case "Player.isMale": return player(a[0]).isMale();
            case "Player.isPlayer": return player(a[0]).isPlayer();
            case "Player.getQuestPoints": return player(a[0]).getQuestPoints();
            case "Player.getCombatTimer": return player(a[0]).getCombatTimer();
            case "Player.isUnregistering": return player(a[0]).isUnregistering();
            case "Player.getLastMoved": return player(a[0]).getLastMoved();
            case "Player.getQolOptOut": return player(a[0]).getQolOptOut();
            case "Player.getCertOptOut": return player(a[0]).getCertOptOut();
            case "Player.playSound": player(a[0]).playSound(text(a[1])); return "void";
            case "Player.getLevel": return player(a[0]).getLevel(n(a[1]));
            case "Player.face": player(a[0]).face(entity(a[1])); return "void";
            case "Player.face2": player(a[0]).face(n(a[1]), n(a[2])); return "void";
            case "Player.withinRangeEntity": return player(a[0]).withinRange(entity(a[1]), n(a[2]));
            case "Player.withinRangePoint": return player(a[0]).withinRange(point(a[1]), n(a[2]));
            case "Player.withinRange90Deg": return player(a[0]).withinRange90Deg(entity(a[1]), n(a[2]));
            case "Player.resetPath": player(a[0]).resetPath(); return "void";
            case "Player.resetCombatEvent": player(a[0]).resetCombatEvent(); return "void";
            case "Player.isEvent": return player(a[0]).isEvent();
            case "Player.isPlayerMod": return player(a[0]).isPlayerMod();
            case "Player.isInBank": return player(a[0]).isInBank();
            case "Player.isLoggedIn": return player(a[0]).isLoggedIn();
            case "Player.getOpenPkPoints": return player(a[0]).getOpenPkPoints();
            case "Player.getNpcKills": return player(a[0]).getNpcKills();
            case "Player.getDeaths": return player(a[0]).getDeaths();
            case "Player.getCombatStyle": return player(a[0]).getCombatStyle();
            case "Player.isUsingCustomClient": return player(a[0]).isUsingCustomClient();
            case "Player.isSkulled": return player(a[0]).isSkulled();
            case "Player.getTotalLevel": return player(a[0]).getTotalLevel();
            case "Player.stateIsInvisible": return player(a[0]).stateIsInvisible();
            case "Player.getCombatLevel": return player(a[0]).getCombatLevel();
            case "Player.setAccessingBank": player(a[0]).setAccessingBank(b(a[1])); return "void";
            case "Player.isInvisibleTo": return player(a[0]).isInvisibleTo(entity(a[1]));
            case "Npc.getCombatLevel": return npc(a[0]).getCombatLevel();
            case "Npc.getSkills": return npc(a[0]).getSkills();
            case "Npc.getConfig": return npc(a[0]).getConfig();
            case "Npc.getDef": return npc(a[0]).getDef();
            case "Npc.damage": npc(a[0]).damage(n(a[1])); return "void";
            case "Npc.startCombat": npc(a[0]).startCombat(mob(a[1])); return "void";
            case "Npc.remove": npc(a[0]).remove(); return "void";
            case "Npc.teleport": npc(a[0]).teleport(n(a[1]), n(a[2])); return "void";
            case "Npc.setLocation": npc(a[0]).setLocation(point(a[1]), b(a[2])); return "void";
            case "Npc.face": npc(a[0]).face(entity(a[1])); return "void";
            case "Npc.isBusy": return npc(a[0]).isBusy();
            case "Npc.setBusy": npc(a[0]).setBusy(b(a[1])); return "void";
            case "Npc.inCombat": return npc(a[0]).inCombat();
            case "Npc.getCombatStyle": return npc(a[0]).getCombatStyle();
            case "Npc.setCombatStyle": npc(a[0]).setCombatStyle(n(a[1])); return "void";
            case "Npc.setCombatTimer": npc(a[0]).setCombatTimer(n(a[1])); return "void";
            case "Npc.resetPath": npc(a[0]).resetPath(); return "void";
            case "Npc.resetCombatEvent": npc(a[0]).resetCombatEvent(); return "void";
            case "Npc.withinRange": return npc(a[0]).withinRange(entity(a[1]));
            case "Npc.withinRangeEntity": return npc(a[0]).withinRange(entity(a[1]), n(a[2]));
            case "Npc.withinRangePoint": return npc(a[0]).withinRange(point(a[1]), n(a[2]));
            case "Npc.setShouldRespawn": npc(a[0]).setShouldRespawn(b(a[1])); return "void";
            case "Npc.setChasing": npc(a[0]).setChasing(player(a[1])); return "void";
            case "Npc.isChasing": return npc(a[0]).isChasing();
            case "Npc.setUnregistering": npc(a[0]).setUnregistering(b(a[1])); return "void";
            case "Npc.setInteractingPlayer": npc(a[0]).setInteractingPlayer(player(a[1])); return "void";
            case "Mob.getIndex": return mob(a[0]).getIndex();
            case "Mob.getLocation": return mob(a[0]).getLocation();
            case "Mob.isNpc": return mob(a[0]).isNpc();
            case "Mob.resetPath": mob(a[0]).resetPath(); return "void";
            case "Mob.setLocation": mob(a[0]).setLocation(point(a[1]), b(a[2])); return "void";
            case "CarriedItems.remove": return player(a[0]).getCarriedItems().remove(item(a[1]));
            case "CarriedItems.remove2": return player(a[0]).getCarriedItems().remove(item(a[1]), b(a[2]));
            case "CarriedItems.removeItems": {
                Item[] all = new Item[a.length - 1];
                for (int i = 1; i < a.length; i++) {
                    all[i - 1] = item(a[i]);
                }
                return player(a[0]).getCarriedItems().remove(all);
            }
            case "CarriedItems.shatter": player(a[0]).getCarriedItems().shatter(item(a[1])); return "void";
            case "Inventory.contains": return player(a[0]).getCarriedItems().getInventory().contains(item(a[1]));
            case "Inventory.full": return player(a[0]).getCarriedItems().getInventory().full();
            case "Inventory.getFreeSlots": return player(a[0]).getCarriedItems().getInventory().getFreeSlots();
            case "Inventory.getLastIndexById": return player(a[0]).getCarriedItems().getInventory().getLastIndexById(n(a[1]));
            case "Inventory.hasInInventory": return player(a[0]).getCarriedItems().getInventory().hasInInventory(n(a[1]));
            case "Inventory.getItems": return player(a[0]).getCarriedItems().getInventory().getItems();
            case "Equipment.hasEquipped": return player(a[0]).getCarriedItems().getEquipment().hasEquipped(n(a[1]));
            case "Equipment.searchEquipmentForItem": return player(a[0]).getCarriedItems().getEquipment().searchEquipmentForItem(n(a[1]));
            case "Equipment.hasCatalogID": return player(a[0]).getCarriedItems().getEquipment().hasCatalogID(n(a[1]));
            case "Equipment.get": return player(a[0]).getCarriedItems().getEquipment().get(n(a[1]));
            case "Equipment.remove": return player(a[0]).getCarriedItems().getEquipment().remove(item(a[1]), n(a[2]));
            case "Bank.countId": return player(a[0]).getBank().countId(n(a[1]));
            case "Bank.hasItemId": return player(a[0]).getBank().hasItemId(n(a[1]));
            case "Bank.size": return player(a[0]).getBank().size();
            case "Bank.get": return player(a[0]).getBank().get(n(a[1]));
            case "Item.getDef": return item(a[0]).getDef(api);
            case "GameObject.new": objects.add(new GameObject(api, point(a[0]), n(a[1]), n(a[2]), n(a[3]))); return "o" + (objects.size() - 1);
            case "GameObject.getID": return objects.get(n(a[0])).getID();
            case "GameObject.getX": return objects.get(n(a[0])).getX();
            case "GameObject.getY": return objects.get(n(a[0])).getY();
            case "GameObject.getLocation": return objects.get(n(a[0])).getLocation();
            case "GameObject.getDirection": return objects.get(n(a[0])).getDirection();
            case "GameObject.getType": return objects.get(n(a[0])).getType();
            case "GameObject.isRemoved": return objects.get(n(a[0])).isRemoved();
            case "GameObject.getConfig": return objects.get(n(a[0])).getConfig();
            case "GroundItem.new": grounds.add(new GroundItem(api, n(a[0]), n(a[1]), n(a[2]), n(a[3]), player(a[4]))); return "g" + (grounds.size() - 1);
            case "GroundItem.new7": grounds.add(new GroundItem(api, n(a[0]), n(a[1]), n(a[2]), n(a[3]), player(a[4]), b(a[5]))); return "g" + (grounds.size() - 1);
            case "GroundItem.getID": return grounds.get(n(a[0])).getID();
            case "GroundItem.getX": return grounds.get(n(a[0])).getX();
            case "GroundItem.getY": return grounds.get(n(a[0])).getY();
            case "GroundItem.getLocation": return grounds.get(n(a[0])).getLocation();
            case "GroundItem.getAmount": return grounds.get(n(a[0])).getAmount();
            case "GroundItem.isRemoved": return grounds.get(n(a[0])).isRemoved();
            case "GroundItem.getDef": return grounds.get(n(a[0])).getDef();
            case "GroundItem.remove": grounds.get(n(a[0])).remove(); return "void";
            case "Point.equals": return point(a[0]).equals(point(a[1]));
            case "Point.toString": return point(a[0]).toString();
            case "Point.wildernessLevel": return point(a[0]).wildernessLevel();
            case "Point.inWilderness": return point(a[0]).inWilderness();
            case "Point.inFreeWild": return point(a[0]).inFreeWild();
            case "Point.withinRange": return point(a[0]).withinRange(point(a[1]), n(a[2]));
            case "Point.is": {
                try {
                    return Point.class.getMethod(a[0]).invoke(point(a[1]));
                } catch (java.lang.reflect.InvocationTargetException e) {
                    throw (RuntimeException) e.getCause();
                }
            }
            case "Point.isInBank": return point(a[0]).isInBank(n(a[1]));
            case "Point.returnLocationName": return point(a[0]).returnLocationName();
            case "Point.pointToJagexPoint": return point(a[0]).pointToJagexPoint();
            case "Point.jagexPointToPoint": return Point.jagexPointToPoint(text(a[0]));
            case "Area.inBounds": {
                fastrsc.content.api.model.world.Area area = new fastrsc.content.api.model.world.Area(n(a[0]), n(a[1]), n(a[2]), n(a[3]));
                return area.getMinX() + " " + area.getMaxX() + " " + area.getMinY() + " " + area.getMaxY() + " " + area.inBounds(point(a[4]));
            }
            case "Areas.getArea": {
                fastrsc.content.api.model.world.Area area = fastrsc.content.api.model.world.Areas.getArea(text(a[0]));
                return area == null ? "none" : area.getMinX() + " " + area.inBounds(point(a[1]));
            }
            case "GameObject.newLoc":
                objects.add(new GameObject(api, new fastrsc.content.api.external.GameObjectLoc(n(a[1]), point(a[0]), n(a[2]), n(a[3]))));
                return "o" + (objects.size() - 1);
            case "GameObject.newOwned":
                objects.add(new GameObject(api, point(a[0]), n(a[1]), n(a[2]), n(a[3]), text(a[4])));
                return "o" + (objects.size() - 1);
            case "GameObject.getLoc": {
                fastrsc.content.api.external.GameObjectLoc l = objects.get(n(a[0])).getLoc();
                return l.getX() + " " + l.getY() + " " + shown(l.getLocation());
            }
            case "GameObject.getOwner": return objects.get(n(a[0])).getOwner();
            case "GameObject.getGameObjectDef": return objects.get(n(a[0])).getGameObjectDef() != null;
            case "GameObject.getDoorDef": return objects.get(n(a[0])).getDoorDef() != null;
            case "GameObject.setAttribute": objects.get(n(a[0])).setAttribute(a[1], value(a[2])); return "void";
            case "GameObject.removeAttribute": objects.get(n(a[0])).removeAttribute(a[1]); return "void";
            case "GameObject.getAttributeInt": { Integer v = objects.get(n(a[0])).getAttribute(a[1], n(a[2])); return v; }
            case "GameObject.getAttribute": { Object v = objects.get(n(a[0])).getAttribute(a[1], (Object) null); return v == null ? "null" : v.toString(); }
            case "World.registerGameObject": api.registerGameObject(objects.get(n(a[0]))); return "void";
            case "World.unregisterGameObject": api.unregisterGameObject(objects.get(n(a[0]))); return "void";
            case "Player.withinRangeObject": return player(a[0]).withinRange(objects.get(n(a[1])), n(a[2]));
            case "GroundItem.newLoc":
                grounds.add(new GroundItem(api, new fastrsc.content.api.external.ItemLoc(n(a[0]), n(a[1]), n(a[2]), n(a[3]), n(a[4]))));
                return "g" + (grounds.size() - 1);
            case "GroundItem.setAttribute": grounds.get(n(a[0])).setAttribute(a[1], value(a[2])); return "void";
            case "GroundItem.getAttributeInt": { Integer v = grounds.get(n(a[0])).getAttribute(a[1], n(a[2])); return v; }
            case "GroundItem.getAttributeBool": { Boolean v = grounds.get(n(a[0])).getAttribute(a[1], b(a[2])); return v; }
            case "GroundItem.getLoc": return grounds.get(n(a[0])).getLoc().getId();
            case "Player.groundItemTake": return player(a[0]).groundItemTake(grounds.get(n(a[1])));
            case "ActionSender.sendBox": fastrsc.content.api.net.rsc.ActionSender.sendBox(player(a[0]), text(a[1]), b(a[2])); return "void";
            case "ActionSender.sendTeleBubble": fastrsc.content.api.net.rsc.ActionSender.sendTeleBubble(player(a[0]), n(a[1]), n(a[2]), b(a[3])); return "void";
            case "ActionSender.sendMessage":
                fastrsc.content.api.net.rsc.ActionSender.sendMessage(player(a[0]), player(a[1]),
                        a[2].equals("-") ? null : fastrsc.content.api.util.rsc.MessageType.valueOf(a[2].substring(1)), text(a[3]), n(a[4]), text(a[5]));
                return "void";
            case "ActionSender.sendSound": fastrsc.content.api.net.rsc.ActionSender.sendSound(player(a[0]), text(a[1])); return "void";
            case "ActionSender.sendInventory": fastrsc.content.api.net.rsc.ActionSender.sendInventory(player(a[0])); return "void";
            case "ActionSender.sendInventoryUpdateItem": fastrsc.content.api.net.rsc.ActionSender.sendInventoryUpdateItem(player(a[0]), n(a[1])); return "void";
            case "ActionSender.sendEquipmentStats": fastrsc.content.api.net.rsc.ActionSender.sendEquipmentStats(player(a[0])); return "void";
            case "ActionSender.sendEquipmentStats2": fastrsc.content.api.net.rsc.ActionSender.sendEquipmentStats(player(a[0]), n(a[1])); return "void";
            case "ActionSender.sendAppearanceScreen": fastrsc.content.api.net.rsc.ActionSender.sendAppearanceScreen(player(a[0])); return "void";
            case "ActionSender.sendYoptinScreen": fastrsc.content.api.net.rsc.ActionSender.sendYoptinScreen(player(a[0])); return "void";
            case "ActionSender.sendPlayerOnBlackHole": fastrsc.content.api.net.rsc.ActionSender.sendPlayerOnBlackHole(player(a[0])); return "void";
            case "ActionSender.sendPlayerOnTutorial": fastrsc.content.api.net.rsc.ActionSender.sendPlayerOnTutorial(player(a[0])); return "void";
            case "ActionSender.showBank": fastrsc.content.api.net.rsc.ActionSender.showBank(player(a[0])); return "void";
            case "ActionSender.showBankOther":
                fastrsc.content.api.net.rsc.ActionSender.showBankOther(player(a[0]), player(a[1]).getBank().getItems());
                return "void";
            case "ActionSender.sendOpenAuctionHouse": fastrsc.content.api.net.rsc.ActionSender.sendOpenAuctionHouse(player(a[0])); return "void";
            case "ActionSender.sendParty": fastrsc.content.api.net.rsc.ActionSender.sendParty(player(a[0])); return "void";
            case "ActionSender.showPointsToGp": fastrsc.content.api.net.rsc.ActionSender.showPointsToGp(player(a[0])); return "void";
            case "ActionSender.sendRemoveProgressBar": fastrsc.content.api.net.rsc.ActionSender.sendRemoveProgressBar(player(a[0])); return "void";
            case "ActionSender.hideFishingTrawlerInterface": fastrsc.content.api.net.rsc.ActionSender.hideFishingTrawlerInterface(player(a[0])); return "void";
            case "ActionSender.sendIronManMode": fastrsc.content.api.net.rsc.ActionSender.sendIronManMode(player(a[0])); return "void";
            case "ActionSender.sendIronManInterface": fastrsc.content.api.net.rsc.ActionSender.sendIronManInterface(player(a[0])); return "void";
            case "ActionSender.sendOnlineList": {
                ArrayList<fastrsc.content.api.model.entity.player.Player> listed = new ArrayList<>();
                ArrayList<String> locations = new ArrayList<>();
                for (int k = 0; k < n(a[1]); k++) {
                    listed.add(api.player(players[k]));
                    locations.add(b(a[4]) ? "Place " + k : "");
                }
                fastrsc.content.api.net.rsc.ActionSender.sendOnlineList(player(a[0]), listed, locations, n(a[2]), b(a[3]));
                return "void";
            }
            case "Limits.read": {
                fastrsc.content.api.net.rsc.ClientLimitations l = player(a[0]).getClientLimitations();
                return l.maxAnimationId + " " + l.maxBoundaryId + " " + l.maxItemId + " " + l.maxNpcId + " " + l.maxSceneryId + " "
                        + l.supportsClickFish + " " + l.supportsClickMine + " " + l.supportsClickWoodcut + " " + l.supportsItemBank + " "
                        + l.supportsMessageBox + " " + l.supportsSkillUpdate + " " + l.supportsTypedPickaxes;
            }
            case "Player.read": {
                fastrsc.content.api.model.entity.player.Player q = player(a[1]);
                q.fromEngine();
                switch (a[0]) {
                    case "MAX_FATIGUE": return q.MAX_FATIGUE;
                    case "MEMBER_MESSAGE": return q.MEMBER_MESSAGE;
                    case "click": return q.click;
                    case "speakTongues": return q.speakTongues;
                    case "preferredIcon": return q.preferredIcon;
                    case "accessingShop": return q.accessingShop();
                    case "canUsePool": return q.canUsePool();
                    case "secondsUntillPool": return q.secondsUntillPool();
                    case "getCertOptOutWarned": return q.getCertOptOutWarned();
                    case "getQolOptOutWarned": return q.getQolOptOutWarned();
                    case "getCurrentLogin": return q.getCurrentLogin();
                    case "getFormerName": return q.getFormerName();
                    case "getLastIP": return q.getLastIP();
                    case "getSessionPlay": return q.getSessionPlay();
                    case "getMuteExpires": return q.getMuteExpires();
                    case "getMinutesMuteLeft": return q.getMinutesMuteLeft();
                    case "getGlobalMuteExpires": return q.getGlobalMuteExpires();
                    case "isMuted": return q.isMuted();
                    case "isGlobalMuted": return q.isGlobalMuted();
                    case "isShadowMuted": return q.isShadowMuted();
                    case "getIcon": return q.getIcon();
                    case "getIconAuthentic": return (int) q.getIconAuthentic();
                    case "getKillCache": return new TreeMap<>(q.getKillCache()).toString();
                    case "getPossessing": return q.getPossessing() == null ? "null" : thing(q.getPossessing());
                    case "isLain": return q.isLain();
                    case "getWornItems": return q.getWornItems();
                    case "isCannonEventActive": return q.isCannonEventActive();
                    case "isElligibleToGlobalChat": return q.isElligibleToGlobalChat();
                    case "wasSummoned": return q.wasSummoned();
                    case "getPreferredLanguage": return q.getPreferredLanguage().name();
                    case "tellCoordinates": q.tellCoordinates(); return "void";
                    case "getCurrentIP": return q.getCurrentIP();
                    default: throw new IllegalArgumentException(a[0]);
                }
            }
            case "Player.setFlag": {
                fastrsc.content.api.model.entity.player.Player q = player(a[1]);
                q.fromEngine();
                switch (a[0]) {
                    case "speakTongues": q.speakTongues = b(a[2]); q.toEngine(); return "void";
                    case "setCertOptOutWarned": q.setCertOptOutWarned(b(a[2])); return "void";
                    case "setQolOptOutWarned": q.setQolOptOutWarned(b(a[2])); return "void";
                    case "setShadowMute": q.setShadowMute(b(a[2])); return "void";
                    case "setMapHidden": q.setMapHidden(b(a[2])); return "void";
                    case "setFreezeXp": return q.setFreezeXp(b(a[2]));
                    default: throw new IllegalArgumentException(a[0]);
                }
            }
            case "Player.setInt": {
                fastrsc.content.api.model.entity.player.Player q = player(a[1]);
                q.fromEngine();
                switch (a[0]) {
                    case "click": q.click = n(a[2]); q.toEngine(); return "void";
                    case "preferredIcon": q.preferredIcon = n(a[2]); q.toEngine(); return "void";
                    case "setOption": q.setOption(n(a[2])); return "void";
                    case "setCombatStyle": q.setCombatStyle(n(a[2])); return "void";
                    case "setFatigue": q.setFatigue(n(a[2])); return "void";
                    case "setGroupID": q.setGroupID(n(a[2])); return "void";
                    default: throw new IllegalArgumentException(a[0]);
                }
            }
            case "Player.setLong": {
                fastrsc.content.api.model.entity.player.Player q = player(a[1]);
                long v = Long.parseLong(a[2]);
                switch (a[0]) {
                    case "setMuteExpires": q.setMuteExpires(v); return "void";
                    case "setGlobalMuteExpires": q.setGlobalMuteExpires(v); return "void";
                    case "setOpenPkPoints": q.setOpenPkPoints(v); return "void";
                    default: throw new IllegalArgumentException(a[0]);
                }
            }
            case "Player.setDo": {
                fastrsc.content.api.model.entity.player.Player q = player(a[1]);
                switch (a[0]) {
                    case "removeSkull": q.removeSkull(); return "void";
                    case "cure": q.cure(); return "void";
                    case "startPoisonEvent": q.startPoisonEvent(); return "void";
                    case "resetLain": q.resetLain(); return "void";
                    case "resetFollowing": q.resetFollowing(); return "void";
                    case "resetMenuHandler": q.resetMenuHandler(); return "void";
                    case "setAntidoteProtection": q.setAntidoteProtection(); return "void";
                    case "setCurePoisonProtection": q.setCurePoisonProtection(); return "void";
                    case "toggleFreezeXp": return q.toggleFreezeXp();
                    case "setSummonReturnPoint": q.setSummonReturnPoint(); return "void";
                    case "returnFromSummon": return q.returnFromSummon();
                    case "jail": return q.jail();
                    case "releaseFromJail": return q.releaseFromJail();
                    case "toggleDenyAllLogoutRequests": q.toggleDenyAllLogoutRequests(); return "void";
                    default: throw new IllegalArgumentException(a[0]);
                }
            }
            case "Player.addSkull": player(a[0]).addSkull(Long.parseLong(a[1])); return "void";
            case "Player.setLastTileClicked": player(a[0]).setLastTileClicked(point(a[1])); return "void";
            case "Player.setLocation": player(a[0]).setLocation(point(a[1])); return "void";
            case "Player.setLocation2": player(a[0]).setLocation(point(a[1]), b(a[2])); return "void";
            case "Player.walk": player(a[0]).walk(n(a[1]), n(a[2])); return "void";
            case "Player.summon": return player(a[0]).summon(player(a[1]));
            case "Player.summonPoint": return player(a[0]).summon(point(a[1]));
            case "Player.setInteractingNpc": player(a[0]).setInteractingNpc(npc(a[1])); return "void";
            case "Player.setNpcInteraction": player(a[0]).setNpcInteraction(interaction(a[1])); return "void";
            case "Player.killedBy": player(a[0]).killedBy(mob(a[1])); return "void";
            case "Player.startSleepEvent": player(a[0]).startSleepEvent(b(a[1])); return "void";
            case "Player.setPreferredLanguage":
                player(a[0]).setPreferredLanguage(fastrsc.content.api.util.languages.PreferredLanguage.valueOf(a[1].substring(1)));
                return "void";
            case "Player.getStaffName": return player(a[0]).getStaffName();
            case "Player.getRegion": return view(player(a[0]).getRegion().getPlayers());
            case "Player.walkingFinished": return mob(a[0]).getWalkingQueue().finished();
            case "Settings.getPrivacySetting": return (int) player(a[0]).getSettings().getPrivacySetting(n(a[1]), b(a[2]));
            case "Settings.toggle": {
                fastrsc.content.api.model.entity.player.PlayerSettings st = player(a[1]).getSettings();
                switch (a[0]) {
                    case "Chat": st.toggleBlockChat(player(a[2])); break;
                    case "Private": st.toggleBlockPrivate(player(a[2])); break;
                    case "Trade": st.toggleBlockTrade(player(a[2])); break;
                    default: st.toggleBlockDuel(player(a[2]));
                }
                return "void";
            }
            case "Settings.appearance": return appearance(player(a[0]).getSettings().getAppearance());
            case "Settings.setAppearance": {
                fastrsc.content.api.model.PlayerAppearance pa = new fastrsc.content.api.model.PlayerAppearance(n(a[1]), n(a[2]), n(a[3]), n(a[4]), n(a[5]), n(a[6]));
                if (n(a[7]) >= 0) {
                    pa.setNpcAppearance(api.getServer().getEntityHandler().getNpcDef(n(a[7])));
                }
                String made = appearance(pa);
                player(a[0]).getSettings().setAppearance(pa);
                return made + " / " + appearance(player(a[0]).getSettings().getAppearance());
            }
            case "Social.isFriendsWith": return player(a[0]).getSocial().isFriendsWith(Long.parseLong(a[1]));
            case "Social.isIgnoring": return player(a[0]).getSocial().isIgnoring(Long.parseLong(a[1]));
            case "Social.toggleGlobalFriend": player(a[0]).getSocial().toggleGlobalFriend(player(a[1])); return "void";
            case "Social.messageOffTutorial":
                player(a[0]).getSocial().messagePlayerOffTutorialIfTheyAreEligibleForGlobalChat(player(a[1]));
                return "void";
            case "Group.names": return new TreeMap<>(fastrsc.content.api.model.entity.player.Group.GROUP_NAMES).toString();
            case "Group.getStaffPrefix": return fastrsc.content.api.model.entity.player.Group.getStaffPrefix(api, n(a[0]));
            case "BlockingMode.id": return fastrsc.content.api.model.entity.player.PlayerSettings.BlockingMode.valueOf(a[0].substring(1)).id();
            case "EquipmentSlot.getIndex": return fastrsc.content.api.model.container.Equipment.EquipmentSlot.valueOf(a[0].substring(1)).getIndex();
            case "Item.getItemStatus": return item(a[0]).getItemStatus().getNoted();
            case "Item.setNoted": item(a[0]).getItemStatus().setNoted(b(a[1])); return item(a[0]);
            case "Item.setAmount": item(a[0]).getItemStatus().setAmount(n(a[1])); return item(a[0]);
            case "Item.setCatalogId": item(a[0]).setCatalogId(n(a[1])); return item(a[0]);
            case "Item.isEdible": return item(a[0]).isEdible(api);
            case "Item.eatingHeals": return item(a[0]).eatingHeals(api);
            case "Item.canLevelDependentHeal": return item(a[0]).canLevelDependentHeal(api);
            case "Item.getCookingDef": return item(a[0]).getCookingDef(api) != null;
            case "Item.getUnIdentHerbDef": return item(a[0]).getUnIdentHerbDef(api) != null;
            case "Item.getItemId": return item(a[0]).getItemId();
            case "Bank.add": return player(a[0]).getBank().add(item(a[1]));
            case "Bank.add2": return player(a[0]).getBank().add(item(a[1]), b(a[2]));
            case "Bank.removeItem": return player(a[0]).getBank().remove(item(a[1]));
            case "Bank.removeItem2": return player(a[0]).getBank().remove(item(a[1]), b(a[2]));
            case "Bank.remove2": return player(a[0]).getBank().remove(n(a[1]), n(a[2]));
            case "Bank.remove3": return player(a[0]).getBank().remove(n(a[1]), n(a[2]), b(a[3]));
            // The item is never null where content calls it, and the Rust signature takes none.
            case "Bank.canHold": return player(a[0]).getBank().canHold(java.util.Objects.requireNonNull(item(a[1])));
            case "Bank.contains": return player(a[0]).getBank().contains(item(a[1]));
            case "Bank.getItems": return player(a[0]).getBank().getItems();
            case "Equipment.getNeckItem": return player(a[0]).getCarriedItems().getEquipment().getNeckItem();
            case "Equipment.add": return player(a[0]).getCarriedItems().getEquipment().add(item(a[1]));
            case "Equipment.equipItem": {
                fastrsc.content.api.model.struct.EquipRequest request = new fastrsc.content.api.model.struct.EquipRequest(player(a[0]), item(a[1]),
                        fastrsc.content.api.model.struct.EquipRequest.RequestType.valueOf(a[2].substring(1)), b(a[3]));
                return (request.player == player(a[0])) + " " + player(a[0]).getCarriedItems().getEquipment().equipItem(request);
            }
            case "Equipment.unequipItem": {
                fastrsc.content.api.model.struct.UnequipRequest request = new fastrsc.content.api.model.struct.UnequipRequest(player(a[1]), item(a[2]),
                        fastrsc.content.api.model.struct.UnequipRequest.RequestType.valueOf(a[3].substring(1)), b(a[4]));
                return (request.player == null) + " " + (request.item == null) + " " + player(a[0]).getCarriedItems().getEquipment().unequipItem(request);
            }
            case "Equipment.unequipItem2": {
                fastrsc.content.api.model.struct.UnequipRequest request = new fastrsc.content.api.model.struct.UnequipRequest(player(a[1]), item(a[2]),
                        fastrsc.content.api.model.struct.UnequipRequest.RequestType.valueOf(a[3].substring(1)), b(a[4]));
                return player(a[0]).getCarriedItems().getEquipment().unequipItem(request, b(a[5]));
            }
            case "Inventory.add": return player(a[0]).getCarriedItems().getInventory().add(item(a[1]));
            case "HpUpdate.set":
                player(a[0]).getUpdateFlags().setHpUpdate(new fastrsc.content.api.model.entity.update.HpUpdate(player(a[1]), n(a[2])));
                return "void";
            case "Region.getPlayers": return view(api.getRegionManager().getRegion(point(a[0])).getPlayers());
            case "Region.getGameObject": return thing(api.getRegionManager().getRegion(point(a[0])).getGameObject(point(a[1])));
            case "Region.getGameObject2": return thing(api.getRegionManager().getRegion(point(a[0])).getGameObject(point(a[1]), player("p0")));
            case "Region.at": return api.getRegionManager().getRegion(n(a[0]), n(a[1])).getPlayers().size();
            case "TimePoint.new": {
                fastrsc.content.api.model.TimePoint at = new fastrsc.content.api.model.TimePoint(n(a[0]), n(a[1]), Long.parseLong(a[2]));
                return shown(at.getLocation()) + " " + at.getTimestamp();
            }
            case "Npc.new": {
                fastrsc.content.api.model.entity.npc.Npc made = new fastrsc.content.api.model.entity.npc.Npc(api, n(a[0]), n(a[1]), n(a[2]), n(a[3]));
                return made.getID() + " " + made.getX() + " " + made.getY() + " " + made.getLoc().startX() + " " + made.getLoc().startY();
            }
            case "Npc.new8": {
                fastrsc.content.api.model.entity.npc.Npc made = new fastrsc.content.api.model.entity.npc.Npc(api, n(a[0]), n(a[1]), n(a[2]), n(a[3]), n(a[4]), n(a[5]), n(a[6]));
                return made.getID() + " " + made.getX() + " " + made.getY() + " " + made.getLoc().startX() + " " + made.getLoc().startY();
            }
            case "Npc.getLoc": return npc(a[0]).getLoc().startX() + " " + npc(a[0]).getLoc().startY();
            case "Npc.killedBy": npc(a[0]).killedBy(mob(a[1])); return "void";
            case "Npc.displayNpcTeleportBubble": npc(a[0]).displayNpcTeleportBubble(n(a[1]), n(a[2])); return "void";
            case "Npc.setNpcInteraction": npc(a[0]).setNpcInteraction(interaction(a[1])); return "void";
            case "Npc.walk": npc(a[0]).walk(n(a[1]), n(a[2])); return "void";
            case "Npc.path": {
                fastrsc.content.api.model.entity.npc.Npc walker = npc(a[0]);
                fastrsc.content.api.model.Path path = new fastrsc.content.api.model.Path(walker, fastrsc.content.api.model.Path.PathType.WALK_TO_POINT);
                path.addStep(n(a[1]), n(a[2]));
                path.addStep(n(a[1]) + n(a[3]), n(a[2]) + n(a[4]));
                path.finish();
                walker.getWalkingQueue().setPath(path);
                return walker.getWalkingQueue().finished();
            }
            case "Seams.exitMorph": player(a[0]).exitMorph(); return "void";
            case "Seams.setSceneryMorph": player(a[0]).setSceneryMorph(n(a[1])); return "void";
            case "Seams.resetSceneryMorph": player(a[0]).resetSceneryMorph(); return "void";
            case "Seams.resetScenery": player(a[0]).resetScenery(player(a[0]).getViewArea().getGameObject(point(a[1]))); return "void";
            case "Seams.setSuspiciousPlayer": player(a[0]).setSuspiciousPlayer(b(a[1]), text(a[2])); return "void";
            case "Seams.setClientVersion": player(a[0]).setClientVersion(n(a[1])); return player(a[0]).getClientVersion();
            case "Seams.getMenuHandler": return player(a[0]).getMenuHandler() != null;
            case "Seams.skipTutorial": return player(a[0]).skipTutorial();
            case "Seams.checkEquipment": player(a[0]).checkEquipment(); return "void";
            case "Seams.combatEvent": {
                fastrsc.content.api.event.rsc.impl.combat.CombatEvent e = mob(a[0]) instanceof fastrsc.content.api.model.entity.player.Player q
                        ? q.getCombatEvent() : npc(a[0]).getCombatEvent();
                return e == null ? "none" : name(e.getAttacker().engineMob()) + ">" + name(e.getVictim().engineMob());
            }
            case "Seams.resetCombat": {
                fastrsc.content.api.event.rsc.impl.combat.CombatEvent e = mob(a[0]) instanceof fastrsc.content.api.model.entity.player.Player q
                        ? q.getCombatEvent() : npc(a[0]).getCombatEvent();
                e.resetCombat();
                return "void";
            }
            case "Seams.uuid": return npc(a[0]).getUUID().toString();
            case "Seams.uuidSame": return npc(a[0]).getUUID() == npc(a[1]).getUUID();
            case "Seams.retreat": npc(a[0]).getBehavior().retreat(); return "void";
            case "Seams.walkToRespawn": {
                npc(a[0]).walkToRespawn();
                Npc x = npcs.get(n(a[0].substring(1)));
                StringBuilder sb = new StringBuilder("path");
                for (int k = x.pathHead; k < x.pathLen; k++) {
                    sb.append(' ').append(fastrsc.world.map.WorldArea.x(x.path[k])).append(',').append(fastrsc.world.map.WorldArea.y(x.path[k]));
                }
                return sb.toString();
            }
            case "Seams.unregister": {
                player(a[0]).unregister(fastrsc.content.api.model.entity.UnregisterForcefulness.valueOf(a[1]), text(a[2]));
                Player q = players[n(a[0].substring(1))];
                return q.unregisterRequested + " " + q.unregisterForce + " " + field(q, "requestEnd") + " " + field(q, "requestDetail");
            }
            case "Seams.save": {
                player(a[0]).save(b(a[1]), b(a[2]));
                return players[n(a[0].substring(1))].saving + " " + savesAsked;
            }
            default: throw new IllegalArgumentException("no such member: " + m);
        }
    }

    static void run(Path dataRoot, String[] a) throws Exception {
        switch (a[0]) {
            case "world" -> {
                build(dataRoot, a);
                for (int i = 0; i < joint.length; i++) {
                    joint[i] = i;
                }
                world.link = FacadeModelVectors::link;
                // The audit's numbers start past every earlier boot's, by the clock: from nothing here, as a world's first.
                java.lang.reflect.Field numbers = fastrsc.server.audit.AuditLog.class.getDeclaredField("numbers");
                numbers.setAccessible(true);
                numbers.setLong(world.audit, 0);
                acting = null;
            }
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
                if (q.profile.customClient()) {
                    // What a custom client's login sends of itself, the profile's limits among them.
                    q.clientLimits = new fastrsc.server.login.LoginRequest.ClientLimits(300, 1400, 800, 1200, 13, 48, 18, 5, 55, 25, 220, 1, 6, 10,
                            9, 14, 50, 37, 1, 20, 4000, "", false);
                }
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
            case "stat" -> {
                Player q = players[n(a[1])];
                q.level[n(a[2])] = n(a[3]);
                q.maxLevel[n(a[2])] = n(a[4]);
                q.xp[n(a[2])] = Long.parseLong(a[5]);
            }
            case "inv" -> players[n(a[1])].inventory.add(new fastrsc.server.model.player.Item(n(a[2]), n(a[3]), b(a[4]), b(a[5])));
            case "eq" -> players[n(a[1])].equipment[n(a[2])] = new fastrsc.server.model.player.Item(n(a[3]), n(a[4]), false, true);
            case "bank" -> players[n(a[1])].bank.add(new fastrsc.server.model.player.Item(n(a[2]), n(a[3]), false, false));
            case "set" -> {
                Player q = players[n(a[1])];
                switch (a[2]) {
                    case "busy" -> q.busy = b(a[3]);
                    case "male" -> q.male = b(a[3]);
                    case "iron" -> q.ironMan = n(a[3]);
                    case "group" -> q.groupId = n(a[3]);
                    case "fatigue" -> q.fatigue = n(a[3]);
                    case "version" -> q.clientVersion = n(a[3]);
                    case "qp" -> q.questPoints = n(a[3]);
                    case "ip" -> q.loginIp = a[3];
                    case "lastlogin" -> q.lastLogin = Long.parseLong(a[3]);
                    case "mute" -> q.flags = q.flags.with(fastrsc.server.persist.CharacterStore.Flag.MUTE_EXPIRES, Long.parseLong(a[3]));
                    default -> throw new IllegalArgumentException(a[2]);
                }
            }
            case "cache" -> players[n(a[1])].cache.put(a[2], (Object) b(a[3]));
            case "friend" -> players[n(a[1])].friends.put(Long.parseLong(a[2]), "f" + a[2]);
            case "ignore" -> players[n(a[1])].ignores.add(players[n(a[1])].ignores.size(), Long.parseLong(a[2]));
            case "quest" -> players[n(a[1])].quests.put(n(a[2]), n(a[3]));
            case "npc" -> {
                int x = n(a[2]);
                int y = n(a[3]);
                int r = n(a[4]);
                Npc s = world.registerNpc(new NpcLoc(n(a[1]), x, y, x - r, x + r, y - r, y + r));
                npcs.put(s.index, s);
                out.println("npc " + s.index);
            }
            case "npcstat" -> npcs.get(n(a[1])).level[n(a[2])] = n(a[3]);
            case "scenery" -> world.sceneryChanges.register(new fastrsc.world.spawn.SceneryLoc(n(a[1]), n(a[2]), n(a[3]), n(a[4]), n(a[5])));
            case "obj" -> {
                WorldObject o = world.sceneryChanges.at(n(a[1]), n(a[2]));
                objects.add(new GameObject(api, o));
            }
            case "item" -> items.add(switch (a[1]) {
                case "new" -> new Item(n(a[2]), n(a[3]), b(a[4]));
                case "inv" -> api.player(players[n(a[2])]).getCarriedItems().getInventory().get(n(a[3]));
                case "eq" -> api.player(players[n(a[2])]).getCarriedItems().getEquipment().get(n(a[3]));
                default -> api.player(players[n(a[2])]).getBank().get(n(a[3]));
            });
            case "watch" -> watched.add(new int[] {n(a[1]), n(a[2])});
            case "dump" -> dump();
            // The saves content asks for, counted.
            case "saves" -> {
                savesAsked = 0;
                world.queueSave = q -> savesAsked++;
            }
            case "as" -> acting = a[1].equals("-") ? null : players[n(a[1].substring(1))];
            case "c" -> {
                String[] args = java.util.Arrays.copyOfRange(a, 2, a.length);
                try {
                    Object[] answer = new Object[1];
                    if (acting == null) {
                        answer[0] = call(a[1], args);
                    } else {
                        fastrsc.content.runtime.Script.actingFor(acting, () -> {
                            try {
                                answer[0] = call(a[1], args);
                            } catch (RuntimeException e) {
                                throw e;
                            } catch (Exception e) {
                                throw new IllegalStateException(e);
                            }
                        });
                    }
                    out.println("= " + shown(answer[0]));
                } catch (RuntimeException e) {
                    out.println("! " + e.getClass().getName());
                }
                dump();
            }
            default -> throw new IllegalArgumentException(a[0]);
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
        Path dataRoot = Path.of(args[0]);
        for (String line : Files.readAllLines(Path.of(args[1]))) {
            if (line.isEmpty() || line.startsWith("#")) {
                continue;
            }
            out.println("> " + line);
            run(dataRoot, line.split(" "));
        }
        out.flush();
    }
}
