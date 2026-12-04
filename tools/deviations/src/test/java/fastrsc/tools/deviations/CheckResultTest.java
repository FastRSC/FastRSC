package fastrsc.tools.deviations;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.File;
import java.io.IOException;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.lang.classfile.Annotation;
import java.lang.classfile.Attributes;
import java.lang.classfile.ClassFile;
import java.lang.classfile.ClassModel;
import java.lang.classfile.CodeElement;
import java.lang.classfile.CodeModel;
import java.lang.classfile.Instruction;
import java.lang.classfile.MethodModel;
import java.lang.classfile.Opcode;
import java.lang.classfile.attribute.RuntimeInvisibleAnnotationsAttribute;
import java.lang.classfile.attribute.RuntimeVisibleAnnotationsAttribute;
import java.lang.classfile.attribute.SourceFileAttribute;
import java.lang.classfile.constantpool.ClassEntry;
import java.lang.classfile.instruction.InvokeDynamicInstruction;
import java.lang.classfile.instruction.InvokeInstruction;
import java.lang.classfile.instruction.LineNumber;
import java.lang.constant.ConstantDesc;
import java.lang.constant.DirectMethodHandleDesc;
import java.lang.constant.MethodTypeDesc;
import java.net.URISyntaxException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.TreeSet;
import java.util.stream.Stream;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;

/**
 * No call in the compiled main classes of {@code net}, {@code server}, {@code world}, {@code content-api}, {@code content}
 * (the plugins) and {@code backbone} drops the result of a method marked {@code fastrsc.server.CheckResult}, or of an override
 * of one: neither as a statement ({@code POP}, {@code POP2}) nor as a method reference made into an interface that returns
 * nothing. A result dropped on purpose is held in {@code var _}.
 */
class CheckResultTest {

    private static final String CHECK_RESULT = "Lfastrsc/server/CheckResult;";
    private static final String LAMBDA_FACTORY = "Ljava/lang/invoke/LambdaMetafactory;";

    private static Scan main;

    @BeforeAll
    static void read() throws IOException {
        List<Path> roots = new ArrayList<>();
        for (String s : System.getProperty("checkresult.classes").split(File.pathSeparator)) {
            roots.add(Path.of(s));
        }
        main = Scan.of(roots, CHECK_RESULT);
    }

    @Test
    void noCallDropsACheckedResult() {
        assertEquals(List.of(), main.drops(c -> true), "calls that drop a @CheckResult method's result: read it, or hold it in var _ where"
                + " it cannot fail or upstream drops it too (docs/engine-skeleton.md, Checked results)");
    }

    @Test
    void theContainersAndStoresAreMarked() {
        System.out.println("CheckResultTest: " + main.classes.size() + " classes scanned, " + main.marked().size() + " methods marked");
        for (String m : List.of(
                "fastrsc/server/player/Items.equipmentRemove(Lfastrsc/server/model/player/Player;Lfastrsc/server/model/player/Item;IZ)I",
                "fastrsc/server/player/Items.inventoryAdd(Lfastrsc/server/model/player/Player;IIZZ)Z",
                "fastrsc/server/player/Items.carriedRemove(Lfastrsc/server/model/player/Player;IIZZ)Z",
                "fastrsc/server/player/Items.bankAdd(Lfastrsc/server/model/player/Player;IIZ)Z",
                "fastrsc/server/persist/CharacterStore.save(Lfastrsc/server/persist/CharacterRow;)Ljava/util/concurrent/CompletableFuture;",
                "fastrsc/content/api/model/container/CarriedItems.remove(Lfastrsc/content/api/model/container/Item;)J",
                "fastrsc/content/api/model/container/Inventory.add(Lfastrsc/content/api/model/container/Item;)Ljava/lang/Boolean;",
                "fastrsc/content/api/model/container/Bank.add(Lfastrsc/content/api/model/container/Item;)Z",
                "fastrsc/backbone/bus/Endpoint.postWithin(Ljava/sql/Connection;Lfastrsc/backbone/bus/Message;)Z")) {
            assertTrue(main.marked().contains(m), "marked: " + m);
        }
        for (String module : List.of("fastrsc/server/", "fastrsc/world/", "fastrsc/content/api/", "fastrsc/content/plugins/", "fastrsc/backbone/")) {
            assertTrue(main.classes.keySet().stream().anyMatch(c -> c.startsWith(module)), "scanned: " + module);
        }
    }

