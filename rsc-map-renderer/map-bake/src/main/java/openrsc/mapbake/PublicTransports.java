package openrsc.mapbake;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import openrsc.bot.api.Nullable;
import openrsc.bot.api.container.MutableBank;
import openrsc.bot.api.container.MutableInventory;
import openrsc.bot.api.eligibility.AccountFacts;
import openrsc.bot.api.quest.MutableQuests;
import openrsc.bot.api.quest.QuestId;
import openrsc.bot.api.stats.MutableStats;
import openrsc.bot.api.stats.Skill;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.defs.DoorDef;
import openrsc.gamedata.defs.NpcDef;
import openrsc.gamedata.defs.ObjectDef;
import openrsc.gamedata.defs.SceneryLocs;
import openrsc.gamedata.geometry.Point;
import openrsc.gamedata.world.CollisionMap;
import openrsc.nav.Transport;
import openrsc.nav.eligibility.EligibilityInputs.Fact;
import openrsc.nav.probe.TransportLabels;
import openrsc.nav.transports.AgilityObstacles;
import openrsc.nav.transports.AllTransports;
import openrsc.nav.transports.Climbs;
import openrsc.nav.transports.DeclarativeTransport;
import openrsc.nav.transports.EngageSpec;
import openrsc.nav.transports.FlameWalls;
import openrsc.nav.transports.ItemTeleports;
import openrsc.nav.transports.ItemUses;
import openrsc.nav.transports.JungleTrees;
import openrsc.nav.transports.LadderSpecials;
import openrsc.nav.transports.Levers;
import openrsc.nav.transports.MenuDoors;
import openrsc.nav.transports.NpcRoutes;
import openrsc.nav.transports.Portals;
import openrsc.nav.transports.SpecialDoor;
import openrsc.nav.transports.SpiritTreeRoutes;
import openrsc.nav.transports.TeleportSpellRoutes;
import openrsc.nav.transports.Vines;
import openrsc.nav.transports.WallCrossings;
import openrsc.nav.transports.Webs;
import openrsc.nav.transports.spec.TransportDef;

/**
 * The world's transports as anyone may be shown them, {@code api/map/transports.json}: where each is taken, where it
 * lands, what it is called, its fare and what it needs, in the game's terms. What only routing reads (costs, weights,
 * policy switches, the registry's names, notes, server player-cache keys, survival margins) is left out, and so is a
 * transport with no place on the map, such as a teleport spell.
 *
 * <p>The file is {@link File}. Transports taken at one place, of one kind and under one title, share a {@code place}:
 * {@code [kind, title, x, z, object, dir, npc, routes]}, {@code kind} an index into {@code kinds}, {@code title} into
 * {@code text}, {@code (x, z)} the tile it is taken at (its object, its wall or its first entry tile), {@code object}
 * and {@code dir} the scenery it is (else -1 and 0), {@code npc} the NPC it is (else -1). Each route is {@code [action,
 * x, z, fare, needs, fromX, fromZ]}: {@code action} the text of what is done, {@code (x, z)} the landing, {@code fare}
 * and {@code needs} texts or -1 for none, and {@code (fromX, fromZ)} where it is taken from, the tile its transport
 * stands the player on. Every z is absolute, the floor folded in ({@link CollisionMap#FLOOR_HEIGHT} to a floor).
 */
public final class PublicTransports {

    /** The kinds a place is drawn as, by its index in {@link File#kinds}. */
    public enum Kind {
        STAIRS,
        DOOR,
        BOAT,
        GLIDER,
        SHORTCUT,
        TELEPORT,
        OTHER;

        String key() {
            return name().toLowerCase(Locale.ROOT);
        }
    }

    /** {@code api/map/transports.json}: the kinds' names, the text table and the places. */
    public record File(List<String> kinds, List<String> text, List<List<Object>> places) {}

    /** Further than this many tiles, a crossing on one floor is no walk past an obstacle but a jump across the map. */
    static final int FAR = 40;

    private static final int H = CollisionMap.FLOOR_HEIGHT;

    // The words of a registry constant that name a crossing by water; Holgart sails the fishing platform's boat, and
    // the banana crates are stowed on a ship.
    private static final List<String> BOAT_WORDS = List.of("SHIP", "BOAT", "ROWBOAT", "RAFT", "HOLGART", "BANANA");

