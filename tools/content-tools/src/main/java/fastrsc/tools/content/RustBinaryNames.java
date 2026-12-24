package fastrsc.tools.content;

import com.github.javaparser.ast.CompilationUnit;
import com.github.javaparser.ast.Node;
import com.github.javaparser.ast.body.BodyDeclaration;
import com.github.javaparser.ast.body.EnumConstantDeclaration;
import com.github.javaparser.ast.body.TypeDeclaration;
import com.github.javaparser.ast.expr.Expression;
import com.github.javaparser.ast.expr.LambdaExpr;
import com.github.javaparser.ast.expr.MethodCallExpr;
import com.github.javaparser.ast.expr.ObjectCreationExpr;
import com.github.javaparser.ast.stmt.ExplicitConstructorInvocationStmt;
import com.github.javaparser.ast.stmt.LocalClassDeclarationStmt;
import com.github.javaparser.ast.stmt.LocalRecordDeclarationStmt;
import java.io.IOException;
import java.io.InputStream;
import java.lang.classfile.ClassFile;
import java.lang.classfile.ClassModel;
import java.lang.classfile.MethodModel;
import java.lang.classfile.attribute.InnerClassInfo;
import java.lang.classfile.attribute.InnerClassesAttribute;
import java.lang.classfile.attribute.LineNumberInfo;
import java.lang.classfile.attribute.LineNumberTableAttribute;
import java.lang.classfile.attribute.CodeAttribute;
import java.lang.reflect.AccessFlag;
import java.nio.file.FileSystem;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.stream.Stream;

/**
 * The binary names javac gives the anonymous classes of the translated sources ({@code Outer$Inner$3}): the event
 * store names an event by its class, so the Rust event carries the name its Java class has.
 *
 * <p>javac names an anonymous class as its body is attributed: {@code <the enclosing class's flat name>$<n>}, n
 * counting the anonymous bodies of that class in attribution order, enum-constant bodies and the bodies inside
 * lambdas among them, each body's own anonymous classes numbered under it. Attribution is in source order but for
 * two things: a creation's arguments come before its body, and a lambda that is an argument of a call is attributed
 * after the call's other arguments. {@link #verify} holds the names to the compiled classes.
 */
final class RustBinaryNames {

    /** A class body numbered: its name, the line its creation starts on, and the name of what it extends. */
    record Named(String binary, int line, String base, String file) {}

    private final Map<Node, Named> names = new IdentityHashMap<>();
    private final Map<String, int[]> counters = new HashMap<>();
    private final Map<String, Integer> locals = new HashMap<>();
    private String file;

    RustBinaryNames(Iterable<CompilationUnit> units) {
        for (CompilationUnit cu : units) {
            String pkg = cu.getPackageDeclaration().map(p -> p.getNameAsString() + ".").orElse("");
            file = cu.getStorage().map(s -> s.getFileName()).orElse("?");
            for (TypeDeclaration<?> t : cu.getTypes()) {
                type(t, pkg + t.getNameAsString());
            }
        }
    }

    /** The binary name of an anonymous class's creation or an enum constant with a body. */
    String of(Node body) {
        Named n = names.get(body);
        if (n == null) {
            throw new IllegalStateException("an anonymous class with no binary name at " + body.getBegin().orElse(null));
        }
        return n.binary();
    }

    private void type(TypeDeclaration<?> t, String flat) {
        if (t instanceof com.github.javaparser.ast.body.EnumDeclaration e) {
            for (EnumConstantDeclaration c : e.getEntries()) {
                walk(c, flat);
            }
        }
        for (BodyDeclaration<?> b : t.getMembers()) {
            walk(b, flat);
        }
    }

    private void members(List<BodyDeclaration<?>> members, String flat) {
        for (BodyDeclaration<?> b : members) {
            walk(b, flat);
        }
    }

    private String next(String encl) {
        return encl + "$" + ++counters.computeIfAbsent(encl, k -> new int[1])[0];
    }

    private void walk(Node n, String encl) {
        switch (n) {
            case TypeDeclaration<?> t -> {
                if (t.getParentNode().orElse(null) instanceof LocalClassDeclarationStmt || t.getParentNode().orElse(null) instanceof LocalRecordDeclarationStmt) {
                    String key = encl + "$" + t.getNameAsString();
                    type(t, encl + "$" + locals.merge(key, 1, Integer::sum) + t.getNameAsString());
                } else {
                    type(t, encl + "$" + t.getNameAsString());
                }
            }
            case EnumConstantDeclaration c -> {
                arguments(c.getArguments(), encl);
                if (!c.getClassBody().isEmpty()) {
                    String name = next(encl);
                    names.put(c, new Named(name, c.getBegin().map(p -> p.line).orElse(-1), null, file));
                    members(c.getClassBody(), name);
                }
            }
            case ObjectCreationExpr o -> {
                o.getScope().ifPresent(s -> walk(s, encl));
                arguments(o.getArguments(), encl);
                if (o.getAnonymousClassBody().isPresent()) {
                    String name = next(encl);
                    names.put(o, new Named(name, bodyLine(o), o.getType().getNameAsString(), file));
                    members(o.getAnonymousClassBody().get(), name);
                }
            }
            case MethodCallExpr c -> {
                c.getScope().ifPresent(s -> walk(s, encl));
                arguments(c.getArguments(), encl);
            }
            case ExplicitConstructorInvocationStmt c -> {
                c.getExpression().ifPresent(s -> walk(s, encl));
                arguments(c.getArguments(), encl);
            }
            default -> {
                for (Node child : n.getChildNodes()) {
                    walk(child, encl);
                }
            }
        }
    }

