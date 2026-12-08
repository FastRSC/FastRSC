package fastrsc.server.staff;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;

import fastrsc.server.persist.CharacterRow;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * A stored character's experience set from the website ({@link StaffEdit.Experience}): whole experience, held as quarter
 * points; both levels move by what the maximum moves, as {@code ::setxp} moves them. Website edits are
 * a deliberate deviation (design §2, D-staff-edits).
 */
class StoredEditsExperienceTest {

    private static final int COOKING = 7;
    private static final List<String> SKILLS = List.of("Attack", "Defense", "Strength", "Hits", "Ranged", "Prayer", "Magic", "Cooking");

    private static StoredEdits realm(boolean uncapped, long cap, int levelLimit) {
        return new StoredEdits(null, 0, -1, levelLimit, uncapped, cap, true, true, SKILLS, null);
    }

    private static final StoredEdits UNCAPPED = realm(true, -1, 99);

    /** A character whose Cooking is at {@code current}/{@code max} with {@code xp} quarter points, every other skill 1. */
    private static CharacterRow row(int current, int max, long xp) {
        int[] level = {1, 1, 1, 10, 1, 1, 1, current};
        int[] maxLevel = {1, 1, 1, 10, 1, 1, 1, max};
        long[] exp = {0, 0, 0, 4_616, 0, 0, 0, xp};
        return new CharacterRow(1, "wren", "", 10, 120, 648, 0, 0, "", 0, 0, 0, level, maxLevel, exp, List.of(), List.of(), List.of(), Map.of(),
                Map.of(), Map.of(), null, null, null, null, List.of(), List.of(), List.of(), new long[8], 0, 0, null);
    }

    private static StoredEdits.Result set(StoredEdits realm, CharacterRow r, long whole) {
        StoredEdits.Result out = realm.apply(r, new StaffEdit.Experience(COOKING, whole));
        assertNull(out.refused());
        return out;
    }

    private static void assertSkill(StoredEdits.Result r, int current, int max, long xp) {
        assertEquals(current, r.next().level()[COOKING], "the current level");
        assertEquals(max, r.next().maxLevel()[COOKING], "the maximum");
        assertEquals(xp, r.next().xp()[COOKING], "the quarter points");
    }

    @Test
    void raisingTheExperienceRaisesBothLevels() {
        CharacterRow was = row(10, 10, 4_616);
        StoredEdits.Result r = set(UNCAPPED, was, 13_034_431);
        assertSkill(r, 99, 99, 52_137_724);
        assertEquals("{\"current\":10,\"max\":10,\"xp\":4616}", r.before());
        assertEquals("{\"current\":99,\"max\":99,\"xp\":52137724}", r.after(), "the audit's before and after carry the quarter points");
        assertEquals("set Cooking experience to 13,034,431 at 99/99", r.line());
        assertArrayEquals(new long[] {0, 0, 0, 4_616, 0, 0, 0, 4_616}, was.xp(), "the row read is left as it was");
    }

    @Test
    void theCurrentLevelKeepsItsDistanceFromTheMaximum() {
        assertSkill(set(UNCAPPED, row(7, 10, 4_616), 4_470), 17, 20, 17_880);
        assertSkill(set(UNCAPPED, row(12, 10, 4_616), 4_470), 22, 20, 17_880);
        assertSkill(set(UNCAPPED, row(50, 60, 1_094_968), 53_452 / 4), 20, 30, 53_452);
    }

    @Test
    void experienceWithinTheLevelMovesNoLevel() {
        assertSkill(set(UNCAPPED, row(7, 10, 4_616), 1_200), 7, 10, 4_800);
    }

    @Test
    void zeroIsLevelOne() {
        assertSkill(set(UNCAPPED, row(10, 10, 4_616), 0), 1, 1, 0);
    }

    @Test
    void anUncappedRealmHoldsTheCountPastAnInt() {
        assertSkill(set(UNCAPPED, row(10, 10, 4_616), 600_000_000), 99, 99, 2_400_000_000L);
        assertSkill(set(realm(true, -1, 120), row(10, 10, 4_616), 600_000_000), 120, 120, 2_400_000_000L);
        assertSkill(set(UNCAPPED, row(10, 10, 4_616), StaffEdit.Experience.MAX), 99, 99, StaffEdit.Experience.MAX * 4);
        assertThrows(IllegalArgumentException.class, () -> new StaffEdit.Experience(COOKING, StaffEdit.Experience.MAX + 1));
        assertThrows(IllegalArgumentException.class, () -> new StaffEdit.Experience(COOKING, -1));
    }

    @Test
    void aCappedRealmHoldsUpstreamsInt() {
        StoredEdits capped = realm(false, -1, 99);
        assertSkill(set(capped, row(10, 10, 4_616), 600_000_000), 99, 99, (int) 2_400_000_000L);
        StoredEdits.Result past = capped.apply(row(10, 10, 4_616), new StaffEdit.Experience(COOKING, 1L << 30));
        assertEquals("this realm holds at most 1,073,741,823 experience a skill", past.refused(), "never wrapped");
        assertSkill(set(realm(false, 4_000_000_000L, 99), row(10, 10, 4_616), 1_000_000_001), 99, 99, (int) 4_000_000_000L);
    }

    @Test
    void noSuchSkillIsRefused() {
        assertEquals("no such skill on this realm", UNCAPPED.apply(row(10, 10, 4_616), new StaffEdit.Experience(8, 5)).refused());
    }

    @Test
    void theEditReadsAndWritesItsWholeExperience() throws Exception {
        StaffEdit e = new StaffEdit.Experience(COOKING, 600_000_000_000L);
        assertEquals("{\"kind\":\"xp\",\"skill\":7,\"xp\":600000000000}", e.json());
        assertEquals(e, StaffEdit.of(Map.of("kind", "xp", "skill", 7, "xp", 600_000_000_000L)));
        assertEquals(new StaffEdit.Experience(COOKING, 5), StaffEdit.of(Map.of("kind", "xp", "skill", 7, "xp", 5)));
        assertThrows(IllegalArgumentException.class, () -> StaffEdit.of(Map.of("kind", "xp", "skill", 7, "xp", 1.5)));
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        e.write(new DataOutputStream(b));
        assertEquals(e, StaffEdit.read(new DataInputStream(new ByteArrayInputStream(b.toByteArray()))));
    }
}
