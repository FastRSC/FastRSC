package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assertions.fail;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.TimeUnit;
import openrsc.livemap.stream.Viewer;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * An anonymous viewer of a {@link WorldHub}, its world rebuilt from the frames it is sent as live-map's page rebuilds
 * it. Every frame is checked as it is read: none carries a word of {@code secrets}, none is chat or what a player holds,
 * and a chat history holds no line; a row's only line is over its head; no teleport bubble is in the hidden area or
 * carries flags or a player's tile; a projectile's caster and victim are rows it holds.
 */
final class AnonymousViewer {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    /**
     * The columns a public player row may hold: key, id, x, z, dir, inCombat, hp (as the bar's steps), appearance,
     * skulled, dmg and dmgTick, msg and msgTick (a dialogue line), bubble and bubbleTick (its action bubble); never its
     * name, max hits, combat level or flags.
     */
    // With 21, the worn items: public as the look is.
    static final Set<Integer> PLAYER_COLUMNS = Set.of(0, 1, 2, 3, 5, 6, 7, 10, 11, 12, 13, 14, 15, 16, 17, 21);

    final Viewer viewer = new Viewer(false);
    final WorldHub.Watcher watcher;
    final Map<String, Map<Long, List<@Nullable Object>>> rows = new LinkedHashMap<>();
    /** Every player id this viewer was ever sent, with its player's look: an id is one player's alone. */
    final Map<Long, @Nullable Object> playerKeys = new HashMap<>();

    final List<String> frames = new ArrayList<>();
    /** Every teleport bubble this viewer was sent, as {@code [x, z, kind, flags]}. */
    final List<List<Long>> bubbles = new ArrayList<>();
    /** Every projectile this viewer was sent, as {@code [class, key, class, key, type]}. */
    final List<List<Object>> projectiles = new ArrayList<>();

    private final List<String> secrets;

    @Nullable
    JsonNode worlds;

    AnonymousViewer(WorldHub hub, List<String> secrets) throws InterruptedException {
        this.secrets = secrets;
        for (String cls : FeedWorld.CLASSES) {
            rows.put(cls, new LinkedHashMap<>());
        }
        watcher = hub.join(Subs.of(viewer.client), null, WorldHub.FIRST);
    }

    /** Reads frames up to the next {@code world} frame and applies it; fails when none comes in 5 s. */
    JsonNode nextWorld() throws InterruptedException {
        while (true) {
            JsonNode n = read();
            assertNotNull(n, "expected a world frame");
            if (n.get("e").asString().equals("world")) {
                apply(n.get("d"));
                return n.get("d");
            }
        }
    }

    /** Reads every frame sent within 400 ms of the last; a world frame among them fails. */
    void drainQuiet() throws InterruptedException {
        for (JsonNode n; (n = read(400)) != null; ) {
            assertFalse(n.get("e").asString().equals("world"), "an unexpected world frame: " + n);
        }
    }

    private @Nullable JsonNode read() throws InterruptedException {
        return read(5_000);
    }

    private @Nullable JsonNode read(long ms) throws InterruptedException {
        String f = viewer.sent.poll(ms, TimeUnit.MILLISECONDS);
        if (f == null) {
            return null;
        }
        frames.add(f);
        for (String s : secrets) {
            assertFalse(f.contains(s), "an anonymous viewer was sent \"" + s + "\": " + f);
        }
        JsonNode n = MAPPER.readTree(f);
        switch (n.get("e").asString()) {
            case "chat" -> fail("an anonymous viewer was sent chat: " + f);
            case "details" -> fail("an anonymous viewer was sent what a player holds: " + f);
            case "chat-history" -> assertEquals(0, n.get("d").get("lines").size(), f);
            case "worlds" -> {
                worlds = n.get("d");
                for (JsonNode w : n.get("d")) {
                    Set<String> fields = new HashSet<>();
                    w.propertyNames().forEach(fields::add);
                    assertEquals(Set.of("world", "name", "live", "players", "npcs", "ground"), fields, f);
                }
            }
            default -> {}
        }
        return n;
    }

