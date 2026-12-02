package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.world.defs.ItemDef;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * The prayer drain as Jagex's, a deliberate deviation (design §2, U200): each tick the active prayers' rates are added to
 * a count, a point is lost each time it passes 300 + 10 times the prayer bonus, and the count is kept across prayers put
 * off and on and across level sets, and starts at 0 only at login and after running out. Upstream drains
 * {@code ceil(rate * 120 / (300 * (1 + (bonus - 1) / 32)))} 120ths a tick and starts them again at each level set
 * (PrayerDrainEvent.java:41, Skills.java:118-121), a point every 5 ticks at rate 60 and bonus 1. Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class PrayerDrainTest {

    private static final int PRAYER = 5;
    /** {@code Prayers.STEEL_SKIN} and {@code ULTIMATE_STRENGTH}, rate 60 each (PrayerDef.xml). */
    private static final int STEEL_SKIN = 9;
    private static final int ULTIMATE_STRENGTH = 10;
    private static final String OUT = "You have run out of prayer points";

    private static Player prayer(GameWorld world, int level) {
        fastrsc.server.login.SkillTable skills = fastrsc.server.login.SkillTable.of(world.config);
        Player p = new Player("prayer", fastrsc.server.login.Logins.usernameToHash("prayer"), skills.count(), 14);
        System.arraycopy(skills.minLevels(), 0, p.level, 0, p.level.length);
        System.arraycopy(skills.minLevels(), 0, p.maxLevel, 0, p.maxLevel.length);
        p.level[PRAYER] = level;
        p.maxLevel[PRAYER] = level;
        p.prayerDrain = 0;
        return p;
    }

    /** The ticks, counted from 1, at which a point dropped in {@code ticks} drains. */
    private static List<Integer> drops(GameWorld world, Player p, int ticks) {
        List<Integer> at = new ArrayList<>();
        for (int t = 1; t <= ticks; t++) {
            int before = p.level[PRAYER];
            Prayers.drain(world, p);
            for (int i = p.level[PRAYER]; i < before; i++) {
                at.add(t);
            }
        }
        return at;
    }

    @Test
    void aRate60PrayerAtBonus1LosesAPointEvery310Sixtieths() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        assertEquals(60, world.image.definitions().prayers().get(STEEL_SKIN).drainRate());
        Player p = prayer(world, 50);
        p.prayers[STEEL_SKIN] = true;
        // 60 a tick against 310: 360 at the sixth, then 50 over carried, and so on; 5.17 ticks a point.
        assertEquals(List.of(6, 11, 16, 21, 26, 32, 37), drops(world, p, 37));
        assertEquals(43, p.level[PRAYER]);
    }

    @Test
    void theBonusRaisesThePoint() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        ItemDef worn = null;
        for (ItemDef d : world.image.definitions().items()) {
            if (d.isWearable() && d.prayerBonus() > 0) {
                worn = d;
                break;
            }
        }
        assertNotNull(worn, "an item with a prayer bonus");
        int point = 300 + 10 * (1 + worn.prayerBonus());
        Player p = prayer(world, 99);
        p.inventory.add(new Item(worn.id(), 1, false, true));
        p.prayers[STEEL_SKIN] = true;
        p.prayers[ULTIMATE_STRENGTH] = true;
        List<Integer> expected = new ArrayList<>();
        int count = 0;
        for (int t = 1; t <= 60; t++) {
            count += 120;
            while (count > point) {
                count -= point;
                expected.add(t);
            }
        }
        assertEquals(expected, drops(world, p, 60), "a point each " + point + " of drain, rate 120");
    }

    @Test
    void theCountIsKeptWhilePrayersAreOffAndAcrossALevelSet() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Player p = prayer(world, 50);
        p.prayers[STEEL_SKIN] = true;
        assertEquals(List.of(), drops(world, p, 3), "180 of 310");
        p.prayers[STEEL_SKIN] = false;
        assertEquals(List.of(), drops(world, p, 40), "nothing drains with no prayer on");
        assertEquals(180, p.prayerDrain);
        p.prayers[STEEL_SKIN] = true;
        assertEquals(List.of(3), drops(world, p, 3), "the fourth to sixth ticks of drain take the count past 310");
        Experience.setLevel(world, p, PRAYER, 45);
        assertEquals(50, p.prayerDrain, "a level set keeps the count");
        assertEquals(List.of(5), drops(world, p, 5), "50 and five ticks of 60 pass 310");
    }

    @Test
    void runningOutStartsTheCountAgain() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Player p = prayer(world, 1);
        p.prayers[STEEL_SKIN] = true;
        assertEquals(List.of(6), drops(world, p, 6));
        assertEquals(0, p.level[PRAYER]);
        assertFalse(p.prayers[STEEL_SKIN], "every prayer off");
        assertTrue(new String(p.out.take(), StandardCharsets.ISO_8859_1).contains(OUT));
        assertEquals(0, p.prayerDrain, "the 50 over is not kept");
        Experience.setLevel(world, p, PRAYER, 10);
        p.prayers[STEEL_SKIN] = true;
        assertEquals(List.of(6), drops(world, p, 6), "a fresh count after a recharge");
    }
}
