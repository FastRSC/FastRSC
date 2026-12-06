package fastrsc.web.map;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.Semaphore;
import java.util.concurrent.TimeUnit;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;

/**
 * A character online on a world as the world's feed shows it, for the staff character page: its tile, hits, combat
 * level and, as the feed sends them for a player it is asked about ({@link WorldHub#probe}), its inventory, bank,
 * skills, quests, cache, fatigue and, on a world with the equipment tab, equipment. A
 * staff member of group {@code group} sees it as {@link StaffScope} would show it them on the map: invisible staff of a
 * senior group not at all.
 */
public final class CharacterLive implements AutoCloseable {

    /** How long a wait for the next frame lasts at most: the row is looked for again at least this often. */
    private static final long WAIT_MS = 1_000;

    private final WorldHub hub;
    private final int world;
    private final String name;
    private final StaffScope scope;
    private final Semaphore changed = new Semaphore(0);
    private WorldHub.@Nullable Probe probe;

    /**
     * The character named {@code name} on world {@code world}, seen by a staff member of group {@code group} who reads
     * characters.
     */
    public CharacterLive(WorldHub hub, int world, String name, int group) {
        this.hub = hub;
        this.world = world;
        this.name = name;
        this.scope = new StaffScope(group, false, false, true);
    }

    /**
     * What the feed shows of the character now: {@code {"world", "x", "y", "floor", "hp", "maxHp", "combat", "inCombat",
     * "inventory", "bank", "skills", "quests", "cache", "fatigue", "equipment"}}, each stack {@code {"item", "amount",
     * "noted", "worn"}}, each skill {@code {"current", "max", "experience"}} in the game's order, each quest
     * {@code {"id", "stage"}}, each cache entry {@code {"key", "type", "value"}} by key as a save stores it, each item
     * worn {@code {"slot", "item", "amount", "noted"}}, as the stored character's; each of the details null until the
     * feed has sent it; null while the world's feed does not show it. Its details are asked of the feed from the first
     * call on.
     */
    public synchronized @Nullable Map<String, Object> now() {
        FeedWorld w = feed();
        long key = w == null ? -1 : w.playerNamed(name);
        List<@Nullable Object> row = key < 0 ? null : w.row("players", key);
        if (row == null || scope.hides(row)) {
            reprobe(null, -1);
            return null;
        }
        reprobe(w, key);
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("world", world);
        long z = number(row, WorldWire.Z);
        o.put("x", number(row, WorldWire.X));
        o.put("y", z % FLOOR_ROWS);
        o.put("floor", z / FLOOR_ROWS);
        o.put("hp", number(row, WorldWire.HP));
        o.put("maxHp", number(row, WorldWire.MAX_HP));
        o.put("combat", number(row, WorldWire.COMBAT));
        Object fighting = row.size() > WorldWire.IN_COMBAT ? row.get(WorldWire.IN_COMBAT) : null;
        o.put("inCombat", Boolean.TRUE.equals(fighting) || fighting instanceof Number n && n.longValue() != 0);
        WorldWire.PlayerDetails d = w.details(key);
        if (d != null && d.gone()) {
            d = null;
        }
        o.put("inventory", d == null ? null : stacks(d.inventory()));
        o.put("bank", d == null ? null : stacks(d.bank()));
        o.put("skills", d == null || d.skills() == null ? null : skills(d.skills()));
        o.put("quests", d == null || d.quests() == null ? null : quests(d.quests()));
        o.put("cache", d == null || d.cache() == null ? null : cache(d.cache()));
        o.put("fatigue", d == null ? null : d.fatigue());
        o.put("equipment", d == null || d.equipment() == null ? null : worn(d.equipment()));
        return o;
    }

    /** Waits for the world's next frame, or {@link #WAIT_MS} at most. */
    public void await() throws InterruptedException {
        var _ = changed.tryAcquire(WAIT_MS, TimeUnit.MILLISECONDS);
        changed.drainPermits();
    }

    /** The rows of a floor in the feed's {@code z}: a floor's tiles are this many rows below the one under it. */
    private static final long FLOOR_ROWS = 944;

    private @Nullable FeedWorld feed() {
        // A world's number is the deployment's: no two realms share one (WorldsEndpoint.byNumber).
        for (FeedWorld f : hub.worlds()) {
            if (f.number() == world) {
                return f;
            }
        }
        return null;
    }

    private void reprobe(@Nullable FeedWorld w, long key) {
        if (probe != null && (probe.world() != w || probe.key() != key)) {
            probe.close();
            probe = null;
        }
        if (probe == null && w != null) {
            probe = hub.probe(w, key, changed::release);
        }
    }

    private static long number(List<@Nullable Object> row, int column) {
        return column < row.size() && row.get(column) instanceof Number n ? n.longValue() : 0;
    }

    private static @Nullable List<Map<String, Object>> stacks(@Nullable List<WorldWire.Held> held) {
        if (held == null) {
            return null;
        }
        List<Map<String, Object>> out = new ArrayList<>(held.size());
        for (WorldWire.Held h : held) {
            Map<String, Object> s = new LinkedHashMap<>();
            s.put("item", h.id());
            s.put("amount", h.amount());
            s.put("noted", (h.bits() & WorldWire.HELD_NOTED) != 0);
            s.put("worn", (h.bits() & WorldWire.HELD_WIELDED) != 0);
            out.add(s);
        }
        return out;
    }

    private static List<Map<String, Object>> skills(List<WorldWire.Skill> skills) {
        List<Map<String, Object>> out = new ArrayList<>(skills.size());
        for (WorldWire.Skill k : skills) {
            Map<String, Object> s = new LinkedHashMap<>();
            s.put("current", k.current());
            s.put("max", k.max());
            s.put("experience", k.xp());
            out.add(s);
        }
        return out;
    }

    private static List<Map<String, Object>> quests(List<WorldWire.QuestStage> quests) {
        List<Map<String, Object>> out = new ArrayList<>(quests.size());
        for (WorldWire.QuestStage q : quests) {
            Map<String, Object> s = new LinkedHashMap<>();
            s.put("id", q.id());
            s.put("stage", q.stage());
            out.add(s);
        }
        return out;
    }

    /** The cache by key, each value as its string, as the stored character's ({@code StaffReads.CacheEntry}). */
    private static List<Map<String, Object>> cache(Map<String, Object> cache) {
        List<Map<String, Object>> out = new ArrayList<>(cache.size());
        for (Map.Entry<String, Object> e : new java.util.TreeMap<>(cache).entrySet()) {
            Map<String, Object> s = new LinkedHashMap<>();
            s.put("key", e.getKey());
            s.put("type", switch (e.getValue()) {
                case Integer _ -> "int";
                case Boolean _ -> "boolean";
                case Long _ -> "long";
                default -> "string";
            });
            s.put("value", String.valueOf(e.getValue()));
            out.add(s);
        }
        return out;
    }

    private static List<Map<String, Object>> worn(List<WorldWire.Worn> worn) {
        List<Map<String, Object>> out = new ArrayList<>(worn.size());
        for (WorldWire.Worn w : worn) {
            Map<String, Object> s = new LinkedHashMap<>();
            s.put("slot", w.slot());
            s.put("item", w.id());
            s.put("amount", w.amount());
            s.put("noted", (w.bits() & WorldWire.HELD_NOTED) != 0);
            out.add(s);
        }
        return out;
    }

    @Override
    public synchronized void close() {
        reprobe(null, -1);
    }
}
