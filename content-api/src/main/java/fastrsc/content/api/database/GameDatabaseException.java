package fastrsc.content.api.database;

/** Upstream's {@code GameDatabaseException} (database/GameDatabaseException.java:3-7). */
public class GameDatabaseException extends RuntimeException {

    public GameDatabaseException(Class<?> type, String reason) {
        super(type.getSimpleName() + ": " + reason);
    }
}
