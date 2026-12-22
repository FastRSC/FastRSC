package openrsc.bot.api.store;

/** A typed handle to one value of type {@code T} in the world-wide persistent store, shared by every bot. */
public final class GlobalKey<T> {

    private final String name;
    private final Class<T> type;

    private GlobalKey(String name, Class<T> type) {
        this.name = name;
        this.type = type;
    }

    public static <T> GlobalKey<T> of(String name, Class<T> type) {
        return new GlobalKey<>(name, type);
    }

    public String name() {
        return name;
    }

    public Class<T> type() {
        return type;
    }

    @Override
    public String toString() {
        return "GlobalKey(" + name + ")";
    }
}
