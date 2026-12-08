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
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * A batch of edits on a stored row ({@link StaffEdit.Batch}): each made on what the ones before it left, all or none, the
 * refused edit named. Its items' atomicity is {@code StaffEditsEngineTest}'s, on real worlds. Website edits are
 * a deliberate deviation (design §2, D-staff-edits).
 */
class StoredEditsBatchTest {

    private static final int COOKING = 7;
    private static final List<String> SKILLS = List.of("Attack", "Defense", "Strength", "Hits", "Ranged", "Prayer", "Magic", "Cooking");
    private static final StoredEdits REALM = new StoredEdits(null, 0, -1, 99, false, -1, true, true, SKILLS, null);

    private static CharacterRow row() {
        int[] level = {1, 1, 1, 10, 1, 1, 1, 10};
        int[] maxLevel = {1, 1, 1, 10, 1, 1, 1, 10};
        long[] exp = {0, 0, 0, 4_616, 0, 0, 0, 4_616};
        return new CharacterRow(1, "wren", "", 10, 120, 648, 0, 0, "", 0, 0, 0, level, maxLevel, exp, List.of(), List.of(), List.of(), Map.of(),
                Map.of(), Map.of(), null, null, null, null, List.of(), List.of(), List.of(), new long[8], 0, 0, null);
    }

    @Test
    void eachEditIsMadeOnWhatTheOnesBeforeItLeft() {
        CharacterRow was = row();
        StoredEdits.Result r = REALM.apply(was, new StaffEdit.Batch(List.of(new StaffEdit.Stat(COOKING, 50, 60),
                new StaffEdit.Experience(COOKING, 13_363), new StaffEdit.Location(220, 440), new StaffEdit.Fatigue(10))));
        assertNull(r.refused());
        assertEquals(20, r.next().level()[COOKING], "the experience moved the drained level the stat left");
        assertEquals(30, r.next().maxLevel()[COOKING]);
        assertEquals(53_452, r.next().xp()[COOKING]);
        assertEquals(List.of(220, 440, 15_000), List.of(r.next().x(), r.next().y(), r.next().fatigue()));
        assertEquals("[{\"current\":10,\"max\":10,\"xp\":4616},{\"current\":50,\"max\":60,\"xp\":"
                + fastrsc.server.login.SkillTable.experienceForLevel(60) + "},{\"x\":120,\"y\":648},{\"fatigue\":0}]", r.before(),
                "each edit's before, in order, the second's what the first left");
        assertEquals(4, r.line().split("\n").length, "each edit's line, one a line: " + r.line());
        assertArrayEquals(new int[] {1, 1, 1, 10, 1, 1, 1, 10}, was.level(), "the row read is left as it was");
        assertEquals(120, was.x());
    }

    @Test
    void oneEditRefusedRefusesTheBatchNamingIt() {
        StoredEdits.Result r = REALM.apply(row(), new StaffEdit.Batch(List.of(new StaffEdit.Fatigue(10), new StaffEdit.Experience(12, 5))));
        assertEquals("edit 2: no such skill on this realm", r.refused());
        assertNull(r.next(), "nothing to write");
        assertEquals("edit 1: an item is dropped only where the character plays",
                REALM.apply(row(), new StaffEdit.Batch(List.of(new StaffEdit.Drop(0, 10, false, 1, 1)))).refused());
    }

    @Test
    void aBatchIsOneToAHundredEditsNoneOfThemABatch() {
        assertThrows(IllegalArgumentException.class, () -> new StaffEdit.Batch(List.of()));
        List<StaffEdit> many = new ArrayList<>();
        for (int i = 0; i <= StaffEdit.Batch.MAX; i++) {
            many.add(new StaffEdit.Fatigue(1));
        }
        assertThrows(IllegalArgumentException.class, () -> new StaffEdit.Batch(many));
        StaffEdit.Batch one = new StaffEdit.Batch(List.of(new StaffEdit.Fatigue(1)));
        assertThrows(IllegalArgumentException.class, () -> new StaffEdit.Batch(List.of(one)));
        assertThrows(IllegalArgumentException.class, () -> StaffEdit.of(Map.of("kind", "batch", "edits", "fatigue")));
        assertThrows(IllegalArgumentException.class, () -> StaffEdit.of(Map.of("kind", "batch", "edits", List.of(1))));
    }

    @Test
    void aBatchCrossesTheWebsiteAndTheBusAsItWasMade() throws Exception {
        StaffEdit.Batch b = new StaffEdit.Batch(List.of(new StaffEdit.Spawn(StaffEdit.Box.INVENTORY, 10, false, 5),
                new StaffEdit.Experience(COOKING, 13_034_431)));
        assertEquals("{\"kind\":\"batch\",\"edits\":[" + b.edits().get(0).json() + "," + b.edits().get(1).json() + "]}", b.json());
        assertEquals(b, StaffEdit.of(Map.of("kind", "batch", "edits", List.of(
                Map.of("kind", "spawn", "to", "inventory", "item", 10, "noted", false, "amount", 5),
                Map.of("kind", "xp", "skill", COOKING, "xp", 13_034_431)))));
        assertEquals(true, b.items(), "an item edit among its edits");
        assertEquals(false, new StaffEdit.Batch(List.of(new StaffEdit.Fatigue(1))).items());
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        b.write(new DataOutputStream(bytes));
        assertEquals(b, StaffEdit.read(new DataInputStream(new ByteArrayInputStream(bytes.toByteArray()))));
    }
}
