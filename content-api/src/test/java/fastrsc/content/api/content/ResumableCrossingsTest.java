package fastrsc.content.api.content;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.content.api.content.ResumableCrossings.Crossing;
import fastrsc.content.api.model.Point;
import java.util.HashSet;
import java.util.Set;
import org.junit.jupiter.api.Test;

/**
 * The record a crossing keeps in the cache read back: its crossing, its step and its place, and nothing for a record its
 * crossing could not have written, a deliberate deviation (design §2, D-resumable-crossings).
 */
class ResumableCrossingsTest {

    @Test
    void aRecordNamesItsCrossingAndStep() {
        assertEquals(new ResumableCrossings.Saved(Crossing.LAVA_TO_DUNGEON, 3, null), ResumableCrossings.parse("lava_to_dungeon:3"));
        assertEquals(new ResumableCrossings.Saved(Crossing.LAVA_TO_KING_BLACK_DRAGON, 4, null), ResumableCrossings.parse("lava_to_kbd:4"));
    }

    @Test
    void theGrillTrapsRecordHoldsTheGrillsTile() {
        assertEquals(new ResumableCrossings.Saved(Crossing.UNDERGROUND_PASS_GRILL_TRAP, 2, Point.location(684, 3447)),
                ResumableCrossings.parse("underground_pass_grill_trap:2:684,3447"));
        assertNull(ResumableCrossings.parse("underground_pass_grill_trap:2"), "no tile");
        assertNull(ResumableCrossings.parse("lava_to_dungeon:2:684,3447"), "a tile its crossing holds none of");
        assertNull(ResumableCrossings.parse("underground_pass_grill_trap:2:685,3447"), "a tile beside a trap grill");
        assertNull(ResumableCrossings.parse("underground_pass_grill_trap:2:99999,99999"), "off the map");
        assertEquals(17, Crossing.UNDERGROUND_PASS_GRILL_TRAP.places().size(), "the trap grills of SceneryLocs.json");
    }

    @Test
    void aStepItsCrossingCannotResumeAtIsNoRecord() {
        assertNull(ResumableCrossings.parse("lava_to_dungeon:0"), "the first step, which no wait records");
        assertNull(ResumableCrossings.parse("lava_to_dungeon:5"), "past the last");
        assertEquals(4, ResumableCrossings.parse("lava_to_dungeon:4").step());
    }

    @Test
    void aMalformedRecordOrOneOfNoCrossingIsNone() {
        assertNull(ResumableCrossings.parse("lava:1"));
        assertNull(ResumableCrossings.parse("lava_to_dungeon"));
        assertNull(ResumableCrossings.parse("lava_to_dungeon:x"));
        assertNull(ResumableCrossings.parse("underground_pass_grill_trap:2:684"));
        assertNull(ResumableCrossings.parse(3));
        assertNull(ResumableCrossings.parse(null));
    }

    @Test
    void everyCrossingHasANameOfItsOwn() {
        Set<String> names = new HashSet<>();
        for (Crossing c : Crossing.values()) {
            assertEquals(true, names.add(c.recordName()), c.recordName());
            String place = c.places().stream().findFirst().map(p -> ":" + p.getX() + "," + p.getY()).orElse("");
            assertEquals(c, ResumableCrossings.parse(c.recordName() + ":1" + place).crossing());
        }
    }
}
