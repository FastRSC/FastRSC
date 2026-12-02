package fastrsc.server.persist;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import org.junit.jupiter.api.Test;

/** The staff index compares names as the reference's SQLite does (players.xml, MySqlQueries.java). */
class StaffIndexTest {

    private static StaffIndex.Entry entry(long id, String name) {
        return new StaffIndex.Entry(id, name, 10, 0, "1.2.3.4", "1.2.3.4", 0, 3, null, null);
    }

    private final StaffIndex index = new StaffIndex(List.of(entry(5, "Zed"), entry(2, "Bob Two"), entry(9, "bobby"), entry(3, "Alice")));

    /** LIKE: ASCII letters in either case, % any run, _ any one character, a backslash itself; the first by id. */
    @Test
    void like_is_sqlites() {
        assertEquals(3, index.like("ALICE").id);
        assertEquals(2, index.like("bob%").id);
        assertEquals(2, index.like("%o%").id);
        assertEquals(9, index.like("bob_y").id);
        assertEquals(2, index.like("bob_two").id);
        assertNull(index.like("bob\\_two"), "SQLUtils' escape is a backslash SQLite matches as itself");
        assertNull(index.like("bob"));
        assertEquals(List.of(2L, 9L), index.allLike("b%").stream().map(e -> e.id).toList());
        assertTrue(StaffIndex.like("%", ""));
        assertTrue(StaffIndex.like("a%%b", "aXYb"));
        assertFalse(StaffIndex.like("a_", "a"));
        assertFalse(StaffIndex.like("É", "é"), "only ASCII letters fold");
    }

    /** LOWER(a) = LOWER(b) folds ASCII letters only; = is exact; a rename moves the entry. */
    @Test
    void lower_equals_exact_and_renames() {
        assertEquals(9, index.lowerEquals("BOBBY").id);
        assertNull(index.exact("BOBBY"));
        assertEquals(9, index.exact("bobby").id);
        index.renamed(9, "Robert");
        assertNull(index.lowerEquals("bobby"));
        assertEquals(9, index.like("rob%").id);
        assertEquals(List.of(2L, 3L, 5L, 9L), toIds(index.scan()));
    }

    private static List<Long> toIds(Iterable<StaffIndex.Entry> entries) {
        List<Long> out = new java.util.ArrayList<>();
        entries.forEach(e -> out.add(e.id));
        return out;
    }
}
