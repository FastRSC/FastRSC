package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import fastrsc.server.model.player.Player;
import java.util.ArrayList;
import java.util.List;
import java.util.SplittableRandom;
import org.junit.jupiter.api.Test;

/**
 * A reader's global chat settings ({@code private_message_global}, {@code global_message_color}, reference
 * World.java:1089-1119) as global chat reads them: what the cache holds now, read from it once a change.
 */
class GlobalChatReaderTest {

    private static final String[] KEYS = {"private_message_global", "global_message_color", "say_delay", "other"};

    @Test
    void every_read_is_the_caches_and_the_cache_is_read_once_a_change() {
        SplittableRandom r = new SplittableRandom(4);
        List<Player> readers = new ArrayList<>();
        for (int i = 0; i < 500; i++) {
            readers.add(new Player("r" + i, i + 1, 18, 0));
        }
        int[] changes = new int[readers.size()];
        for (int round = 0; round < 400; round++) {
            for (int i = 0; i < readers.size(); i++) {
                Player p = readers.get(i);
                if (r.nextInt(50) == 0) {
                    String key = KEYS[r.nextInt(KEYS.length)];
                    if (r.nextBoolean()) {
                        p.cache.remove(key);
                    } else {
                        p.cache.put(key, key.equals("global_message_color") ? "@" + "ryg".charAt(r.nextInt(3)) + "e@" : 1L);
                    }
                    changes[i]++;
                }
                for (int line = 0; line < 3; line++) {
                    assertEquals(p.cache.containsKey("private_message_global"), GlobalChat.reader(p).asPrivate);
                    Object c = p.cache.get("global_message_color");
                    assertEquals(c == null ? "@cya@" : c, GlobalChat.colour(p));
                }
            }
        }
        for (int i = 0; i < readers.size(); i++) {
            // Removing an absent key counts as a write too; never more reads than the first and one a change.
            int reads = GlobalChat.reader(readers.get(i)).reads;
            assertEquals(true, reads <= 1 + changes[i], reads + " reads for " + changes[i] + " changes");
        }
    }

    @Test
    void a_colour_of_another_type_throws_on_every_line() {
        Player p = new Player("r", 1, 18, 0);
        p.cache.put("global_message_color", 7L);
        assertThrows(IllegalArgumentException.class, () -> GlobalChat.colour(p));
        assertThrows(IllegalArgumentException.class, () -> GlobalChat.colour(p));
        p.cache.put("global_message_color", "@red@");
        assertEquals("@red@", GlobalChat.colour(p));
    }
}