    // ---- the scanner, and what it must catch ----

    @Retention(RetentionPolicy.CLASS)
    @Target(ElementType.METHOD)
    @interface Checked {}

    /** Each way of dropping a marked result, and the two ways of keeping it. */
    static class Fixture {
        @Checked
        boolean take() {
            return true;
        }

        @Checked
        long count() {
            return 1;
        }

        interface Store {
            @Checked
            int remove();
        }

        static class Sub extends Fixture {
            @Override
            boolean take() {
                return false;
            }
        }

        static void later(Runnable r) {
            r.run();
        }

        void statement() {
            take();
        }

        void wide() {
            count();
        }

        void inALambda() {
            later(() -> take());
        }

        void asAMethodReference() {
            later(this::take);
        }

        void throughAnOverride(Sub s) {
            s.take();
        }

        void throughAnInterface(Store s) {
            s.remove();
        }

        void held() {
            var _ = take();
        }

        boolean read() {
            return take() && count() > 0;
        }
    }

    @Test
    void theScanCatchesEveryWayOfDroppingAResult() throws IOException, URISyntaxException {
        Path own = Path.of(CheckResultTest.class.getProtectionDomain().getCodeSource().getLocation().toURI());
        Scan fixture = Scan.of(List.of(own), "L" + Checked.class.getName().replace('.', '/') + ";");
        List<String> methods = new ArrayList<>();
        for (String d : fixture.drops(c -> c.startsWith("fastrsc/tools/deviations/CheckResultTest$Fixture"))) {
            methods.add(d.substring(d.indexOf(" in ") + 4, d.indexOf(" drops ")));
        }
        methods.sort(null);
        assertEquals(List.of("CheckResultTest$Fixture.asAMethodReference", "CheckResultTest$Fixture.lambda$inALambda$0",
                "CheckResultTest$Fixture.statement", "CheckResultTest$Fixture.throughAnInterface",
                "CheckResultTest$Fixture.throughAnOverride", "CheckResultTest$Fixture.wide"), methods);
    }

    /** The classes under some roots, the methods among them that carry an annotation, and the calls that drop their results. */
    static final class Scan {
        final Map<String, ClassModel> classes = new HashMap<>();
        private final String annotation;
        private final Map<String, Boolean> memo = new HashMap<>();

        private Scan(String annotation) {
            this.annotation = annotation;
        }

        static Scan of(List<Path> roots, String annotation) throws IOException {
            Scan s = new Scan(annotation);
            for (Path root : roots) {
                List<Path> files;
                try (Stream<Path> walk = Files.walk(root)) {
                    files = walk.filter(p -> p.toString().endsWith(".class")).toList();
                }
                for (Path f : files) {
                    ClassModel cm = ClassFile.of().parse(Files.readAllBytes(f));
                    s.classes.put(cm.thisClass().asInternalName(), cm);
                }
            }
            return s;
        }

        /** The marked declarations, as {@code owner.name(descriptor)}. */
        TreeSet<String> marked() {
            TreeSet<String> out = new TreeSet<>();
            for (ClassModel cm : classes.values()) {
                for (MethodModel mm : cm.methods()) {
                    if (carries(mm)) {
                        out.add(cm.thisClass().asInternalName() + "." + mm.methodName().stringValue() + mm.methodType().stringValue());
                    }
                }
            }
            return out;
        }

        private boolean carries(MethodModel mm) {
            List<Annotation> all = new ArrayList<>();
            mm.findAttribute(Attributes.runtimeInvisibleAnnotations()).map(RuntimeInvisibleAnnotationsAttribute::annotations)
                    .ifPresent(all::addAll);
            mm.findAttribute(Attributes.runtimeVisibleAnnotations()).map(RuntimeVisibleAnnotationsAttribute::annotations)
                    .ifPresent(all::addAll);
            return all.stream().anyMatch(a -> a.className().stringValue().equals(annotation));
        }

