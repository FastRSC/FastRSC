package fastrsc.content;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.lang.reflect.Modifier;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/**
 * The build's plugin maker makes exactly the plugin classes reflection's {@code getDeclaredConstructor().newInstance()}
 * makes from another package, each its own class: top-level, public and concrete, with a public no-argument constructor.
 */
class PortedPluginsTest {

    private static boolean reflectionMakes(Class<?> c) {
        int m = c.getModifiers();
        if (!Modifier.isPublic(m) || Modifier.isAbstract(m) || c.isInterface() || c.isEnum() || c.isRecord()
                || c.getEnclosingClass() != null) {
            return false;
        }
        try {
            return Modifier.isPublic(c.getDeclaredConstructor().getModifiers());
        } catch (NoSuchMethodException e) {
            return false;
        }
    }

    @Test
    void the_maker_makes_every_class_reflection_makes_and_no_other() throws Exception {
        Path plugins = Path.of(System.getProperty("content.plugins"));
        Path root = plugins.getParent().getParent().getParent();
        List<String> names;
        try (Stream<Path> all = Files.walk(plugins)) {
            names = all.filter(p -> p.toString().endsWith(".java") && !p.getFileName().toString().equals("package-info.java"))
                    .map(p -> root.relativize(p).toString().replace('\\', '/').replaceAll("\\.java$", "").replace('/', '.'))
                    .sorted().toList();
        }
        assertTrue(names.size() > 400, "the plugin sources: " + names.size());
        PortedPlugins maker = new PortedPlugins();
        int made = 0;
        for (String name : names) {
            Class<?> c = Class.forName(name, false, PortedPluginsTest.class.getClassLoader());
            Object o = maker.make(name);
            if (reflectionMakes(c)) {
                assertEquals(c, o == null ? null : o.getClass(), name);
                made++;
            } else {
                assertNull(o, name + " is made, which reflection cannot make");
            }
        }
        assertNull(maker.make("fastrsc.content.plugins.NoSuchPlugin"));
        System.out.println("the maker makes " + made + " of " + names.size() + " plugin classes");
    }
}
