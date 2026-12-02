package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Player;
import org.junit.jupiter.api.Test;

/** {@code Mob.updatePosition}'s walking-speed gate and {@code Cache.getInt} as a death location reads it. */
class GatesTest {

    @Test
    void with_a_custom_walking_speed_a_step_waits_its_walking_tick() {
        Player p = new Player("walker", 1, 18, 14);
        long t = 1_000_000;
        assertTrue(p.stepDue(t, true, 640));
        assertFalse(p.stepDue(t + 639, true, 640));
        assertTrue(p.stepDue(t + 640, true, 640));
        assertFalse(p.stepDue(t + 641, true, 640));
        assertTrue(p.stepDue(t + 641, false, 640));
    }

    @Test
    void a_death_location_reads_an_int_or_a_string_and_throws_on_anything_else() {
        Player p = new Player("dead", 2, 18, 14);
        p.cache.put("death_location_x", 120);
        p.cache.put("death_location_y", "648");
        assertEquals(120, Death.cacheInt(p, "death_location_x"));
        assertEquals(648, Death.cacheInt(p, "death_location_y"));
        assertThrows(java.util.NoSuchElementException.class, () -> Death.cacheInt(p, "missing"));
        p.cache.put("death_location_x", true);
        assertThrows(IllegalArgumentException.class, () -> Death.cacheInt(p, "death_location_x"));
    }
}