    private static final Map<String, Class<?>> REGISTRY = new HashMap<>();

    static {
        for (TransportDef d : AllTransports.ALL_DEFS) {
            REGISTRY.put(d.name(), d.getClass());
        }
    }

    private final ServerData data;
    private final Map<Long, SceneryLocs.Loc> sceneryAt = new HashMap<>();
    private final LinkedHashMap<String, Integer> text = new LinkedHashMap<>();
    private final LinkedHashMap<String, Place> places = new LinkedHashMap<>();

    private PublicTransports(ServerData data) {
        this.data = data;
        for (SceneryLocs.Loc loc : data.sceneryLocs()) {
            sceneryAt.putIfAbsent(key(loc.pos().x(), loc.pos().y()), loc);
        }
    }

    /** The public transports of {@code data}'s world, as its registry builds them. */
    public static File of(ServerData data) {
        PublicTransports b = new PublicTransports(data);
        for (Transport t : AllTransports.defaultRegistry(data)) {
            b.add(t);
        }
        return b.file();
    }

    private record Place(
            Kind kind, String title, int x, int z, int object, int dir, int npc, List<List<Object>> routes) {}

    private void add(Transport t) {
        if (t.entries().isEmpty()) {
            return;
        }
        Point entry = t.entries().get(0);
        Point landing = t.destinationFrom(entry);
        String constant = t.name().split("[#@]", 2)[0];
        Point at = entry;
        int object = -1;
        int dir = 0;
        int npc = -1;
        String title = null;
        Point anchor = t.sceneryAnchor();
        EngageSpec.Target.Boundary wall = t.boundary();
        EngageSpec.Target target =
                t instanceof DeclarativeTransport d ? d.engageSpec().target() : null;
        if (anchor != null) {
            at = anchor;
            SceneryLocs.Loc loc = sceneryAt.get(key(anchor.x(), anchor.y()));
            ObjectDef def = loc == null ? null : data.object(loc.id());
            if (def != null) {
                object = loc.id();
                dir = loc.direction();
                title = def.name();
            }
        } else if (wall != null) {
            at = Point.of(wall.x(), wall.y());
            DoorDef def = data.doorDefs().get(wall.boundaryId());
            title = def == null ? null : def.name();
        }
        NpcDef npcDef = null;
        if (target instanceof EngageSpec.Target.Npcs n && n.npcIds().length > 0) {
            npcDef = data.npc(n.npcIds()[0]);
            if (npcDef != null && anchor == null && wall == null) {
                npc = npcDef.id();
                title = npcDef.name();
            }
        }
        Kind kind = kindOf(REGISTRY.get(constant), constant, title, entry, landing);
        String action = action(t, kind, npcDef);
        if (title == null || title.isBlank()) {
            title = action != null ? action : words(kind);
        }
        title = capitalised(title.trim());
        Map<Integer, Long> fare = fare(t, entry);
        String needs = t.prereq().render((f, negated) -> word(f, negated, fare));
        String placeKey = kind + "|" + title + "|" + at.x() + "|" + at.y();
        Place p = places.get(placeKey);
        if (p == null) {
            p = new Place(kind, title, at.x(), at.y(), object, dir, npc, new ArrayList<>());
            places.put(placeKey, p);
        }
        List<Object> route = List.of(
                index(action != null && !action.equals(title) ? action : ""),
                landing.x(),
                landing.y(),
                fare.isEmpty() ? -1 : index(fareText(fare)),
                needs == null ? -1 : index(needs),
                entry.x(),
                entry.y());
        if (!p.routes().contains(route)) {
            p.routes().add(route);
        }
    }

    private File file() {
        List<List<Object>> out = new ArrayList<>(places.size());
        for (Place p : places.values()) {
            out.add(List.of(
                    p.kind().ordinal(), index(p.title()), p.x(), p.z(), p.object(), p.dir(), p.npc(), p.routes()));
        }
        List<String> kinds = new ArrayList<>();
        for (Kind k : Kind.values()) {
            kinds.add(k.key());
        }
        return new File(kinds, List.copyOf(text.keySet()), out);
    }

