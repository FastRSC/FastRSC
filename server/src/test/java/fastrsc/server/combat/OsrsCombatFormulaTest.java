package fastrsc.server.combat;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

/** The OSRS formula's rolls and max hits ({@code OSRSCombatFormula}), behind {@code osrs_combat_melee} and {@code osrs_combat_ranged}. */
class OsrsCombatFormulaTest {

    @Test
    void the_melee_max_hit_rounds_half_up_through_the_plus_320() {
        assertEquals(11, OsrsCombatFormula.meleeMaxHit(99 + 3 + 8, 0));
        assertEquals(20, OsrsCombatFormula.meleeMaxHit(99 + 3 + 8, 50));
        assertEquals(1, OsrsCombatFormula.meleeMaxHit(1 + 8, 0));
    }

    @Test
    void the_melee_chance_under_the_defence_roll_is_one_minus_the_usual() {
        assertEquals(1 - 5002.0 / 20002.0, OsrsCombatFormula.meleeHitChance(10000, 5000), 1e-12);
        assertEquals(1 - 5000.0 / 20002.0, OsrsCombatFormula.meleeHitChance(5000, 10000), 1e-12);
        assertTrue(OsrsCombatFormula.meleeHitChance(5000, 10000) > OsrsCombatFormula.meleeHitChance(10000, 5000));
        assertEquals(1 - 10000.0 / 20002.0, OsrsCombatFormula.meleeHitChance(10000, 10000), 1e-12);
    }

    @Test
    void the_ranged_chance_has_the_one_outside_the_doubling() {
        assertEquals(1 - 5002.0 / 20001.0, OsrsCombatFormula.rangedHitChance(10000, 5000), 1e-12);
        assertEquals(5000.0 / 20001.0, OsrsCombatFormula.rangedHitChance(5000, 10000), 1e-12);
    }

    @Test
    void the_ranged_max_hit_rounds_to_the_nearest_and_the_rolls_read_the_tables() {
        assertEquals(21, OsrsCombatFormula.rangedMaxHit(99, 1092), "rune spear, power 60");
        assertEquals(1, OsrsCombatFormula.rangedMaxHit(1, 0));
        assertEquals(107 * 133, OsrsCombatFormula.rangedAttackRoll(99, 657), "magic shortbow, aim 69");
        assertEquals(122, OsrsCombatFormula.rangedPower(1451));
        assertEquals(94, OsrsCombatFormula.rangedAim(1453));
        assertEquals(1, OsrsCombatFormula.rangedAim(1013), "a dart's aim is 1, not OSRS's 0");
        assertEquals(0, OsrsCombatFormula.rangedPower(189), "a bow has no power");
    }
}
