package fastrsc.world.spawn;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

/**
 * Jagex's floor restriction per NPC type (U246): the 2001 config's move_restrict for its types, the recordings' verdict
 * for later ones, none for the rest.
 */
class MoveRestrictTest {

    private static final int COW = 6;
    private static final int MAN = 11;
    private static final int BANKER = 95;
    private static final int FAIRY_BANKER = 224;
    private static final int NOTERAZZO = 233;
    private static final int GNOME_LOCAL = 592;
    private static final int MOURNER = 502;

    @Test
    void theTableGivesEachTypeItsRestriction() {
        assertEquals(MoveRestrict.OUTDOORS, MoveRestrict.of(COW));
        assertEquals(MoveRestrict.INDOORS, MoveRestrict.of(BANKER));
        assertEquals(MoveRestrict.INDOORS, MoveRestrict.of(FAIRY_BANKER));
        assertEquals(MoveRestrict.INDOORS, MoveRestrict.of(NOTERAZZO));
        assertEquals(MoveRestrict.OUTDOORS, MoveRestrict.of(GNOME_LOCAL));
        assertEquals(MoveRestrict.INDOORS, MoveRestrict.of(MOURNER));
        assertEquals(MoveRestrict.NONE, MoveRestrict.of(MAN));
    }

    @Test
    void outdoorsOnlyForbidsIndoorFloorAndIndoorsOnlyTheRest() {
        assertTrue(MoveRestrict.forbids(MoveRestrict.OUTDOORS, true));
        assertFalse(MoveRestrict.forbids(MoveRestrict.OUTDOORS, false));
        assertTrue(MoveRestrict.forbids(MoveRestrict.INDOORS, false));
        assertFalse(MoveRestrict.forbids(MoveRestrict.INDOORS, true));
        assertFalse(MoveRestrict.forbids(MoveRestrict.NONE, true));
        assertFalse(MoveRestrict.forbids(MoveRestrict.NONE, false));
    }
}