    /** The line of the brace that opens an anonymous class's body, which is where javac places its constructor. */
    private static int bodyLine(ObjectCreationExpr o) {
        int depth = 0;
        for (com.github.javaparser.JavaToken t : o.getTokenRange().orElseThrow()) {
            switch (t.getText()) {
                case "(" -> depth++;
                case ")" -> depth--;
                case "{" -> {
                    if (depth == 0) {
                        return t.getRange().map(r -> r.begin.line).orElse(-1);
                    }
                }
                default -> {
                }
            }
        }
        return -1;
    }

    /** A call's arguments: the lambdas among them after the others. */
    private void arguments(List<Expression> args, String encl) {
        for (Expression a : args) {
            if (!(a instanceof LambdaExpr)) {
                walk(a, encl);
            }
        }
        for (Expression a : args) {
            if (a instanceof LambdaExpr) {
                walk(a, encl);
            }
        }
    }

    /**
     * Holds every name to the compiled classes under {@code roots} (class directories or jars): the class is there,
     * is anonymous, extends or implements what the source names, its constructor is on the creation's line, and an
     * enclosing class has no anonymous class the sources were not seen to have.
     */
    void verify(List<Path> roots) throws IOException {
        List<FileSystem> open = new ArrayList<>();
        List<Path> dirs = new ArrayList<>();
        try {
            for (Path r : roots) {
                if (Files.isDirectory(r)) {
                    dirs.add(r);
                } else {
                    FileSystem fs = FileSystems.newFileSystem(r);
                    open.add(fs);
                    dirs.add(fs.getPath("/"));
                }
            }
            List<String> wrong = new ArrayList<>();
            Map<String, Integer> seen = new TreeMap<>();
            for (Named n : names.values()) {
                String encl = n.binary().substring(0, n.binary().lastIndexOf('$'));
                seen.merge(encl, 1, Integer::sum);
                ClassModel c = read(dirs, n.binary());
                if (c == null) {
                    wrong.add(n.file() + ":" + n.line() + " " + n.binary() + ": no such class");
                    continue;
                }
                if (!anonymous(c)) {
                    wrong.add(n.file() + ":" + n.line() + " " + n.binary() + ": not an anonymous class");
                    continue;
                }
                int line = initLine(c);
                // A constructor javac wrote no position for is on line 1: a double-brace initialiser's.
                if (line != n.line() && line != 1) {
                    wrong.add(n.file() + ":" + n.line() + " " + n.binary() + ": its constructor is on line " + line);
                }
                if (n.base() != null) {
                    List<String> supers = new ArrayList<>();
                    c.superclass().ifPresent(s -> supers.add(s.asInternalName()));
                    c.interfaces().forEach(i -> supers.add(i.asInternalName()));
                    if (supers.stream().noneMatch(s -> s.equals(n.base()) || s.endsWith("/" + n.base()) || s.endsWith("$" + n.base()))) {
                        wrong.add(n.file() + ":" + n.line() + " " + n.binary() + ": extends " + supers + ", not " + n.base());
                    }
                }
            }
            for (Map.Entry<String, Integer> e : seen.entrySet()) {
                int compiled = 0;
                for (int i = 1; ; i++) {
                    ClassModel c = read(dirs, e.getKey() + "$" + i);
                    if (c == null) {
                        break;
                    }
                    if (anonymous(c)) {
                        compiled++;
                    }
                }
                if (compiled != e.getValue()) {
                    wrong.add(e.getKey() + ": " + compiled + " anonymous classes compiled, " + e.getValue() + " named");
                }
            }
            if (!wrong.isEmpty()) {
                throw new IllegalStateException("anonymous classes' binary names differ from javac's:\n  " + String.join("\n  ", wrong));
            }
        } finally {
            for (FileSystem fs : open) {
                fs.close();
            }
        }
    }

    int size() {
        return names.size();
    }

    private static ClassModel read(List<Path> dirs, String binary) throws IOException {
        for (Path d : dirs) {
            Path f = d.resolve(binary.replace('.', '/') + ".class");
            if (Files.exists(f)) {
                try (InputStream in = Files.newInputStream(f)) {
                    return ClassFile.of().parse(in.readAllBytes());
                }
            }
        }
        return null;
    }

    /** An anonymous class's own InnerClasses entry has no inner name; the class javac makes for a switch is synthetic. */
    private static boolean anonymous(ClassModel c) {
        if (c.flags().has(AccessFlag.SYNTHETIC)) {
            return false;
        }
        for (InnerClassesAttribute a : c.findAttributes(java.lang.classfile.Attributes.innerClasses())) {
            for (InnerClassInfo i : a.classes()) {
                if (i.innerClass().asInternalName().equals(c.thisClass().asInternalName())) {
                    return i.innerName().isEmpty();
                }
            }
        }
        return false;
    }

    private static int initLine(ClassModel c) {
        for (MethodModel m : c.methods()) {
            if (m.methodName().equalsString("<init>")) {
                CodeAttribute code = m.findAttribute(java.lang.classfile.Attributes.code()).orElse(null);
                if (code == null) {
                    return -1;
                }
                try (Stream<LineNumberTableAttribute> tables = code.findAttributes(java.lang.classfile.Attributes.lineNumberTable()).stream()) {
                    return tables.flatMap(t -> t.lineNumbers().stream()).mapToInt(LineNumberInfo::lineNumber).min().orElse(-1);
                }
            }
        }
        return -1;
    }
}