        /** Whether {@code owner}'s {@code name} and {@code descriptor}, as declared there or in a supertype, is marked. */
        private boolean marked(String owner, String name, String descriptor) {
            String key = owner + "." + name + descriptor;
            Boolean known = memo.get(key);
            if (known != null) {
                return known;
            }
            boolean m = false;
            ClassModel cm = classes.get(owner);
            if (cm != null) {
                for (MethodModel mm : cm.methods()) {
                    if (mm.methodName().equalsString(name) && mm.methodType().equalsString(descriptor) && carries(mm)) {
                        m = true;
                    }
                }
                Optional<ClassEntry> sup = cm.superclass();
                if (!m && sup.isPresent()) {
                    m = marked(sup.get().asInternalName(), name, descriptor);
                }
                for (ClassEntry i : cm.interfaces()) {
                    m = m || marked(i.asInternalName(), name, descriptor);
                }
            }
            memo.put(key, m);
            return m;
        }

        /** Each call in the classes {@code which} names that drops a marked result: where, and what it drops. */
        List<String> drops(java.util.function.Predicate<String> which) {
            List<String> out = new ArrayList<>();
            for (ClassModel cm : classes.values().stream().sorted(java.util.Comparator.comparing(c -> c.thisClass().asInternalName())).toList()) {
                String cls = cm.thisClass().asInternalName();
                if (!which.test(cls)) {
                    continue;
                }
                String file = cm.findAttribute(Attributes.sourceFile()).map(SourceFileAttribute::sourceFile)
                        .map(e -> e.stringValue()).orElse("?");
                String simple = cls.substring(cls.lastIndexOf('/') + 1);
                for (MethodModel mm : cm.methods()) {
                    Optional<CodeModel> code = mm.code();
                    if (code.isEmpty()) {
                        continue;
                    }
                    String where = simple + "." + mm.methodName().stringValue();
                    int line = -1;
                    String pending = null;
                    int pendingLine = -1;
                    for (CodeElement e : code.get()) {
                        if (e instanceof LineNumber ln) {
                            line = ln.line();
                            continue;
                        }
                        if (!(e instanceof Instruction ins)) {
                            continue;
                        }
                        if (pending != null && (ins.opcode() == Opcode.POP || ins.opcode() == Opcode.POP2)) {
                            out.add(file + ":" + pendingLine + " in " + where + " drops " + pending);
                        }
                        pending = null;
                        if (ins instanceof InvokeInstruction inv && marked(inv.owner().asInternalName(), inv.name().stringValue(),
                                inv.type().stringValue())) {
                            pending = inv.owner().asInternalName() + "." + inv.name().stringValue();
                            pendingLine = line;
                        } else if (ins instanceof InvokeDynamicInstruction indy) {
                            String dropped = adapted(indy);
                            if (dropped != null) {
                                out.add(file + ":" + line + " in " + where + " drops " + dropped);
                            }
                        }
                    }
                }
            }
            return out;
        }

        /** The marked method a lambda factory's method reference makes into an interface returning nothing, or null. */
        private String adapted(InvokeDynamicInstruction indy) {
            if (!indy.bootstrapMethod().owner().descriptorString().equals(LAMBDA_FACTORY)) {
                return null;
            }
            List<ConstantDesc> args = indy.bootstrapArgs();
            if (args.size() < 3 || !(args.get(1) instanceof DirectMethodHandleDesc impl) || !(args.get(2) instanceof MethodTypeDesc made)) {
                return null;
            }
            String owner = impl.owner().descriptorString();
            owner = owner.substring(1, owner.length() - 1);
            String descriptor = impl.lookupDescriptor();
            boolean returns = !descriptor.endsWith(")V");
            if (!returns || !made.returnType().descriptorString().equals("V") || !marked(owner, impl.methodName(), descriptor)) {
                return null;
            }
            return owner + "." + impl.methodName();
        }
    }
}
