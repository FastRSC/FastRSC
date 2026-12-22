package fastrsc.tools.realmbake;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.List;
import org.junit.jupiter.api.Test;

class RulerWorldTest {

    record Loc(int id, int x, int y, int dir) {}

    @Test
    void a_later_location_at_the_same_place_takes_the_earliers() {
        List<Loc> locs = List.of(new Loc(1, 177, 655, 0), new Loc(51, 374, 3352, 2), new Loc(1, 115, 532, 0), new Loc(2, 115, 532, 2),
                new Loc(1237, 374, 3352, 6), new Loc(1, 177, 655, 0));
        assertEquals(List.of(locs.get(3), locs.get(4), locs.get(5)), RulerWorld.registered(locs, l -> List.of(l.x(), l.y())));
        assertEquals(List.of(locs.get(1), locs.get(2), locs.get(3), locs.get(4), locs.get(5)),
                RulerWorld.registered(locs, l -> List.of(l.x(), l.y(), l.dir())));
    }
}
