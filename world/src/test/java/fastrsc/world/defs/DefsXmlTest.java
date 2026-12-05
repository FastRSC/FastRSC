package fastrsc.world.defs;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.w3c.dom.Element;

class DefsXmlTest {

    @TempDir
    Path dir;

    private Element xml(String text) throws IOException {
        Files.writeString(dir.resolve("d.xml"), text);
        return DefsXml.root(dir, "d.xml");
    }

    @Test
    void fieldsTheXmlLeavesOutAreZeroNotTheirInitialisers() throws IOException {
        List<SceneryDef> defs = DefsXml.array(xml("<GameObjectDef-array><GameObjectDef><name>Tree</name>"
                + "<description></description><!-- c --><width>0x2</width></GameObjectDef></GameObjectDef-array>"), SceneryDef.class);
        SceneryDef d = defs.get(0);
        assertEquals("Tree", d.name());
        assertEquals("", d.description());
        assertNull(d.command1());
        assertEquals(2, d.width(), "XStream decodes ints with Long.decode");
        assertEquals(0, d.height());
    }

    @Test
    void anUnknownFieldFailsTheLoad() {
        assertThrows(IllegalArgumentException.class, () -> DefsXml.array(
                xml("<TileDef-array><TileDef><color>1</color></TileDef></TileDef-array>"), TileDef.class));
    }

    @Test
    void intsWrapUpTo32Bits() {
        assertEquals(-1, DefsXml.parseInt("0xFFFFFFFF"));
        assertEquals(-1, DefsXml.parseInt("4294967295"));
        assertThrows(NumberFormatException.class, () -> DefsXml.parseInt("4294967296"));
        assertThrows(NumberFormatException.class, () -> DefsXml.parseInt(" 1"));
        assertEquals((short) -1, DefsXml.parseShort("65535"));
    }

    @Test
    void aRepeatedMapKeyKeepsItsLastValue() throws IOException {
        Map<Integer, Integer> m = DefsXml.map(xml("<map><entry><int>5</int><int>1</int></entry>"
                + "<entry><int>5</int><int>2</int></entry></map>"), DefsXml::intValue, DefsXml::intValue);
        assertEquals(Map.of(5, 2), m);
    }

    @Test
    void interpolationIsUpstreams() {
        assertEquals(Math.min(Math.max((int) (Math.floor(16.0 * 98 / 98) + Math.floor(96.0 * 0 / 98) + 1) / 256D, 0), 1),
                DefinitionLoader.interp(16, 96, 1));
        assertEquals(1.0, DefinitionLoader.interp(1000, 1000, 50), "clamped to 1");
    }
}
