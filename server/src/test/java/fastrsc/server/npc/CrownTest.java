package fastrsc.server.npc;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

/** Which drops the occult and herbalist crowns destroy, and the prayer experience a destroyed bone gives. */
class CrownTest {

    private static boolean destroysBone(int conf, int bone) {
        return NpcDeath.bitSet(conf, NpcDeath.boneTier(bone) + 1);
    }

    private static boolean destroysHerb(int conf, int herb) {
        return NpcDeath.bitSet(conf, NpcDeath.herbTier(herb) + 1);
    }

    @Test
    void the_default_conf_destroys_every_tier() {
        for (int bone : new int[] {20, 604, 413, 814}) {
            assertTrue(destroysBone(7, bone));
        }
        for (int herb : new int[] {165, 438, 443}) {
            assertTrue(destroysHerb(7, herb));
        }
    }

    @Test
    void each_bit_picks_one_tier() {
        assertTrue(destroysBone(1, 20));
        assertTrue(destroysBone(1, 604), "bat bones are tier 0 with plain bones");
        assertFalse(destroysBone(1, 413));
        assertTrue(destroysBone(2, 413));
        assertFalse(destroysBone(2, 814));
        assertTrue(destroysBone(4, 814));
        assertFalse(destroysHerb(4, 440), "avantoe is tier 1");
        assertTrue(destroysHerb(4, 441), "kwuarm is tier 2");
        assertFalse(destroysHerb(0, 165));
    }

    @Test
    void a_bone_gives_its_rate_divided_by_two_or_by_three_with_old_prayer_experience() {
        assertEquals(15, NpcDeath.crownBoneXp(20, false));
        assertEquals(10, NpcDeath.crownBoneXp(20, true));
        assertEquals(18, NpcDeath.crownBoneXp(604, false));
        assertEquals(33, NpcDeath.crownBoneXp(413, true));
        assertEquals(240, NpcDeath.crownBoneXp(814, false));
        assertEquals(0, NpcDeath.crownBoneXp(1, false));
    }
}
