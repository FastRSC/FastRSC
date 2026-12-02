package fastrsc.content.plugins.authentic.skills.mining;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.LinkedHashMap;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * The ticks a rock stays empty on a world at Jagex's tick, as the recordings show,
 * a deliberate deviation (design §2, U235): Jagex's for each rock whose ObjectMining.xml time is upstream's own, where
 * upstream's seconds are 8 ticks for copper and 41 for coal (Mining.java:293); a time a world's data changed keeps it.
 */
class MiningEmptyTicksTest {

    /** Each rock of upstream's ObjectMining.xml, its id and seconds, and Jagex's ticks for it; -1 keeps upstream's. */
    @Test
    void everyRockOfUpstreamsDataHasJagexsTicks() {
        int[][] rocks = {{100, 4, 10}, {101, 4, 10}, {104, 4, 10}, {105, 4, 10}, {102, 7, 20}, {103, 7, 20}, {110, 25, 100},
            {111, 25, 100}, {112, 70, 200}, {113, 70, 200}, {315, 70, 200}, {195, 70, 200}, {196, 70, 200}, {106, 110, 400},
            {107, 110, 400}, {108, 220, 800}, {109, 220, 800}, {176, 510, 800}, {210, 900, 2400}, {211, 900, 2400},
            {114, 2, 5}, {115, 2, 5}, {1030, 5, -1}};
        Map<Integer, Integer> want = new LinkedHashMap<>();
        Map<Integer, Integer> got = new LinkedHashMap<>();
        for (int[] r : rocks) {
            want.put(r[0], r[2]);
            got.put(r[0], Mining.jagexEmptyTicks(r[0], r[1]));
        }
        assertEquals(want, got);
    }

    /** A rock whose time a world's own ObjectMining.xml sets to another value keeps that value, in upstream's seconds. */
    @Test
    void aTimeTheWorldsDataChangedIsKept() {
        assertEquals(-1, Mining.jagexEmptyTicks(110, 30));
        assertEquals(-1, Mining.jagexEmptyTicks(210, 600));
    }

    /**
     * The population's cut, base × (N − players) / N rounded down, the form of Lost City's ~scale_by_playercount
     * (player_count.rs2:1-4): coal at N 1,000 is 98 at 16 players, 96 at 37 and 95 at 44, as the recordings' coal was on
     * worlds of those populations (R-d7085495, R-64250cb4, R-374a719a); the players count up to half of N; N 0 cuts
     * nothing; Lost City's 4,000 cuts a quarter as much.
     */
    @Test
    void thePopulationCutsJagexsTicks() {
        assertEquals(98, Mining.byPopulation(100, 16, 1000));
        assertEquals(96, Mining.byPopulation(100, 37, 1000));
        assertEquals(95, Mining.byPopulation(100, 44, 1000));
        assertEquals(99, Mining.byPopulation(100, 1, 1000));
        assertEquals(1200, Mining.byPopulation(2400, 500, 1000));
        assertEquals(1200, Mining.byPopulation(2400, 2000, 1000));
        assertEquals(2400, Mining.byPopulation(2400, 300, 0));
        assertEquals(2366, Mining.byPopulation(2400, 56, 4000));
    }
}
