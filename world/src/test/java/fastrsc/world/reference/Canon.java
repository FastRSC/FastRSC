package fastrsc.world.reference;

import fastrsc.world.defs.RateTable;
import java.lang.reflect.Array;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.lang.reflect.RecordComponent;
import java.util.ArrayList;
import java.util.Collection;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

/**
 * Object graphs of either server in one canonical form, so they compare field by field: an object is a
 * sorted map of field name to value (a record's components, or every instance field of a reference
 * class and its superclasses), an array or list a list, a map a map in iteration order, a set a set.
 * An integral number becomes a long and a floating one a double, so a reference {@code short} meets a
 * fastrsc {@code int}; strings and booleans stand for themselves.
 */
final class Canon {

    private Canon() {}

    static Object of(Object o) {
        if (o instanceof Byte || o instanceof Short || o instanceof Integer || o instanceof Long) {
            return ((Number) o).longValue();
        }
        if (o instanceof Float || o instanceof Double) {
            return ((Number) o).doubleValue();
        }
        if (o == null || o instanceof String || o instanceof Boolean || o instanceof Character) {
            return o;
        }
        if (o instanceof Enum<?> e) {
            return e.name();
        }
        if (o instanceof RateTable t) {
            return of(t.toArray());
        }
        if (o.getClass().isArray()) {
            List<Object> out = new ArrayList<>();
            for (int i = 0; i < Array.getLength(o); i++) {
                out.add(of(Array.get(o, i)));
            }
            return out;
        }
        if (o instanceof Set<?> s) {
            Set<Object> out = new java.util.HashSet<>();
            for (Object v : s) {
                out.add(of(v));
            }
            return out;
        }
        if (o instanceof Collection<?> c) {
            List<Object> out = new ArrayList<>();
            for (Object v : c) {
                out.add(of(v));
            }
            return out;
        }
        if (o instanceof Map<?, ?> m) {
            Map<Object, Object> out = new LinkedHashMap<>();
            for (Map.Entry<?, ?> e : m.entrySet()) {
                out.put(of(e.getKey()), of(e.getValue()));
            }
            return out;
        }
        Map<String, Object> fields = new TreeMap<>();
        if (o instanceof Record r) {
            for (RecordComponent c : r.getClass().getRecordComponents()) {
                try {
                    fields.put(c.getName(), of(c.getAccessor().invoke(r)));
                } catch (ReflectiveOperationException e) {
                    throw new IllegalStateException(e);
                }
            }
            return fields;
        }
        for (Class<?> c = o.getClass(); c != null && c != Object.class; c = c.getSuperclass()) {
            for (Field f : c.getDeclaredFields()) {
                if (Modifier.isStatic(f.getModifiers()) || f.isSynthetic()) {
                    continue;
                }
                f.setAccessible(true);
                try {
                    fields.putIfAbsent(f.getName(), of(f.get(o)));
                } catch (IllegalAccessException e) {
                    throw new IllegalStateException(e);
                }
            }
        }
        return fields;
    }
}
