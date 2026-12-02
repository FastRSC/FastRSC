package fastrsc.server.digest;

/**
 * Where an entity's fields go: {@link Canon} for its hash, or {@link DumpJson} for the dump. A
 * {@link #list} is followed by exactly {@code count} elements, then {@link #close}; an element of
 * several fields is wrapped in {@link #item} and {@link #close}. A list element of one field has a
 * null name. Field names only label the dump.
 */
public interface Fields {

    void num(String name, long v);

    void bool(String name, boolean v);

    void str(String name, String v);

    void optStr(String name, String v);

    void list(String name, int count);

    void item();

    void close();
}
