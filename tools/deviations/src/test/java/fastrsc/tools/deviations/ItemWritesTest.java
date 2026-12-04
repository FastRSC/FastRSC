package fastrsc.tools.deviations;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.File;
import java.io.IOException;
import java.lang.classfile.ClassFile;
import java.lang.classfile.ClassModel;
import java.lang.classfile.CodeElement;
import java.lang.classfile.MethodModel;
import java.lang.classfile.Opcode;
import java.lang.classfile.instruction.FieldInstruction;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.TreeSet;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/**
 * No compiled main class of {@code net}, {@code server}, {@code world}, {@code content-api}, {@code content} or
 * {@code backbone} but {@code Item} itself writes a field of a player's {@code Item}: its id, amount, noted and wielded
 * change through its setters, which count the change in the {@code ItemList} holding it, so that a list whose count is
 * unchanged holds the same items as it did.
 */
class ItemWritesTest {

    private static final String ITEM = "fastrsc/server/model/player/Item";
    private static final java.util.Set<String> FIELDS = java.util.Set.of("id", "amount", "noted", "wielded");

    @Test
    void onlyItemsSettersWriteItsFields() throws IOException {
        TreeSet<String> writes = new TreeSet<>();
        int[] classes = {0};
        boolean[] itemSeen = {false};
        for (String s : System.getProperty("checkresult.classes").split(File.pathSeparator)) {
            Path root = Path.of(s);
            if (!Files.isDirectory(root)) {
                continue;
            }
            List<Path> files = new ArrayList<>();
            try (Stream<Path> walk = Files.walk(root)) {
                walk.filter(f -> f.toString().endsWith(".class")).forEach(files::add);
            }
            for (Path f : files) {
                ClassModel c = ClassFile.of().parse(Files.readAllBytes(f));
                classes[0]++;
                String name = c.thisClass().asInternalName();
                for (MethodModel m : c.methods()) {
                    m.code().ifPresent(code -> {
                        for (CodeElement e : code) {
                            if (e instanceof FieldInstruction fi && fi.opcode() == Opcode.PUTFIELD
                                    && fi.owner().asInternalName().equals(ITEM) && FIELDS.contains(fi.name().stringValue())) {
                                if (name.equals(ITEM)) {
                                    itemSeen[0] = true;
                                } else {
                                    writes.add(name + "." + m.methodName().stringValue() + " writes " + fi.name().stringValue());
                                }
                            }
                        }
                    });
                }
            }
        }
        assertTrue(itemSeen[0] && classes[0] > 1_000, "the scan read the engine's classes: " + classes[0]);
        assertEquals(List.of(), List.copyOf(writes), "writes of an Item's fields outside its setters: call the setter");
    }
}
