package fastrsc.world.defs;

import fastrsc.world.shape.RecordShape;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import java.util.zip.GZIPInputStream;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.parsers.ParserConfigurationException;
import org.w3c.dom.Element;
import org.w3c.dom.Node;
import org.xml.sax.SAXException;

/**
 * Upstream's definition XML as XStream reads it ({@code util/PersistenceManager.java}, XStream 1.4.18):
 * an element per field, named after the field.
 * <ul>
 *   <li>XStream builds objects without running a constructor, so a field the XML leaves out is zero,
 *       false or null, never its initialiser. Records read here get the same.</li>
 *   <li>An element naming no field is a {@code ConversionException}, which upstream does not catch
 *       ({@code PersistenceManager.java:47} catches {@code IOException} only), so the boot fails.</li>
 *   <li>An int is {@code Long.decode} of the text (hex and octal allowed), accepted up to
 *       {@code 0xFFFFFFFF} and wrapped; a boolean is true only for {@code true} in any case.</li>
 *   <li>Maps are {@code HashMap}s: a key given twice keeps its last value.</li>
 * </ul>
 */
final class DefsXml {

    private DefsXml() {}

    /**
     * The root element of {@code defs/<name>} under {@code configDir}, or of its {@code .gz} when the
     * plain file does not exist ({@code PersistenceManager.java:32-44}).
     */
    static Element root(Path configDir, String name) throws IOException {
        Path file = configDir.resolve(name);
        boolean gzipped = false;
        if (!Files.exists(file)) {
            file = configDir.resolve(name + ".gz");
            gzipped = true;
        }
        try (InputStream raw = Files.newInputStream(file); InputStream in = gzipped ? new GZIPInputStream(raw) : raw) {
            DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
            f.setFeature("http://apache.org/xml/features/nonvalidating/load-external-dtd", false);
            f.setExpandEntityReferences(false);
            return f.newDocumentBuilder().parse(in).getDocumentElement();
        } catch (ParserConfigurationException | SAXException e) {
            throw new IOException("unreadable " + file, e);
        }
    }

    static List<Element> children(Element e) {
        List<Element> out = new ArrayList<>();
        for (Node n = e.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (n instanceof Element c) {
                out.add(c);
            }
        }
        return out;
    }

    /** An {@code <X-array>} of {@code type}. */
    static <T extends Record> List<T> array(Element root, Class<T> type) {
        List<T> out = new ArrayList<>();
        for (Element c : children(root)) {
            out.add(object(c, type));
        }
        return out;
    }

    /**
     * A {@code <map>} of {@code <entry>} pairs: a key and a value element. Returned in the iteration
     * order of the {@code HashMap} XStream fills, so any walk over it is upstream's.
     */
    static <K, V> Map<K, V> map(Element root, Function<Element, K> key, Function<Element, V> value) {
        Map<K, V> hashed = new HashMap<>();
        for (Element entry : children(root)) {
            List<Element> kv = children(entry);
            hashed.put(key.apply(kv.get(0)), value.apply(kv.get(1)));
        }
        return new LinkedHashMap<>(hashed);
    }

    static int intValue(Element e) {
        return parseInt(e.getTextContent());
    }

    static List<Integer> intArray(Element e) {
        List<Integer> out = new ArrayList<>();
        for (Element c : children(e)) {
            out.add(intValue(c));
        }
        return out;
    }

    /** XStream's {@code IntConverter}. */
    static int parseInt(String s) {
        long value = Long.decode(s);
        if (value < Integer.MIN_VALUE || value > 0xFFFFFFFFL) {
            throw new NumberFormatException("For input string: \"" + s + '"');
        }
        return (int) value;
    }

    /** XStream's {@code ShortConverter}: decoded as an int, accepted up to {@code 0xFFFF} and wrapped. */
    static short parseShort(String s) {
        int value = Integer.decode(s);
        if (value < Short.MIN_VALUE || value > 0xFFFF) {
            throw new NumberFormatException("For input string: \"" + s + '"');
        }
        return (short) value;
    }

    /** A record read field by field, with every component the XML leaves out at its zero value. */
    static <T extends Record> T object(Element e, Class<T> type) {
        return object(e, Shapes.of(type));
    }

    private static <T extends Record> T object(Element e, RecordShape<T> shape) {
        List<RecordShape.Component> components = shape.components();
        Object[] values = new Object[components.size()];
        for (int i = 0; i < values.length; i++) {
            values[i] = zero(components.get(i).type());
        }
        for (Element field : children(e)) {
            int i = indexOf(components, field.getTagName());
            if (i < 0) {
                throw new IllegalArgumentException("No such field " + shape.type().getSimpleName() + "." + field.getTagName());
            }
            values[i] = value(field, components.get(i));
        }
        return shape.make(values);
    }

    private static int indexOf(List<RecordShape.Component> components, String name) {
        for (int i = 0; i < components.size(); i++) {
            if (components.get(i).name().equals(name)) {
                return i;
            }
        }
        return -1;
    }

    private static Object zero(Class<?> type) {
        if (type == int.class) {
            return 0;
        }
        if (type == short.class) {
            return (short) 0;
        }
        if (type == long.class) {
            return 0L;
        }
        if (type == boolean.class) {
            return false;
        }
        if (type == double.class) {
            return 0.0;
        }
        return null;
    }

    private static Object value(Element e, RecordShape.Component component) {
        Class<?> type = component.type();
        if (type == int.class) {
            return intValue(e);
        }
        if (type == short.class) {
            return parseShort(e.getTextContent());
        }
        if (type == long.class) {
            return Long.decode(e.getTextContent());
        }
        if (type == boolean.class) {
            return "true".equalsIgnoreCase(e.getTextContent());
        }
        if (type == double.class) {
            return Double.valueOf(e.getTextContent());
        }
        if (type == String.class) {
            return e.getTextContent();
        }
        if (component.element() != null) {
            List<Object> out = new ArrayList<>();
            for (Element item : children(e)) {
                out.add(object(item, component.element().get()));
            }
            return List.copyOf(out);
        }
        throw new IllegalArgumentException("no XML conversion to " + component.genericType());
    }
}
