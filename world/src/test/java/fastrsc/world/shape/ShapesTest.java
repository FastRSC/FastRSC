package fastrsc.world.shape;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.lang.reflect.Constructor;
import java.lang.reflect.Modifier;
import java.lang.reflect.RecordComponent;
import java.net.URISyntaxException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Function;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/** Each generated shape is its record's: components, types, accessors and canonical constructor, as reflection sees them. */
class ShapesTest {

    private static List<Class<?>> records(String pkg) throws IOException, URISyntaxException, ClassNotFoundException {
        Path dir = Path.of(RecordShape.class.getProtectionDomain().getCodeSource().getLocation().toURI()).resolve(pkg.replace('.', '/'));
        List<Class<?>> out = new ArrayList<>();
        try (Stream<Path> files = Files.list(dir)) {
            for (Path f : files.sorted().toList()) {
                String name = f.getFileName().toString();
                if (name.endsWith(".class")) {
                    Class<?> c = Class.forName(pkg + "." + name.substring(0, name.length() - 6), false, ShapesTest.class.getClassLoader());
                    if (c.isRecord() && !Modifier.isPrivate(c.getModifiers())) {
                        out.add(c);
                    }
                }
            }
        }
        return out;
    }

    private static Object sample(Class<?> type, int i) {
        if (type == int.class) {
            return 100 + i;
        }
        if (type == short.class) {
            return (short) (200 + i);
        }
        if (type == long.class) {
            return 300L + i;
        }
        if (type == boolean.class) {
            return i % 2 == 0;
        }
        if (type == double.class) {
            return 0.5 + i;
        }
        if (type == String.class) {
            return "s" + i;
        }
        if (type == List.class) {
            return List.of();
        }
        if (type == java.util.Map.class) {
            return java.util.Map.of();
        }
        if (type == java.util.Set.class) {
            return java.util.Set.of();
        }
        if (type == java.util.Optional.class) {
            return java.util.Optional.empty();
        }
        return null;
    }

    private static void check(Class<?> c, Function<Class<? extends Record>, RecordShape<?>> shapes) throws ReflectiveOperationException {
        RecordShape<?> shape = shapes.apply(c.asSubclass(Record.class));
        assertEquals(c, shape.type());
        RecordComponent[] components = c.getRecordComponents();
        assertEquals(components.length, shape.components().size(), c.getName());
        Object[] values = new Object[components.length];
        Class<?>[] types = new Class<?>[components.length];
        for (int i = 0; i < components.length; i++) {
            RecordShape.Component s = shape.components().get(i);
            assertEquals(components[i].getName(), s.name());
            assertEquals(components[i].getType(), s.type());
            assertEquals(components[i].getGenericType().getTypeName().replace('$', '.').replace(" ", ""), s.genericType().replace(" ", ""));
            types[i] = components[i].getType();
            values[i] = sample(types[i], i);
        }
        Constructor<?> canonical = c.getDeclaredConstructor(types);
        canonical.setAccessible(true);
        Object expected = canonical.newInstance(values);
        Record made = shape.make(values);
        assertEquals(expected, made, c.getName());
        for (int i = 0; i < components.length; i++) {
            components[i].getAccessor().setAccessible(true);
            assertEquals(components[i].getAccessor().invoke(expected), shape.components().get(i).accessor().apply(made));
        }
    }

    @Test
    void theDefinitionsShapesAreTheirRecords() throws Exception {
        List<Class<?>> records = records("fastrsc.world.defs");
        assertTrue(records.size() > 30, records.toString());
        for (Class<?> c : records) {
            check(c, fastrsc.world.defs.Shapes::of);
        }
    }

    @Test
    void theConfigurationsShapesAreTheirRecords() throws Exception {
        List<Class<?>> records = records("fastrsc.world.config");
        assertTrue(records.size() > 10, records.toString());
        for (Class<?> c : records) {
            check(c, fastrsc.world.config.Shapes::of);
        }
    }
}