    /**
     * What a transport is drawn as: by its registry, and where that does not say, by how far it goes. A boat and a glider
     * are told apart from the other routes by the registry constant's name, or by the name of {@code thing}, the object
     * or NPC taken (a ship, a raft).
     */
    static Kind kindOf(
            @Nullable Class<?> registry, String constant, @Nullable String thing, Point entry, Point landing) {
        int reach = Math.max(Math.abs(entry.x() - landing.x()), Math.abs(entry.y() % H - landing.y() % H));
        boolean climbs = entry.y() / H != landing.y() / H;
        if (registry == Climbs.class || registry == LadderSpecials.class) {
            return Kind.STAIRS;
        }
        List<String> words = List.of(constant.split("_"));
        if (!words.contains("LADDER") && !words.contains("DOOR") && !words.contains("GATE")) {
            if (words.contains("GLIDER")) {
                return Kind.GLIDER;
            }
            List<String> named = thing == null
                    ? List.of()
                    : List.of(thing.toUpperCase(Locale.ROOT).split("[^A-Z]+"));
            if (BOAT_WORDS.stream().anyMatch(w -> words.contains(w) || named.contains(w))) {
                return Kind.BOAT;
            }
            if (words.contains("CART")) {
                return Kind.OTHER;
            }
        }
        if (registry == Portals.class
                || registry == Levers.class
                || registry == SpiritTreeRoutes.class
                || registry == ItemUses.class
                || registry == ItemTeleports.class
                || registry == TeleportSpellRoutes.class) {
            return Kind.TELEPORT;
        }
        if (reach > FAR) {
            return Kind.TELEPORT;
        }
        if (registry == SpecialDoor.class || registry == MenuDoors.class || registry == WallCrossings.class) {
            return Kind.DOOR;
        }
        if (registry == AgilityObstacles.class
                || registry == JungleTrees.class
                || registry == Vines.class
                || registry == Webs.class
                || registry == FlameWalls.class) {
            return Kind.SHORTCUT;
        }
        if (registry == NpcRoutes.class) {
            return Kind.OTHER;
        }
        if (climbs) {
            return Kind.STAIRS;
        }
        return reach <= 2 ? Kind.DOOR : Kind.SHORTCUT;
    }

    // The map's label of the transport, its NPC named as the world names it; null where it has no verb.
    private @Nullable String action(Transport t, Kind kind, @Nullable NpcDef npc) {
        String label = TransportLabels.of(t, data);
        if (label.equals(t.name())) {
            return null;
        }
        if (label.startsWith("Command ")) {
            // An NPC's menu command, which the server data names only by its number.
            int comma = label.indexOf(", ");
            return kind == Kind.TELEPORT ? "Teleport" + (comma < 0 ? "" : label.substring(comma)) : null;
        }
        if (npc != null && npc.name() != null) {
            String lower = npc.name().toLowerCase(Locale.ROOT);
            int i = label.indexOf(lower);
            if (i >= 0) {
                label = label.substring(0, i) + npc.name() + label.substring(i + lower.length());
            }
        }
        return label;
    }

    // What one use takes from a fresh account standing at the entry: its fare in the world's items. A charge
    // takes no item.
    private Map<Integer, Long> fare(Transport t, Point entry) {
        AccountFacts fresh = new AccountFacts.Snapshot(
                data,
                new MutableInventory().snapshot(),
                new MutableBank().snapshot(),
                new MutableStats().snapshot(),
                new MutableQuests().snapshot(),
                entry);
        Map<Integer, Long> out = new LinkedHashMap<>();
        for (Transport.Consumed c : t.consumes(fresh)) {
            if (c.charge() == null) {
                out.merge(c.id(), c.count(), Long::sum);
            }
        }
        return out;
    }

    private String fareText(Map<Integer, Long> fare) {
        List<String> parts = new ArrayList<>();
        fare.forEach((item, count) -> parts.add(counted(count, item)));
        return String.join(", ", parts);
    }

    private String counted(long count, int item) {
        String name = data.itemDefs().nameOf(item);
        return count <= 1 ? name : String.format(Locale.ROOT, "%,d %s", count, name);
    }