    private void apply(JsonNode d) {
        if (d.path("full").asBoolean()) {
            rows.values().forEach(Map::clear);
        }
        for (String cls : FeedWorld.CLASSES) {
            Map<Long, List<@Nullable Object>> pool = rows.get(cls);
            JsonNode c = d.path(cls);
            for (JsonNode row : c.path("u")) {
                long key = row.get(0).asLong();
                if (cls.equals("players")) {
                    assertTrue(key >= 1 && key < (1L << 53), "a player key a browser holds exactly: " + key);
                    Object look = row.size() > 10 && !row.get(10).isNull()
                            ? row.get(10).asString()
                            : null;
                    Object owner = playerKeys.putIfAbsent(key, look);
                    assertTrue(owner == null || owner.equals(look), "a player id given to another player: " + key);
                    assertNull(pool.get(key), "an add of a player id held: " + key);
                }
                pool.put(key, values(row));
            }
            for (JsonNode p : c.path("p")) {
                List<@Nullable Object> row = pool.get(p.get(0).asLong());
                assertNotNull(row, cls + " patch of a row not sent: " + p);
                for (int k = 1; k + 1 < p.size(); k += 2) {
                    int col = p.get(k).asInt();
                    while (row.size() <= col) {
                        row.add(null);
                    }
                    row.set(col, value(p.get(k + 1)));
                }
            }
            for (JsonNode r : c.path("r")) {
                assertNotNull(pool.remove(r.asLong()), cls + " removal of a row not sent: " + r);
            }
        }
        for (List<@Nullable Object> row : rows.get("players").values()) {
            for (int col = 0; col < row.size(); col++) {
                if (!PLAYER_COLUMNS.contains(col)) {
                    assertNull(row.get(col), "a player's column " + FeedWorld.COLUMNS.get(col) + ": " + row);
                }
            }
            if (row.size() > 7 && row.get(7) instanceof Long bar) {
                assertTrue(bar >= 0 && bar <= PublicScope.BAR_STEPS, "a player's hits beyond the bar's steps: " + row);
                assertTrue(
                        row.size() > 13 && row.get(13) != null, "a player's hits though it was never seen hit: " + row);
            }
        }
        for (JsonNode b : d.path("bubbles")) {
            assertFalse(hiddenArea(b.get(0).asLong(), b.get(1).asLong()), "a bubble in the hidden area: " + b);
            assertEquals(0, b.get(3).asLong(), "a bubble's flags: " + b);
            assertEquals(
                    List.of(b.get(0).asLong(), b.get(1).asLong()),
                    List.of(b.get(4).asLong(), b.get(5).asLong()),
                    "a bubble's player's tile, its own: " + b);
            List<Long> bubble = new ArrayList<>();
            b.forEach(v -> bubble.add(v.asLong()));
            bubbles.add(bubble);
        }
        for (JsonNode p : d.path("projectiles")) {
            assertTrue(rows.get(p.get(0).asString()).containsKey(p.get(1).asLong()), "a projectile's caster not held: " + p);
            assertTrue(rows.get(p.get(2).asString()).containsKey(p.get(3).asLong()), "a projectile's victim not held: " + p);
            projectiles.add(List.of(p.get(0).asString(), p.get(1).asLong(), p.get(2).asString(), p.get(3).asLong(),
                    p.get(4).asLong()));
        }
        for (String cls : FeedWorld.CLASSES) {
            for (List<@Nullable Object> row : rows.get(cls).values()) {
                long x = (Long) row.get(2);
                long z = (Long) row.get(3);
                assertFalse(hiddenArea(x, z), cls + " row in the hidden area: " + row);
                // A player's action bubble is the public's; an NPC's is not in the feed.
                for (int col = cls.equals("players") ? 18 : 16; col <= 18 && col < row.size(); col++) {
                    assertNull(row.get(col), cls + "'s " + FeedWorld.COLUMNS.get(col) + ": " + row);
                }
            }
        }
    }

    /** The wilderness's floor-local rule, as the feed flags it: west of x 336, z mod 944 below 427. */
    static boolean inWilderness(long x, long z) {
        return x < 336 && Math.floorMod(z, 944) < 427;
    }

    /**
     * The tiles the public map hides, written apart from the service's: the wilderness, and the rectangle it draws, x 47
     * to 336 by z mod 944 95 to 430.
     */
    static boolean hiddenArea(long x, long z) {
        long row = Math.floorMod(z, 944);
        return inWilderness(x, z) || (x >= 47 && x <= 336 && row >= 95 && row <= 430);
    }

    /** The key of the player row whose appearance is {@code look}; null when none. */
    @Nullable
    Long keyOf(String look) {
        for (Map.Entry<Long, List<@Nullable Object>> e : rows.get("players").entrySet()) {
            List<@Nullable Object> r = e.getValue();
            if (r.size() > 10 && look.equals(r.get(10))) {
                return e.getKey();
            }
        }
        return null;
    }

    private static List<@Nullable Object> values(JsonNode row) {
        List<@Nullable Object> out = new ArrayList<>();
        row.forEach(n -> out.add(value(n)));
        return out;
    }

    private static @Nullable Object value(JsonNode n) {
        return n.isNull() ? null : n.isIntegralNumber() ? (Object) n.asLong() : n.asString();
    }
}
