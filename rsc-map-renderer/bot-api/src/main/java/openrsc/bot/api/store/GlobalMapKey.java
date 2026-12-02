package openrsc.bot.api.store;

/**
 * A typed handle to one map in the world-wide persistent store, shared by every bot: entries of
 * {@code K} to values of {@code V}, addressed by {@link #name()} as a {@link BotKey} is.
 */
public final class GlobalMapKey<K, V> {

    private final String name;
    private final Class<K> keyType;
    private final Class<V> valueType;

    private GlobalMapKey(String name, Class<K> keyType, Class<V> valueType) {
        this.name = name;
        this.keyType = keyType;
        this.valueType = valueType;
    }

    public static <K, V> GlobalMapKey<K, V> of(String name, Class<K> keyType, Class<V> valueType) {
        return new GlobalMapKey<>(name, keyType, valueType);
    }

    public String name() {
        return name;
    }

    public Class<K> keyType() {
        return keyType;
    }

    public Class<V> valueType() {
        return valueType;
    }

    @Override
    public String toString() {
        return "GlobalMapKey(" + name + ")";
    }
}
