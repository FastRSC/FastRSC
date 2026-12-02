package fastrsc.world.config;

/** {@code database/DatabaseType.java}: the store a world's characters live in. */
public enum DatabaseType {
    MYSQL,
    SQLITE;

    /**
     * {@code DatabaseType.resolveType}: the name in any case, else a type number, else SQLite. A number
     * other than 0 or 1 is MySQL ({@code DatabaseType.java:22-24}), and a missing key is SQLite.
     */
    public static DatabaseType resolve(String type) {
        try {
            // Upstream upper-cases in the default locale.
            return valueOf(type.toUpperCase());
        } catch (RuntimeException e) {
            try {
                return Integer.parseInt(type) == 1 ? SQLITE : MYSQL;
            } catch (RuntimeException ex) {
                return SQLITE;
            }
        }
    }
}