    /**
     * A fact as a player would put it; null for one that holds for anyone as far as the map says: no game fact (a
     * player-cache key negated, a routing policy, the hits the planner keeps in hand, room in the pack), or nothing to
     * say (a level of 1, carrying what the fare takes). A player-cache key that must be set is "an unlock".
     */
    private @Nullable String word(Fact f, boolean negated, Map<Integer, Long> fare) {
        String quest = switch (f.kind()) {
            case QUEST_AT_LEAST, QUEST_COMPLETE, QUEST_EQUALS -> QuestId.nameOf(f.itemId());
            default -> "";
        };
        String item = f.itemId() > 0 ? data.itemDefs().nameOf(f.itemId()) : "";
        int n = f.threshold();
        return switch (f.kind()) {
            case CARRIED_AT_LEAST -> {
                if (!negated) {
                    yield fare.getOrDefault(f.itemId(), 0L) >= n ? null : n <= 1 ? item : counted(n, f.itemId());
                }
                yield n <= 1 ? "no " + item : "under " + counted(n, f.itemId());
            }
            case NOT_CARRYING -> {
                if (!negated) {
                    yield n <= 0 ? "no " + item : "at most " + counted(n, f.itemId());
                }
                yield "over " + counted(n, f.itemId());
            }
            case WEARING -> (negated ? "not wearing " : "wearing ") + item;
            case SKILL_AT_LEAST, BASE_SKILL_AT_LEAST -> {
                String skill = capitalised(f.skill().name().toLowerCase(Locale.ROOT));
                if (f.skill() == Skill.HITS || (n <= 1 && !negated)) {
                    yield null;
                }
                yield negated ? skill + " under " + n : skill + " " + n;
            }
            // A stage below 0 is one of the quest's ends; stage 0 is every account's.
            case QUEST_AT_LEAST ->
                n < 0
                        ? quest + (negated ? " not complete" : " complete")
                        : n == 0
                                ? (negated ? "never" : null)
                                : n == 1
                                        ? quest + (negated ? " not started" : " started")
                                        : negated ? "before " + quest + " stage " + n : quest + " stage " + n + "+";
            case QUEST_COMPLETE -> quest + (negated ? " not complete" : " complete");
            case QUEST_EQUALS -> {
                String stage = n < 0 ? quest + " complete" : quest + " stage " + n;
                yield negated ? "not at " + stage : stage;
            }
            case CARRYING_MELEE_WEAPON -> negated ? "no melee weapon" : "a melee weapon";
            case NOT_CARRYING_COMBAT_GEAR, NOT_CARRYING_TOMB_BANNED, NOT_CARRYING_MAGE_ARENA_BANNED ->
                negated ? null : f.display(data.itemDefs());
            case QUEST_POINTS_AT_LEAST -> (negated ? "under " : "") + n + " quest points";
            case TOTAL_LEVEL_AT_LEAST -> "total level " + (negated ? "under " : "") + n;
            case CACHE_BOOL, CACHE_INT_AT_LEAST, CACHE_INT_EQUALS -> negated ? null : "an unlock";
            case OWNED_AT_LEAST ->
                n <= 1
                        ? (negated ? "no " : "owning ") + item
                        : (negated ? "under " : "owning ") + counted(n, f.itemId());
            case IN_GROUP -> null;
            case ROOM_FOR, TELEPORT_SPELLS_ALLOWED, TELEPORT_JEWELLERY_ALLOWED -> null;
        };
    }

    private static String words(Kind kind) {
        return switch (kind) {
            case STAIRS -> "Stairs";
            case DOOR -> "Door";
            case BOAT -> "Boat";
            case GLIDER -> "Glider";
            case SHORTCUT -> "Shortcut";
            case TELEPORT -> "Teleport";
            case OTHER -> "Transport";
        };
    }

    private int index(String s) {
        return text.computeIfAbsent(s, k -> text.size());
    }

    private static String capitalised(String s) {
        return s.isEmpty() ? s : Character.toUpperCase(s.charAt(0)) + s.substring(1);
    }

    private static long key(int x, int y) {
        return ((long) x << 32) | (y & 0xffffffffL);
    }
}
