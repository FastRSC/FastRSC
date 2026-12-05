package fastrsc.server.login;

/** A login's username as the login handler reads it: the authentic clients' base-37 hash, and the sanitizing. */
public final class Usernames {

    private Usernames() {}

    /**
     * {@code DataConversions.hashToUsername} (DataConversions.java:432-451): a letter after a space or at the start in upper
     * case, the rest lower; a negative hash is "invalid_name".
     */
    public static String hashToUsername(long l) {
        if (l < 0L) {
            return "invalid_name";
        }
        StringBuilder s = new StringBuilder();
        while (l != 0L) {
            int i = (int) (l % 37L);
            l /= 37L;
            if (i == 0) {
                s.insert(0, " ");
            } else if (i < 27) {
                s.insert(0, (char) (l % 37L == 0L ? i + 65 - 1 : i + 97 - 1));
            } else {
                s.insert(0, (char) (i + 48 - 27));
            }
        }
        return s.toString();
    }

    /** {@code DataConversions.sanitizeUsername} (DataConversions.java:470-474). */
    public static String sanitize(String username) {
        return SANITIZE.matcher(username).replaceAll(" ").trim();
    }

    /** {@link #sanitize}'s pattern, compiled once: {@code String.replaceAll} compiles it on every call. */
    private static final java.util.regex.Pattern SANITIZE = java.util.regex.Pattern.compile("[^=,\\da-zA-Z\\s]|(?<!,)\\s");
}
