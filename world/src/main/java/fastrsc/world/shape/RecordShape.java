package fastrsc.world.shape;

import java.util.List;
import java.util.function.Function;
import java.util.function.Supplier;

/**
 * A record's components and canonical constructor, generated ({@link Shaped}) so that what reads or builds records by
 * their components needs no reflection.
 *
 * @param <T> the record
 */
public final class RecordShape<T extends Record> {

    /**
     * One component, in declaration order.
     *
     * @param type its erased type, a primitive's own class
     * @param genericType its declared type, as the source names it
     * @param element for a {@code List} of records, the shape of its elements; null for any other type
     */
    public record Component(String name, Class<?> type, String genericType, Supplier<RecordShape<?>> element,
            Function<Record, Object> accessor) {}

    private final Class<T> type;
    private final List<Component> components;
    private final Function<Object[], T> constructor;

    public RecordShape(Class<T> type, List<Component> components, Function<Object[], T> constructor) {
        this.type = type;
        this.components = components;
        this.constructor = constructor;
    }

    public Class<T> type() {
        return type;
    }

    public List<Component> components() {
        return components;
    }

    /** The canonical constructor's record of {@code values}, one per component in order, primitives boxed. */
    public T make(Object[] values) {
        if (values.length != components.size()) {
            throw new IllegalArgumentException(type.getName() + " has " + components.size() + " components, not " + values.length);
        }
        return constructor.apply(values);
    }
}
