package fastrsc.tools.rerecord;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.harness.rrec.Rec;
import java.util.List;
import org.junit.jupiter.api.Test;

class CasesTest {

    private static Translation.Conn conn() {
        Translation.Conn c = new Translation.Conn(1);
        c.packets.add(new Translation.Source(64, 10, null, null));
        c.packets.add(new Translation.Source(38, 20, null, "testreset {\"reset\":true,\"tp\":[1,2]}"));
        c.packets.add(new Translation.Source(202, 25, null, null));
        c.packets.add(new Translation.Source(38, 30, null, "testreset {\"reset\":true,\"tp\":[1,2]}"));
        c.packets.add(new Translation.Source(38, 35, null, "testreset {\"reset\":false,\"tp\":[1,3]}"));
        c.packets.add(new Translation.Source(203, 40, "203 custom only", null));
        c.packets.add(new Translation.Source(38, 50, null, "saveall"));
        for (long[] d : new long[][] {{0, 10}, {1, 20}, {3, 25}, {9, 35}, {11, 40}, {12, 50}}) {
            c.sourceDeliveries.add(new Rec.Deliver(1, d[0], d[1]));
        }
        return c;
    }

    @Test
    void aRunStartsAtEachResetOfTheAccount() {
        List<Cases.Case> runs = Cases.of(conn(), false);
        assertEquals(2, runs.size(), "the reset without reset:true re-teleports within the run");
        assertEquals(1, runs.get(0).tick());
        assertEquals(9, runs.get(1).tick());
        assertTrue(runs.get(0).whole());
        assertFalse(runs.get(1).whole() || runs.get(1).lost(), "its trigger dropped, the command after it kept");
        Translation.Conn c = conn();
        c.packets.removeLast();
        assertTrue(Cases.of(c, false).get(1).lost(), "every packet but its resets dropped");
    }

    @Test
    void aCommandChunksCaseIsEachCommandButTheResets() {
        List<Cases.Case> cases = Cases.of(conn(), true);
        assertEquals(1, cases.size());
        assertEquals(12, cases.getFirst().tick());
        assertFalse(cases.getFirst().lost());
    }
}
