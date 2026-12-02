package fastrsc.world.drops;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

class NpcDropsFormatTest {

    private static String resource() throws IOException {
        try (InputStream in = NpcDropsFormat.class.getResourceAsStream(NpcDropsFormat.RESOURCE)) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8);
        }
    }

    /** Each section of the resource, its {@code variant} line through its {@code end}. */
    private static List<String> sections(String text) {
        List<String> out = new ArrayList<>();
        StringBuilder b = null;
        for (String line : text.split("\n")) {
            if (line.startsWith("variant\t")) {
                b = new StringBuilder();
            }
            if (b != null) {
                b.append(line).append('\n');
                if (line.equals("end")) {
                    out.add(b.toString());
                    b = null;
                }
            }
        }
        return out;
    }

    @Test
    void everySectionReadsBackAsWritten() throws IOException {
        List<String> sections = sections(resource());
        assertEquals(4, sections.size());
        for (String s : sections) {
            String[] key = s.substring("variant\t".length(), s.indexOf('\n')).split("\t");
            boolean openpk = Boolean.parseBoolean(key[0]);
            boolean customQuests = Boolean.parseBoolean(key[1]);
            assertEquals(s, NpcDropsFormat.write(openpk, customQuests, NpcDropsFormat.variant(openpk, customQuests)));
        }
    }

    @Test
    void theChickenDropsItsMeatAndRollsItsFeathers() {
        DropTable t = NpcDropsFormat.variant(false, false).table(3);
        assertEquals("Chicken (3)", t.description());
        assertEquals(128, t.totalWeight());
        assertEquals(List.of(new DropTable.Drop(DropTable.Kind.ITEM, 133, 1, 0, false, null),
                new DropTable.Drop(DropTable.Kind.ITEM, 381, 3, 76, false, null), new DropTable.Drop(DropTable.Kind.ITEM, 381, 10, 20, false, null),
                new DropTable.Drop(DropTable.Kind.NOTHING, -1, 0, 32, false, null)), t.drops());
    }

    @Test
    void sharedTablesStayShared() {
        NpcDrops d = NpcDropsFormat.variant(false, false);
        assertSame(d.table(4), d.table(153));
        DropTable rare = d.rare();
        assertTrue(rare.rare());
        assertSame(d.megaRare(), rare.drops().get(0).table());
        assertNull(d.kbdCustom());
        assertNull(d.badLuck());
    }

    @Test
    void badLuckTakesTheFirstBoundInHashOrder() {
        NpcDrops.BadLuck b = NpcDropsFormat.variant(false, true).badLuck();
        assertTrue(b.mitigates("kbdrdt", 1346));
        assertFalse(b.mitigates("", 1346));
        assertEquals(0, b.modifier("kbdrdt", 1346, 2000));
        // 4000 iterates before 2500, 3000 and 3500 (BadLuckMitigation.java:35-39, NpcDrops.java:1767-1776).
        assertEquals(101, b.modifier("kbdrdt", 1346, 3000));
        assertEquals(3320, b.modifier("kbdrdt", 1346, 4001));
    }
}
