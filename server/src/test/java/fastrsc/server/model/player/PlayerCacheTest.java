package fastrsc.server.model.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.function.Consumer;
import org.junit.jupiter.api.Test;

/**
 * A player's cache counts every write that may change an account key, whichever mutator makes it, and none of the
 * others' single-key writes; its views are read only, so nothing writes past the count.
 */
class PlayerCacheTest {

    private static PlayerCache cache() {
        PlayerCache c = new PlayerCache();
        c.put("global_mute", 1L);
        c.put("total_played", 5L);
        return c;
    }

    /** Whether {@code write} moved the count; some mutators count more than once (a bulk one's puts). */
    private static boolean counted(Consumer<PlayerCache> write) {
        PlayerCache c = cache();
        long before = c.accountWrites();
        write.accept(c);
        return c.accountWrites() > before;
    }

    @Test
    void every_mutator_counts_an_account_key() {
        List<Consumer<PlayerCache>> writes = List.of(
                c -> c.put("mute_expires", 2L),
                c -> c.putIfAbsent("shadow_mute", true),
                c -> c.remove("global_mute"),
                c -> c.remove("global_mute", 1L),
                c -> c.replace("global_mute", 3L),
                c -> c.replace("global_mute", 1L, 3L),
                c -> c.computeIfAbsent("mute_expires", k -> 4L),
                c -> c.computeIfPresent("global_mute", (k, v) -> 4L),
                c -> c.compute("global_mute", (k, v) -> null),
                c -> c.merge("global_mute", 6L, (a, b) -> b),
                c -> c.putAll(Map.of("a", 1)),
                c -> c.replaceAll((k, v) -> v),
                c -> c.clear(),
                PlayerCache::pollFirstEntry,
                PlayerCache::pollLastEntry);
        for (int i = 0; i < writes.size(); i++) {
            assertEquals(true, counted(writes.get(i)), "write " + i);
        }
    }

    @Test
    void a_single_key_write_of_another_key_is_not_counted() {
        assertEquals(false, counted(c -> c.put("total_played", 6L)));
        assertEquals(false, counted(c -> c.remove("total_played")));
        assertEquals(false, counted(c -> c.merge("say_delay", 1L, (a, b) -> b)));
        assertEquals(false, counted(c -> c.compute("poisoned", (k, v) -> 20)));
        assertEquals(false, counted(c -> c.get("global_mute")));
    }

    /**
     * The views read as a {@code TreeMap}'s; a write through one either throws or goes through the map's own mutators and
     * is counted (the sequenced views' removals call {@code pollFirstEntry}, {@code pollLastEntry}).
     */
    @Test
    void no_write_through_a_view_passes_the_count() {
        PlayerCache c = cache();
        TreeMap<String, Object> plain = new TreeMap<>(c);
        assertEquals(plain, c);
        assertEquals(plain.entrySet(), c.entrySet());
        assertEquals(List.copyOf(plain.keySet()), List.copyOf(c.keySet()));
        assertEquals(List.copyOf(plain.values()), List.copyOf(c.values()));
        assertEquals(plain.descendingMap(), c.descendingMap());
        List<Consumer<PlayerCache>> writes = List.of(
                m -> m.entrySet().iterator().next().setValue(9L),
                m -> m.entrySet().clear(),
                m -> m.keySet().remove("global_mute"),
                m -> m.navigableKeySet().pollFirst(),
                m -> m.descendingKeySet().clear(),
                m -> m.values().removeIf(v -> true),
                m -> m.descendingMap().put("mute_expires", 1L),
                m -> m.headMap("z").clear(),
                m -> m.headMap("z", true).put("mute_expires", 1L),
                m -> m.tailMap("a").entrySet().iterator().next().setValue(9L),
                m -> m.subMap("a", "z").remove("global_mute"),
                m -> m.reversed().pollFirstEntry(),
                m -> m.sequencedKeySet().removeFirst(),
                m -> m.sequencedValues().removeLast(),
                m -> m.sequencedEntrySet().removeFirst(),
                m -> m.firstEntry().setValue(9L));
        int threw = 0;
        for (int i = 0; i < writes.size(); i++) {
            PlayerCache m = cache();
            long before = m.accountWrites();
            try {
                writes.get(i).accept(m);
            } catch (UnsupportedOperationException e) {
                threw++;
                assertEquals(cache(), m, "write " + i + " changed nothing");
                continue;
            }
            assertTrue(m.accountWrites() > before, "write " + i + " was counted");
        }
        assertTrue(threw >= 12, threw + " of the writes threw");
    }
}
