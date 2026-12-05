package fastrsc.content.api.model;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

/** Upstream's Jagex coordinates (Point.java:614-685), unverified by the corpus. */
class PointTest {

    @Test
    void aSectorCentreIsFiveDigitsAndRoundTrips() {
        Point spawn = new Point(120, 648);
        assertEquals("05050", spawn.pointToJagexPoint());
        assertEquals(spawn, Point.jagexPointToPoint("05050"));
    }

    @Test
    void anOffsetIsTenCharactersWithTheSixthSkipped() {
        assertEquals("05051 3012", new Point(126, 684).pointToJagexPoint());
        assertEquals(new Point(126, 684), Point.jagexPointToPoint("05051 3012"));
        assertEquals(new Point(126, 684), Point.jagexPointToPoint("05051x3012"));
    }

    @Test
    void anOffsetPast47CarriesIntoTheSector() {
        assertEquals(new Point(126, 684), Point.jagexPointToPoint("05050 3060"));
    }

    @Test
    void anUpperFloorIsItsHeightDigit() {
        Point upstairs = new Point(120, 648 + 944);
        assertEquals("15050", upstairs.pointToJagexPoint());
        assertEquals(upstairs, Point.jagexPointToPoint("15050"));
    }

    @Test
    void aBadLengthOrDigitIsTheRefusalPoint() {
        assertEquals(new Point(Point.UNABLE_TO_CONVERT, Point.BAD_COORDINATE_LENGTH), Point.jagexPointToPoint("050500"));
        assertEquals(new Point(Point.UNABLE_TO_CONVERT, Point.NOT_A_NUMBER), Point.jagexPointToPoint("0a050"));
        assertEquals(new Point(Point.UNABLE_TO_CONVERT, Point.NOT_A_NUMBER), Point.jagexPointToPoint("05050 30x0"));
    }

    @Test
    void theLocationNameIsTheFirstAreaInUpstreamsOrder() {
        // The Seers party hall's ground floor lies inside Seers: the hall is tested first.
        assertEquals("Seers Party Hall", new Point(495, 467).returnLocationName());
        assertEquals("Seers", new Point(510, 450).returnLocationName());
        // The tutorial landing lies on the island and is tested first.
        assertEquals("Tutorial Landing", new Point(215, 740).returnLocationName());
        assertEquals("F2P Wilderness", new Point(220, 400).returnLocationName());
        assertEquals("Wilderness", new Point(3, 4).returnLocationName());
        assertEquals("3,700", new Point(3, 700).returnLocationName());
    }
}
