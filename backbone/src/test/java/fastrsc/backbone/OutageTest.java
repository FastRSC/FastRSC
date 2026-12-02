package fastrsc.backbone;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.sql.SQLException;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/** What is an outage to wait out, and what it logs. */
class OutageTest {

    private static RuntimeException sql(String state) {
        return new Database.DatabaseException(new SQLException("failed", state));
    }

    @Test
    void the_database_out_of_reach_is_an_outage_and_nothing_else_is() {
        for (String state : new String[] {null, "08006", "08001", "53300", "53100", "57P01", "57P02", "57P03", "57P05"}) {
            assertTrue(Outage.outOfReach(sql(state)), String.valueOf(state));
        }
        for (String state : new String[] {"23505", "22001", "42P01", "40001", "57014", "57P04"}) {
            assertFalse(Outage.outOfReach(sql(state)), state);
        }
        assertFalse(Outage.outOfReach(new IllegalStateException("a member is no identity")));
        assertTrue(Outage.outOfReach(new RuntimeException(new SQLException("wrapped", "08003"))));
    }

    /** Logged as it starts and as it ends, not on every try; a failure of the work's own is the caller's, not logged here. */
    @Test
    void an_outage_is_logged_as_it_starts_and_ends() {
        List<String> lines = new ArrayList<>();
        Outage o = new Outage("the work", lines::add);
        o.reached();
        assertFalse(o.waitOut(sql("23505")));
        assertTrue(o.waitOut(sql("08006")));
        assertTrue(o.waitOut(sql("08006")));
        assertTrue(o.waitOut(sql("57P01")));
        o.reached();
        o.reached();
        assertEquals(2, lines.size(), lines.toString());
        assertTrue(lines.get(0).startsWith("the work: the database is out of reach, waiting: "), lines.get(0));
        assertEquals("the work: the database is reached again, after 3 failed tries", lines.get(1));
    }

    /**
     * A closed database opens no connection outside its pool, its own lines' included, as its pool gives none: a world
     * whose database was closed beats no more. What either throws is the database out of reach.
     */
    @Test
    void a_closed_database_opens_no_connection_of_its_own() {
        Database db = Pg.open(Pg.fresh(), "closing");
        Database.Own line = db.own("line");
        assertEquals(1, (int) line.tx(c -> 1));
        db.close();
        RuntimeException own = assertThrows(RuntimeException.class, () -> line.tx(c -> 1));
        assertTrue(Outage.outOfReach(own), own.toString());
        SQLException dedicated = assertThrows(SQLException.class, () -> db.dedicated("after"));
        assertTrue(Outage.outOfReach(dedicated), dedicated.toString());
        RuntimeException pooled = assertThrows(RuntimeException.class, () -> db.tx(c -> 1));
        assertTrue(Outage.outOfReach(pooled), pooled.toString());
        line.close();
    }
}
