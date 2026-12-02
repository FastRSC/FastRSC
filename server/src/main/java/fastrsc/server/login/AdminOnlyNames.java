package fastrsc.server.login;

import java.util.List;

/**
 * Names only an Admin or the operator gives an account: a registration refuses one as a name not allowed, an import as
 * a reserved name, and a rename by staff below Admin; the operator's tools, told so, and an Admin's {@code ::rename}
 * take one. "shar" is upstream's own: {@code ::bank} and {@code ::quickbank} open the bank for the account of that
 * name below Admin (Event.java:177). A name is one of these when its hash is, as a login and that test compare names,
 * so case, a character outside the name set and the spaces at either end are not told apart.
 * A deliberate deviation (design §2, D-admin-only-names).
 */
public final class AdminOnlyNames {

    /** The names, one per entry. */
    public static final List<String> NAMES = List.of("shar");

    private static final long[] HASHES = NAMES.stream().mapToLong(Logins::usernameToHash).toArray();

    private AdminOnlyNames() {}

    /** Whether {@code name} is one only an Admin or the operator gives. */
    public static boolean holds(String name) {
        long h = Logins.usernameToHash(name);
        for (long x : HASHES) {
            if (x == h) {
                return true;
            }
        }
        return false;
    }
}
