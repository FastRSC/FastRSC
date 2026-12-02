package fastrsc.server.persist;

import java.sql.SQLException;

/**
 * Whether a store's failure is the database out of reach, which passes, rather than the work's own, which trying again
 * would only repeat: the connection failing (SQL state class 08, or none), the server shutting down or not yet taking
 * connections (57P01 to 57P03), an idle session timed out (57P05), or out of resources (class 53, connections included).
 * A dropped database (57P04) does not pass, and fails as the work's own.
 */
public final class Unreachable {

    private Unreachable() {}

    public static boolean is(Throwable e) {
        for (Throwable t = e; t != null; t = t.getCause()) {
            if (t instanceof SQLException s) {
                String state = s.getSQLState();
                if (state == null || state.startsWith("08") || state.startsWith("53")
                        || state.startsWith("57P") && !state.equals("57P04")) {
                    return true;
                }
            }
        }
        return false;
    }
}
