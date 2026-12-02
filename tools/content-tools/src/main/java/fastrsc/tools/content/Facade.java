package fastrsc.tools.content;

import com.github.javaparser.JavaParser;
import com.github.javaparser.ParserConfiguration;
import com.github.javaparser.ast.CompilationUnit;
import com.github.javaparser.ast.ImportDeclaration;
import com.github.javaparser.ast.Modifier;
import com.github.javaparser.ast.Node;
import com.github.javaparser.ast.NodeList;
import com.github.javaparser.ast.body.BodyDeclaration;
import com.github.javaparser.ast.body.CallableDeclaration;
import com.github.javaparser.ast.body.ClassOrInterfaceDeclaration;
import com.github.javaparser.ast.body.ConstructorDeclaration;
import com.github.javaparser.ast.body.EnumConstantDeclaration;
import com.github.javaparser.ast.body.EnumDeclaration;
import com.github.javaparser.ast.body.FieldDeclaration;
import com.github.javaparser.ast.body.InitializerDeclaration;
import com.github.javaparser.ast.body.MethodDeclaration;
import com.github.javaparser.ast.body.Parameter;
import com.github.javaparser.ast.body.TypeDeclaration;
import com.github.javaparser.ast.body.VariableDeclarator;
import com.github.javaparser.ast.expr.BinaryExpr;
import com.github.javaparser.ast.expr.Expression;
import com.github.javaparser.ast.expr.FieldAccessExpr;
import com.github.javaparser.ast.expr.LiteralExpr;
import com.github.javaparser.ast.expr.MethodCallExpr;
import com.github.javaparser.ast.expr.MethodReferenceExpr;
import com.github.javaparser.ast.expr.NameExpr;
import com.github.javaparser.ast.expr.ObjectCreationExpr;
import com.github.javaparser.ast.expr.UnaryExpr;
import com.github.javaparser.ast.type.ArrayType;
import com.github.javaparser.ast.type.ClassOrInterfaceType;
import com.github.javaparser.ast.type.ReferenceType;
import com.github.javaparser.ast.type.Type;
import com.github.javaparser.ast.type.TypeParameter;
import com.github.javaparser.ast.type.WildcardType;
import com.github.javaparser.resolution.declarations.ResolvedConstructorDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedMethodDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedReferenceTypeDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedTypeDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedValueDeclaration;
import com.github.javaparser.resolution.model.SymbolReference;
import com.github.javaparser.resolution.types.ResolvedReferenceType;
import com.github.javaparser.resolution.types.ResolvedType;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Deque;
import java.util.HashMap;
import java.util.HashSet;
import java.util.IdentityHashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;

/**
 * The content API's surface for a set of ported plugin files: every core type and member their code
 * reaches, under upstream's names and signatures, so the codemod's output compiles against it.
 *
 * <p>What it needs is read from the reference's own sources with symbols resolved: every type named,
 * method called or referenced, constructor used, field read, and core method a plugin class overrides,
 * in the ported files and in the core files taken over whole. Then the closure: the types every needed
 * signature names and every needed type's supertypes, and each needed concrete type's implementation of
 * a needed abstract method.
 *
 * <p>Where it goes:
 * <ul>
 *   <li><b>Whole</b>, by the codemod, into the generated source root: enums, the trigger interfaces,
 *       and core files listed as data. Their code is scanned like plugin code.</li>
 *   <li><b>Stubs</b>, into the hand-written source root: a member the facade does not declare yet is
 *       added with upstream's signature (the script first where {@link Codemod#takesScript} says so) and
 *       a body that throws "not built". A new type gets upstream's header. Nothing already there is
 *       changed: a hand-ported body is never touched, so the tool re-runs as slices grow.</li>
 * </ul>
 * A field keeps a constant initializer. One upstream gives any other value, by its initializer or a
 * static block, is not written: the run fails naming it, since a default would read as a value upstream
 * never has. It is ported by hand.
 */
final class Facade {

    /** Core files taken over whole besides enums and triggers: data with no logic. */
    static final Set<String> WHOLE = Set.of();

    /**
     * Members a facade type inherits from an engine supertype, which its own declarations do not show: the
     * facade's {@code GameTickEvent} is the engine's {@code GameEvent}, whose {@code running} is upstream's
     * (GameTickEvent.java:19).
     */
    private static final Map<String, Set<String>> INHERITED = Map.of("GameTickEvent", Set.of("field running"));

    private final Sources sources;
    private final Codemod codemod;
    private final Path apiRoot;
    private final Path generatedRoot;
    private final Path contentRoot;

    private final Set<TypeDeclaration<?>> types = identitySet();
    private final Set<BodyDeclaration<?>> members = identitySet();
    /** Variables of a needed field declaration, by declaration. */
    private final Map<FieldDeclaration, Set<String>> fieldVars = new IdentityHashMap<>();
    private final Set<TypeDeclaration<?>> defaultConstructors = identitySet();
    private final Set<CompilationUnit> whole = identitySet();
    private final Set<CompilationUnit> plugins = identitySet();
    /** The files of {@link #whole} and {@link #plugins}: a file reached through two parses counts once. */
    private final Set<Path> files = new HashSet<>();
    private final Set<Node> scanned = identitySet();
    private final Deque<Node> todo = new ArrayDeque<>();
    private final Map<String, List<String>> report = new TreeMap<>();
    /** Fields upstream gives a value the tool cannot write, left for a hand port; the run fails while any is. */
    private final Set<String> fieldsRefused = new TreeSet<>();

    Facade(Sources sources, Codemod codemod, Path contentRoot, Path apiRoot, Path generatedRoot) {
        this.sources = sources;
        this.codemod = codemod;
        this.contentRoot = contentRoot;
        this.apiRoot = apiRoot;
        this.generatedRoot = generatedRoot;
    }

    private static <T> Set<T> identitySet() {
        return Collections.newSetFromMap(new IdentityHashMap<>());
    }

    private void note(String where, String line) {
        report.computeIfAbsent(where, k -> new ArrayList<>()).add(line);
    }

    // ---- collecting

    /** A plugin file to port, and everything it reaches. */
    void plugin(String rel) {
        CompilationUnit cu = sources.pluginUnits.get(rel);
        if (cu == null) {
            throw new IllegalArgumentException("no plugin file " + rel);
        }
        plugin(cu);
    }

    private void plugin(CompilationUnit cu) {
        if (files.add(path(cu)) && plugins.add(cu)) {
            todo.add(cu);
        }
    }

    private static Path path(CompilationUnit cu) {
        return cu.getStorage().orElseThrow().getPath().toAbsolutePath().normalize();
    }

    /** Runs the collection to its fixed point. */
    void collect() {
        while (true) {
            while (!todo.isEmpty()) {
                Node n = todo.removeFirst();
                if (scanned.add(n)) {
                    scan(n);
                }
            }
            int before = types.size() + members.size() + whole.size() + plugins.size();
            closure();
            if (todo.isEmpty() && types.size() + members.size() + whole.size() + plugins.size() == before) {
                return;
            }
        }
    }

    private void scan(Node root) {
        root.walk(n -> {
            try {
                if (n instanceof ClassOrInterfaceType t) {
                    typeRef(t);
                } else if (n instanceof MethodCallExpr c) {
                    method(c.resolve());
                } else if (n instanceof MethodReferenceExpr r) {
                    method(r.resolve());
                } else if (n instanceof ObjectCreationExpr o) {
                    creation(o);
                } else if (n instanceof FieldAccessExpr f) {
                    value(f.resolve());
                } else if (n instanceof NameExpr e) {
                    value(e.resolve());
                } else if (n instanceof ImportDeclaration i) {
                    importRef(i);
                } else if (n instanceof ClassOrInterfaceDeclaration c) {
                    declaration(c);
                } else if (n instanceof EnumDeclaration e) {
                    overrides(e, e.getMethods());
                }
            } catch (RuntimeException | StackOverflowError e) {
                // Unresolved: a name that is a type or a package, or what the solver cannot follow.
            }
        });
    }

    private void typeRef(ClassOrInterfaceType t) {
        ResolvedType r = t.resolve();
        if (r.isReferenceType()) {
            r.asReferenceType().getTypeDeclaration().ifPresent(this::type);
        }
    }

    private void importRef(ImportDeclaration i) {
        String name = i.getNameAsString();
        if (!i.isStatic() && i.isAsterisk()) {
            return;
        }
        if (i.isStatic() && !i.isAsterisk()) {
            name = name.substring(0, name.lastIndexOf('.'));
        }
        SymbolReference<ResolvedReferenceTypeDeclaration> ref = sources.types.tryToSolveType(name);
        if (ref.isSolved()) {
            type(ref.getCorrespondingDeclaration());
        }
    }

    /** A type the code names: a core one is needed; a plugin one's file is ported too. */
    private void type(ResolvedReferenceTypeDeclaration d) {
        Optional<TypeDeclaration<?>> ast = typeAst(d);
        if (ast.isEmpty()) {
            return;
        }
        TypeDeclaration<?> t = ast.get();
        CompilationUnit cu = t.findCompilationUnit().orElseThrow();
        if (Sources.inPluginTree(d.getQualifiedName()) || sources.pluginTypes.contains(d.getQualifiedName())) {
            plugin(cu);
            return;
        }
        if (!sources.isCore(d.getQualifiedName())) {
            return;
        }
        needType(t);
    }

    private void needType(TypeDeclaration<?> t) {
        if (!types.add(t)) {
            return;
        }
        t.getParentNode().ifPresent(p -> {
            if (p instanceof TypeDeclaration<?> outer) {
                needType(outer);
            }
        });
        CompilationUnit cu = t.findCompilationUnit().orElseThrow();
        if (isWhole(cu)) {
            if (files.add(path(cu)) && whole.add(cu)) {
                todo.add(cu);
            }
        } else if (t instanceof EnumDeclaration) {
            // A nested enum is copied whole into its class's stub.
            todo.add(t);
        }
        header(t);
    }

    /** The supertypes a type's header names: core ones needed, others kept as written. */
    private void header(TypeDeclaration<?> t) {
        List<ClassOrInterfaceType> supers = new ArrayList<>();
        if (t instanceof ClassOrInterfaceDeclaration c) {
            supers.addAll(c.getExtendedTypes());
            supers.addAll(c.getImplementedTypes());
            for (TypeParameter p : c.getTypeParameters()) {
                supers.addAll(p.getTypeBound());
            }
        } else if (t instanceof EnumDeclaration e) {
            supers.addAll(e.getImplementedTypes());
        }
        for (ClassOrInterfaceType s : supers) {
            for (ClassOrInterfaceType inner : s.findAll(ClassOrInterfaceType.class)) {
                try {
                    typeRef(inner);
                } catch (RuntimeException e) {
                    note(name(t), "supertype " + inner + " does not resolve");
                }
            }
        }
    }

    private boolean isWhole(CompilationUnit cu) {
        String rel = coreRel(cu);
        if (rel == null) {
            return false;
        }
        if (Files.exists(apiRoot.resolve(renamedPath(cu)))) {
            return false;
        }
        TypeDeclaration<?> top = cu.getPrimaryType().orElse(null);
        if (top == null) {
            return false;
        }
        String q = top.getFullyQualifiedName().orElse("");
        return top instanceof EnumDeclaration || q.startsWith(CallGraph.TRIGGERS) || WHOLE.contains(rel);
    }

    private String coreRel(CompilationUnit cu) {
        Path p = cu.getStorage().map(CompilationUnit.Storage::getPath).orElse(null);
        if (p == null || !p.startsWith(sources.core)) {
            return null;
        }
        return sources.core.relativize(p).toString();
    }

    private String pluginRel(CompilationUnit cu) {
        Path p = cu.getStorage().map(CompilationUnit.Storage::getPath).orElse(null);
        if (p == null || !p.startsWith(sources.plugins)) {
            return null;
        }
        return sources.plugins.relativize(p).toString();
    }

    private static Path renamedPath(CompilationUnit cu) {
        String pkg = Codemod.rename(cu.getPackageDeclaration().map(p -> p.getNameAsString()).orElse(""));
        return Path.of(pkg.replace('.', '/')).resolve(cu.getStorage().orElseThrow().getFileName());
    }

    private void method(ResolvedMethodDeclaration m) {
        ResolvedReferenceTypeDeclaration owner = m.declaringType();
        type(owner);
        if (!sources.isCore(owner.getQualifiedName())) {
            return;
        }
        Optional<MethodDeclaration> ast = ast(m, MethodDeclaration.class);
        if (ast.isEmpty()) {
            if (!owner.isEnum()) {
                note(owner.getQualifiedName(), "method " + m.getSignature() + " has no source");
            }
            return;
        }
        need(ast.get());
    }

    private void creation(ObjectCreationExpr o) {
        ResolvedConstructorDeclaration c = o.resolve();
        ResolvedReferenceTypeDeclaration owner = c.declaringType();
        type(owner);
        if (sources.isCore(owner.getQualifiedName())) {
            Optional<ConstructorDeclaration> ast = ast(c, ConstructorDeclaration.class);
            if (ast.isPresent()) {
                need(ast.get());
            } else {
                typeAst(owner).ifPresent(defaultConstructors::add);
            }
        }
        o.getAnonymousClassBody().ifPresent(body -> {
            List<MethodDeclaration> methods = new ArrayList<>();
            for (BodyDeclaration<?> b : body) {
                if (b instanceof MethodDeclaration m) {
                    methods.add(m);
                }
            }
            List<ResolvedReferenceType> ancestors = new ArrayList<>();
            try {
                ResolvedReferenceType self = o.getType().resolve().asReferenceType();
                ancestors.add(self);
                ancestors.addAll(self.getAllAncestors());
            } catch (RuntimeException e) {
                note(where(o), "anonymous " + o.getType() + " does not resolve");
            }
            overridden(methods, ancestors);
        });
    }

    private void value(ResolvedValueDeclaration v) {
        if (v.isField()) {
            ResolvedTypeDeclaration owner = v.asField().declaringType();
            if (owner.isReferenceType()) {
                type(owner.asReferenceType());
            }
            if (!sources.isCore(owner.getQualifiedName())) {
                return;
            }
            Optional<Node> ast = ast(v, Node.class);
            if (ast.isEmpty()) {
                return;
            }
            Node n = ast.get();
            VariableDeclarator var = n instanceof VariableDeclarator vd ? vd
                    : n instanceof FieldDeclaration fd ? fd.getVariables().stream()
                            .filter(x -> x.getNameAsString().equals(v.getName())).findFirst().orElse(null) : null;
            if (var == null || !(var.getParentNode().orElse(null) instanceof FieldDeclaration fd)) {
                return;
            }
            if (members.add(fd) | fieldVars.computeIfAbsent(fd, k -> new HashSet<>()).add(var.getNameAsString())) {
                fd.getParentNode().ifPresent(p -> {
                    if (p instanceof TypeDeclaration<?> t) {
                        needType(t);
                    }
                });
            }
        } else if (v.isEnumConstant()) {
            ResolvedType t = v.asEnumConstant().getType();
            if (t.isReferenceType()) {
                t.asReferenceType().getTypeDeclaration().ifPresent(this::type);
            }
        }
    }

    /** A named class in ported code: its supertypes, and every core method it overrides. */
    private void declaration(ClassOrInterfaceDeclaration c) {
        if (c.findCompilationUnit().map(this::coreRel).isPresent() && !inWhole(c)) {
            return;
        }
        overrides(c, c.getMethods());
    }

    private boolean inWhole(Node n) {
        return n.findCompilationUnit().map(whole::contains).orElse(false);
    }

    private void overrides(TypeDeclaration<?> t, List<MethodDeclaration> methods) {
        List<ResolvedReferenceType> ancestors;
        try {
            ancestors = t.resolve().getAllAncestors();
        } catch (RuntimeException | StackOverflowError e) {
            note(name(t), "ancestors do not resolve");
            return;
        }
        overridden(methods, ancestors);
    }

    private void overridden(List<MethodDeclaration> methods, List<ResolvedReferenceType> ancestors) {
        for (MethodDeclaration m : methods) {
            if (m.isStatic() || m.isPrivate()) {
                continue;
            }
            String signature;
            try {
                signature = m.resolve().getSignature();
            } catch (RuntimeException | StackOverflowError e) {
                continue;
            }
            for (ResolvedReferenceType a : ancestors) {
                Optional<ResolvedReferenceTypeDeclaration> d = a.getTypeDeclaration();
                if (d.isEmpty() || !sources.isCore(d.get().getQualifiedName())) {
                    continue;
                }
                for (ResolvedMethodDeclaration u : declaredMethods(d.get())) {
                    if (signatureOf(u).equals(signature)) {
                        type(d.get());
                        ast(u, MethodDeclaration.class).ifPresent(this::need);
                    }
                }
            }
        }
    }

    private static Set<ResolvedMethodDeclaration> declaredMethods(ResolvedReferenceTypeDeclaration d) {
        try {
            return d.getDeclaredMethods();
        } catch (RuntimeException | StackOverflowError e) {
            return Set.of();
        }
    }

    private static String signatureOf(ResolvedMethodDeclaration m) {
        try {
            return m.getSignature();
        } catch (RuntimeException e) {
            return "?";
        }
    }

    private void need(BodyDeclaration<?> member) {
        if (!members.add(member)) {
            return;
        }
        member.getParentNode().ifPresent(p -> {
            if (p instanceof TypeDeclaration<?> t) {
                needType(t);
            }
        });
    }

    /** Types the needed signatures name, and implementations of needed abstract methods. */
    private void closure() {
        for (BodyDeclaration<?> m : new ArrayList<>(members)) {
            List<Type> named = new ArrayList<>();
            if (m instanceof MethodDeclaration md) {
                named.add(md.getType());
                md.getParameters().forEach(p -> named.add(p.getType()));
                named.addAll(md.getThrownExceptions());
                md.getTypeParameters().forEach(p -> named.addAll(p.getTypeBound()));
            } else if (m instanceof ConstructorDeclaration cd) {
                cd.getParameters().forEach(p -> named.add(p.getType()));
                named.addAll(cd.getThrownExceptions());
            } else if (m instanceof FieldDeclaration fd) {
                named.add(fd.getCommonType());
            }
            for (Type t : named) {
                for (ClassOrInterfaceType c : t.findAll(ClassOrInterfaceType.class)) {
                    try {
                        typeRef(c);
                    } catch (RuntimeException e) {
                        note(memberName(m), "type " + c + " does not resolve");
                    }
                }
            }
        }
        for (TypeDeclaration<?> t : new ArrayList<>(types)) {
            if (!(t instanceof ClassOrInterfaceDeclaration c) || c.isInterface()) {
                continue;
            }
            implementations(c);
        }
    }

    /**
     * A class's implementation of each needed abstract method of its core ancestors, and of every
     * abstract method of its JDK ones that a core class implements. An abstract class's counts too: a
     * plugin's anonymous subclass of it (a {@code GameStateEvent}) inherits it.
     */
    private void implementations(ClassOrInterfaceDeclaration c) {
        List<ResolvedReferenceType> ancestors;
        try {
            ancestors = c.resolve().getAllAncestors();
        } catch (RuntimeException | StackOverflowError e) {
            return;
        }
        for (ResolvedReferenceType a : ancestors) {
            Optional<ResolvedReferenceTypeDeclaration> d = a.getTypeDeclaration();
            if (d.isEmpty()) {
                continue;
            }
            boolean core = sources.isCore(d.get().getQualifiedName());
            if (!core && !d.get().getQualifiedName().startsWith("java.")) {
                continue;
            }
            for (ResolvedMethodDeclaration u : declaredMethods(d.get())) {
                String sig = signatureOf(u);
                if (core) {
                    Optional<MethodDeclaration> ua = ast(u, MethodDeclaration.class);
                    if (ua.isEmpty() || !members.contains(ua.get()) || !isAbstract(ua.get())) {
                        continue;
                    }
                } else if (!isAbstract(u)) {
                    continue;
                }
                MethodDeclaration impl = implementation(c, sig);
                if (impl != null) {
                    need(impl);
                } else if (core && !c.isAbstract()) {
                    note(name(c), "no implementation of " + sig + " found");
                }
            }
        }
    }

    private static boolean isAbstract(ResolvedMethodDeclaration m) {
        try {
            return m.isAbstract() && !m.isStatic();
        } catch (RuntimeException e) {
            return false;
        }
    }

    private MethodDeclaration implementation(ClassOrInterfaceDeclaration c, String sig) {
        for (ClassOrInterfaceDeclaration k = c; k != null; ) {
            for (MethodDeclaration m : k.getMethods()) {
                try {
                    if (!m.isAbstract() && m.resolve().getSignature().equals(sig)) {
                        return m;
                    }
                } catch (RuntimeException e) {
                    // A parameter type that does not resolve cannot match.
                }
            }
            if (k.getExtendedTypes().isEmpty()) {
                return null;
            }
            try {
                ResolvedReferenceTypeDeclaration s = k.getExtendedTypes(0).resolve().asReferenceType().getTypeDeclaration().orElseThrow();
                k = ast(s, ClassOrInterfaceDeclaration.class).orElse(null);
            } catch (RuntimeException e) {
                return null;
            }
        }
        return null;
    }

    private static boolean isAbstract(MethodDeclaration m) {
        if (m.isAbstract()) {
            return true;
        }
        return m.getParentNode().orElse(null) instanceof ClassOrInterfaceDeclaration c && c.isInterface()
                && !m.isDefault() && !m.isStatic() && m.getBody().isEmpty();
    }

    private static Optional<TypeDeclaration<?>> typeAst(ResolvedDeclaration d) {
        return ast(d, Node.class).filter(n -> n instanceof TypeDeclaration).map(n -> (TypeDeclaration<?>) n);
    }

    @SuppressWarnings("unchecked")
    private static <N extends Node> Optional<N> ast(ResolvedDeclaration d, Class<N> type) {
        try {
            Optional<Node> n = d.toAst();
            return n.filter(type::isInstance).map(x -> (N) x);
        } catch (RuntimeException e) {
            return Optional.empty();
        }
    }

    // ---- writing

    /** Ports every plugin file reached, then writes the API: whole files and stubs. */
    void write() throws IOException {
        List<String> ported = new ArrayList<>();
        for (CompilationUnit cu : plugins) {
            ported.add(pluginRel(cu));
        }
        Collections.sort(ported);
        for (String rel : ported) {
            codemod.port(rel, contentRoot);
        }
        Map<CompilationUnit, List<TypeDeclaration<?>>> byUnit = new LinkedHashMap<>();
        for (TypeDeclaration<?> t : types) {
            CompilationUnit cu = t.findCompilationUnit().orElseThrow();
            byUnit.computeIfAbsent(cu, k -> new ArrayList<>()).add(t);
        }
        List<String> wholeFiles = new ArrayList<>();
        for (CompilationUnit cu : whole) {
            wholeFiles.add(Codemod.CORE_PREFIX + coreRel(cu));
        }
        Collections.sort(wholeFiles);
        for (String rel : wholeFiles) {
            codemod.port(rel, generatedRoot);
        }
        List<CompilationUnit> units = new ArrayList<>(byUnit.keySet());
        units.removeIf(cu -> whole.contains(cu) || isWhole(cu));
        units.sort((a, b) -> coreRel(a).compareTo(coreRel(b)));
        for (CompilationUnit cu : units) {
            stubs(cu);
        }
        Files.writeString(contentRoot.resolveSibling("ported.txt"), String.join("\n", ported) + "\n");
        Files.writeString(generatedRoot.resolveSibling("ported.txt"), String.join("\n", wholeFiles) + "\n");
        System.out.println(plugins.size() + " plugin files, " + whole.size() + " whole core files, " + units.size()
                + " core files with stubs, " + types.size() + " types, " + members.size() + " members");
        report.forEach((k, lines) -> {
            System.out.println(k);
            lines.forEach(l -> System.out.println("  " + l));
        });
        if (!fieldsRefused.isEmpty()) {
            throw new IllegalStateException("fields upstream gives a value, not written (port them by hand): " + fieldsRefused);
        }
    }

    /** The stubs of one core file: added to its facade file, which is made if it does not exist. */
    private void stubs(CompilationUnit cu) throws IOException {
        Path out = apiRoot.resolve(renamedPath(cu));
        String pkg = Codemod.rename(cu.getPackageDeclaration().map(p -> p.getNameAsString()).orElse(""));
        TypeDeclaration<?> top = cu.getPrimaryType().orElseThrow(() -> new IllegalStateException(coreRel(cu) + " has no primary type"));
        if (!types.contains(top)) {
            note(coreRel(cu), "a secondary type is needed but not the primary one: not written");
            return;
        }
        boolean exists = Files.exists(out);
        String text = exists ? Files.readString(out) : "";
        CompilationUnit facade = null;
        if (exists) {
            facade = new JavaParser(new ParserConfiguration().setLanguageLevel(ParserConfiguration.LanguageLevel.JAVA_21))
                    .parse(text).getResult().orElseThrow(() -> new IllegalStateException(out + " does not parse"));
        }
        Imports imports = new Imports(pkg, facade);
        List<Edit> edits = new ArrayList<>();
        TypeDeclaration<?> declared = facade == null ? null : facade.getTypes().stream()
                .filter(x -> x.getNameAsString().equals(top.getNameAsString())).findFirst()
                .orElseThrow(() -> new IllegalStateException(out + " does not declare " + top.getNameAsString()));
        String body = typeText(top, declared, imports, 0, edits, text);
        if (!exists) {
            StringBuilder s = new StringBuilder();
            s.append("package ").append(pkg).append(";\n\n");
            for (String i : imports.added()) {
                s.append("import ").append(i).append(";\n");
            }
            if (!imports.added().isEmpty()) {
                s.append('\n');
            }
            s.append("/** Upstream's {@code ").append(top.getNameAsString()).append("} (").append(coreRel(cu))
                    .append("), as ported content reaches it: a stub throws until it is built. */\n");
            s.append(body);
            Files.createDirectories(out.getParent());
            Files.writeString(out, s.toString());
            return;
        }
        if (!imports.added().isEmpty()) {
            StringBuilder s = new StringBuilder();
            for (String i : imports.added()) {
                s.append("import ").append(i).append(";\n");
            }
            int at;
            if (!facade.getImports().isEmpty()) {
                at = offset(text, facade.getImports().getLast().get().getEnd().orElseThrow().line + 1, 1);
            } else {
                at = offset(text, facade.getPackageDeclaration().orElseThrow().getEnd().orElseThrow().line + 1, 1);
                s.insert(0, '\n');
            }
            edits.add(new Edit(at, s.toString()));
        }
        edits.sort((a, b) -> Integer.compare(b.at, a.at));
        StringBuilder s = new StringBuilder(text);
        for (Edit e : edits) {
            s.insert(e.at, e.text);
        }
        Files.writeString(out, s.toString());
    }

    private record Edit(int at, String text) {}

    private static int offset(String text, int line, int column) {
        int at = 0;
        for (int l = 1; l < line && at < text.length(); l++) {
            int nl = text.indexOf('\n', at);
            at = nl < 0 ? text.length() : nl + 1;
        }
        return Math.min(text.length(), at + column - 1);
    }

    /**
     * A needed type as text, or, when the facade declares it ({@code existing}), edits adding what it
     * lacks before its closing brace. Returns the new type's text, or "" when edits were made instead.
     */
    private String typeText(TypeDeclaration<?> t, TypeDeclaration<?> existing, Imports imports, int depth, List<Edit> edits, String text) {
        String indent = "    ".repeat(depth);
        String in = indent + "    ";
        if (existing == null && t instanceof EnumDeclaration e) {
            return indent + verbatim(e, imports).replace("\n", "\n" + indent) + "\n";
        }
        StringBuilder members = new StringBuilder();
        Set<String> have = existing == null ? new HashSet<>() : keys(existing);
        if (existing != null) {
            have.addAll(INHERITED.getOrDefault(existing.getNameAsString(), Set.of()));
        }
        String self = t.getNameAsString();
        if (existing == null && t instanceof ClassOrInterfaceDeclaration c && !c.isInterface() && !c.getConstructors().isEmpty()
                && c.getConstructors().stream().noneMatch(k -> k.getParameters().isEmpty())) {
            // The constructor a subclass's stub chains to: upstream's class has none without arguments.
            boolean asked = defaultConstructors.contains(t);
            members.append(in).append(asked ? "public " : "protected ").append(self).append("() {\n").append(in)
                    .append("    throw new UnsupportedOperationException(\"not built: ").append(self).append("()\");\n").append(in).append("}\n\n");
            have.add("ctor()");
        }
        for (BodyDeclaration<?> m : t.getMembers()) {
            if (m instanceof TypeDeclaration<?> nested) {
                if (!types.contains(nested)) {
                    continue;
                }
                TypeDeclaration<?> there = existing == null ? null : nestedIn(existing, nested.getNameAsString());
                String nt = typeText(nested, there, imports, depth + 1, edits, text);
                if (!nt.isEmpty()) {
                    members.append(nt).append('\n');
                }
                continue;
            }
            if (!this.members.contains(m)) {
                continue;
            }
            if (m instanceof FieldDeclaration fd) {
                Set<String> vars = new HashSet<>(fieldVars.getOrDefault(fd, Set.of()));
                vars.removeIf(v -> have.contains("field " + v));
                if (!vars.isEmpty()) {
                    members.append(fieldStub(fd, vars, t, imports, in)).append('\n');
                    vars.forEach(v -> have.add("field " + v));
                }
                continue;
            }
            String key = key(m);
            if (key == null || have.contains(key)) {
                continue;
            }
            String stub = stub(m, t, imports, in);
            if (stub != null) {
                members.append(stub).append('\n');
                have.add(key);
            }
        }
        if (existing != null) {
            if (members.length() > 0) {
                int close = offset(text, existing.getEnd().orElseThrow().line, existing.getEnd().orElseThrow().column);
                edits.add(new Edit(close, "\n" + members.toString().stripTrailing() + "\n" + indent));
            }
            return "";
        }
        StringBuilder s = new StringBuilder();
        s.append(indent).append(header(t, imports, depth > 0)).append(" {\n");
        if (members.length() > 0) {
            s.append('\n').append(members.toString().stripTrailing()).append('\n');
        }
        s.append(indent).append("}\n");
        return s.toString();
    }

    private static TypeDeclaration<?> nestedIn(TypeDeclaration<?> t, String name) {
        for (BodyDeclaration<?> m : t.getMembers()) {
            if (m instanceof TypeDeclaration<?> n && n.getNameAsString().equals(name)) {
                return n;
            }
        }
        return null;
    }

    private String header(TypeDeclaration<?> t, Imports imports, boolean nested) {
        StringBuilder s = new StringBuilder();
        s.append(modifiers(t.getModifiers(), nested));
        if (t instanceof ClassOrInterfaceDeclaration c) {
            s.append(c.isInterface() ? "interface " : "class ").append(c.getNameAsString());
            if (!c.getTypeParameters().isEmpty()) {
                s.append(typeParams(c.getTypeParameters(), imports));
            }
            List<String> ext = supers(c.getExtendedTypes(), imports);
            List<String> impl = supers(c.getImplementedTypes(), imports);
            if (!ext.isEmpty()) {
                s.append(" extends ").append(String.join(", ", ext));
            }
            if (!impl.isEmpty()) {
                s.append(" implements ").append(String.join(", ", impl));
            }
        } else {
            s.append("class ").append(t.getNameAsString());
        }
        return s.toString();
    }

    /** Supertypes kept: core ones (needed by now) and the JDK's; others are dropped. */
    private List<String> supers(NodeList<ClassOrInterfaceType> list, Imports imports) {
        List<String> out = new ArrayList<>();
        for (ClassOrInterfaceType s : list) {
            String q = qualified(s);
            if (q == null || !(sources.isCore(q) || q.startsWith("java."))) {
                continue;
            }
            out.add(render(s, imports));
        }
        return out;
    }

    private String qualified(ClassOrInterfaceType t) {
        try {
            ResolvedType r = t.resolve();
            return r.isReferenceType() ? r.asReferenceType().getQualifiedName() : null;
        } catch (RuntimeException e) {
            return null;
        }
    }

    private static String modifiers(NodeList<Modifier> mods, boolean keepStatic) {
        StringBuilder s = new StringBuilder();
        for (Modifier m : mods) {
            switch (m.getKeyword()) {
                case PUBLIC, PROTECTED, PRIVATE, ABSTRACT, FINAL, DEFAULT -> s.append(m.getKeyword().asString()).append(' ');
                case STATIC -> {
                    if (keepStatic) {
                        s.append("static ");
                    }
                }
                default -> {}
            }
        }
        return s.toString();
    }

    /** One member's stub, or null for one this tool does not write. */
    private String stub(BodyDeclaration<?> m, TypeDeclaration<?> owner, Imports imports, String in) {
        String self = owner.getNameAsString();
        boolean iface = owner instanceof ClassOrInterfaceDeclaration c && c.isInterface();
        if (m instanceof MethodDeclaration md) {
            StringBuilder s = new StringBuilder(in);
            NodeList<Modifier> mods = md.getModifiers();
            s.append(iface ? interfaceModifiers(md) : modifiers(mods, true).replace("final ", ""));
            if (!md.getTypeParameters().isEmpty()) {
                s.append(typeParams(md.getTypeParameters(), imports)).append(' ');
            }
            s.append(render(md.getType(), imports)).append(' ').append(md.getNameAsString()).append('(');
            s.append(params(md, imports)).append(')');
            if (!md.getThrownExceptions().isEmpty()) {
                List<String> th = new ArrayList<>();
                for (ReferenceType r : md.getThrownExceptions()) {
                    th.add(render(r, imports));
                }
                s.append(" throws ").append(String.join(", ", th));
            }
            boolean bodyless = md.isAbstract() || (iface && !md.isDefault() && !md.isStatic() && md.getBody().isEmpty());
            if (bodyless) {
                s.append(";\n");
            } else {
                s.append(" {\n").append(in).append("    throw new UnsupportedOperationException(\"not built: ").append(self).append('.')
                        .append(md.getNameAsString()).append("\");\n").append(in).append("}\n");
            }
            return s.toString();
        }
        if (m instanceof ConstructorDeclaration cd) {
            StringBuilder s = new StringBuilder(in);
            s.append(modifiers(cd.getModifiers(), false)).append(self).append('(').append(params(cd, imports)).append(')');
            if (!cd.getThrownExceptions().isEmpty()) {
                List<String> th = new ArrayList<>();
                for (ReferenceType r : cd.getThrownExceptions()) {
                    th.add(render(r, imports));
                }
                s.append(" throws ").append(String.join(", ", th));
            }
            s.append(" {\n").append(in).append("    throw new UnsupportedOperationException(\"not built: ").append(self).append("()\");\n")
                    .append(in).append("}\n");
            return s.toString();
        }
        if (m instanceof EnumConstantDeclaration) {
            return null;
        }
        note(self, "member kind " + m.getClass().getSimpleName() + " not written");
        return null;
    }

    private String fieldStub(FieldDeclaration fd, Set<String> vars, TypeDeclaration<?> owner, Imports imports, String in) {
        String self = owner.getNameAsString();
        boolean iface = owner instanceof ClassOrInterfaceDeclaration c && c.isInterface();
        {
            StringBuilder s = new StringBuilder();
            for (VariableDeclarator v : fd.getVariables()) {
                if (!vars.contains(v.getNameAsString())) {
                    continue;
                }
                boolean constant = v.getInitializer().filter(Facade::isConstant).isPresent();
                boolean staticBlock = owner.getMembers().stream()
                        .anyMatch(m -> m instanceof InitializerDeclaration i && i.isStatic());
                if (!constant && (v.getInitializer().isPresent() || fd.isStatic() && staticBlock)) {
                    // A default value where upstream sets one would read as a value upstream never has.
                    fieldsRefused.add(self + "." + v.getNameAsString());
                    continue;
                }
                s.append(in);
                if (!iface) {
                    String mods = modifiers(fd.getModifiers(), true);
                    s.append(constant ? mods : mods.replace("final ", ""));
                }
                s.append(render(v.getType(), imports)).append(' ').append(v.getNameAsString());
                if (constant) {
                    s.append(" = ").append(v.getInitializer().get());
                }
                s.append(";\n");
            }
            return s.toString();
        }
    }

    private static boolean isConstant(Expression e) {
        if (e instanceof LiteralExpr) {
            return true;
        }
        if (e instanceof UnaryExpr u) {
            return isConstant(u.getExpression());
        }
        if (e instanceof BinaryExpr b) {
            return isConstant(b.getLeft()) && isConstant(b.getRight());
        }
        return false;
    }

    private static String interfaceModifiers(MethodDeclaration md) {
        if (md.isStatic()) {
            return "static ";
        }
        if (md.isDefault()) {
            return "default ";
        }
        return "";
    }

    private String params(CallableDeclaration<?> d, Imports imports) {
        List<String> ps = new ArrayList<>();
        if (d instanceof MethodDeclaration md) {
            String key = CallGraph.key(md);
            if (key != null && codemod.takesScript(key)) {
                imports.add(Codemod.SCRIPT_TYPE);
                ps.add("Script " + Codemod.PARAM);
            }
        }
        for (Parameter p : d.getParameters()) {
            ps.add(render(p.getType(), imports) + (p.isVarArgs() ? "..." : "") + " " + p.getNameAsString());
        }
        return String.join(", ", ps);
    }

    private String typeParams(NodeList<TypeParameter> list, Imports imports) {
        List<String> out = new ArrayList<>();
        for (TypeParameter p : list) {
            StringBuilder s = new StringBuilder(p.getNameAsString());
            if (!p.getTypeBound().isEmpty()) {
                List<String> b = new ArrayList<>();
                for (ClassOrInterfaceType t : p.getTypeBound()) {
                    b.add(render(t, imports));
                }
                s.append(" extends ").append(String.join(" & ", b));
            }
            out.add(s.toString());
        }
        return "<" + String.join(", ", out) + ">";
    }

    /** A type as the facade writes it: upstream's, renamed, imported where it is not in reach. */
    private String render(Type t, Imports imports) {
        if (t instanceof ArrayType a) {
            return render(a.getComponentType(), imports) + "[]";
        }
        if (t instanceof WildcardType w) {
            if (w.getExtendedType().isPresent()) {
                return "? extends " + render(w.getExtendedType().get(), imports);
            }
            if (w.getSuperType().isPresent()) {
                return "? super " + render(w.getSuperType().get(), imports);
            }
            return "?";
        }
        if (!(t instanceof ClassOrInterfaceType c)) {
            return t.asString();
        }
        String args = c.getTypeArguments().map(list -> {
            List<String> rs = new ArrayList<>();
            for (Type a : list) {
                rs.add(render(a, imports));
            }
            return "<" + String.join(", ", rs) + ">";
        }).orElse("");
        ResolvedType r;
        try {
            r = c.resolve();
        } catch (RuntimeException | StackOverflowError e) {
            return c.getNameAsString() + args;
        }
        if (!r.isReferenceType()) {
            return c.getNameAsString() + args;
        }
        ResolvedReferenceTypeDeclaration d = r.asReferenceType().getTypeDeclaration().orElse(null);
        if (d == null) {
            return c.getNameAsString() + args;
        }
        String pkg = Codemod.rename(d.getPackageName());
        String cls = d.getClassName();
        String outer = cls.contains(".") ? cls.substring(0, cls.indexOf('.')) : cls;
        String written = imports.use(pkg, outer) ? cls : pkg + "." + cls;
        return written + args;
    }

    /** A declaration copied whole (a nested enum), names renamed and imported. */
    private String verbatim(TypeDeclaration<?> t, Imports imports) {
        for (ClassOrInterfaceType c : t.findAll(ClassOrInterfaceType.class)) {
            render(c, imports);
        }
        for (Expression e : t.findAll(Expression.class)) {
            if (e instanceof NameExpr || e instanceof FieldAccessExpr) {
                try {
                    ResolvedValueDeclaration v = e instanceof NameExpr n ? n.resolve() : ((FieldAccessExpr) e).resolve();
                    if (v.isField() && v.asField().isStatic()) {
                        ResolvedTypeDeclaration owner = v.asField().declaringType();
                        imports.use(Codemod.rename(owner.getPackageName()), owner.getClassName().split("\\.")[0]);
                    }
                } catch (RuntimeException ex) {
                    // A type name in scope position resolves through the type it names.
                }
            }
        }
        return t.toString().replace("com.openrsc.server.", "fastrsc.content.api.");
    }

    // ---- keys: what a facade type declares already

    private static Set<String> keys(TypeDeclaration<?> t) {
        Set<String> out = new HashSet<>();
        for (BodyDeclaration<?> m : t.getMembers()) {
            String k = keyOfFacade(m);
            if (k != null) {
                out.add(k);
            }
            if (m instanceof FieldDeclaration fd) {
                for (VariableDeclarator v : fd.getVariables()) {
                    out.add("field " + v.getNameAsString());
                }
            }
        }
        if (t instanceof EnumDeclaration e) {
            e.getEntries().forEach(c -> out.add("field " + c.getNameAsString()));
        }
        return out;
    }

    private static String keyOfFacade(BodyDeclaration<?> m) {
        if (m instanceof MethodDeclaration md) {
            return "method " + md.getNameAsString() + "(" + paramKeys(md.getParameters(), false) + ")";
        }
        if (m instanceof ConstructorDeclaration cd) {
            return "ctor(" + paramKeys(cd.getParameters(), false) + ")";
        }
        return null;
    }

    /** A needed member's key as its facade stub would declare it. */
    private String key(BodyDeclaration<?> m) {
        if (m instanceof MethodDeclaration md) {
            String k = CallGraph.key(md);
            boolean script = k != null && codemod.takesScript(k);
            return "method " + md.getNameAsString() + "(" + (script ? "Script" + (md.getParameters().isEmpty() ? "" : ",") : "")
                    + paramKeys(md.getParameters(), false) + ")";
        }
        if (m instanceof ConstructorDeclaration cd) {
            return "ctor(" + paramKeys(cd.getParameters(), false) + ")";
        }
        if (m instanceof FieldDeclaration fd) {
            return "fieldset " + System.identityHashCode(fd);
        }
        return null;
    }

    private static String paramKeys(NodeList<Parameter> ps, boolean unused) {
        List<String> out = new ArrayList<>();
        for (Parameter p : ps) {
            out.add(erased(p.getType()) + (p.isVarArgs() ? "..." : ""));
        }
        return String.join(",", out);
    }

    /** A type's erased simple name: {@code java.util.List<Item>} is {@code List}, arrays kept. */
    private static String erased(Type t) {
        if (t instanceof ArrayType a) {
            return erased(a.getComponentType()) + "[]";
        }
        if (t instanceof ClassOrInterfaceType c) {
            return c.getNameAsString();
        }
        return t.asString();
    }

    private static String name(TypeDeclaration<?> t) {
        return t.getFullyQualifiedName().orElse(t.getNameAsString());
    }

    private static String memberName(BodyDeclaration<?> m) {
        String owner = m.getParentNode().map(p -> p instanceof TypeDeclaration<?> t ? name(t) : "?").orElse("?");
        if (m instanceof MethodDeclaration md) {
            return owner + "." + md.getNameAsString();
        }
        return owner;
    }

    private static String where(Node n) {
        String file = n.findCompilationUnit().flatMap(CompilationUnit::getStorage).map(s -> s.getFileName()).orElse("?");
        return file + ":" + n.getBegin().map(p -> p.line).orElse(0);
    }

    /** The imports a facade file gains: one simple name per type, the rest written qualified. */
    private static final class Imports {
        private final String pkg;
        private final Map<String, String> bySimple = new HashMap<>();
        private final Set<String> added = new TreeSet<>();

        Imports(String pkg, CompilationUnit existing) {
            this.pkg = pkg;
            if (existing != null) {
                for (ImportDeclaration i : existing.getImports()) {
                    if (!i.isStatic() && !i.isAsterisk()) {
                        String q = i.getNameAsString();
                        bySimple.put(q.substring(q.lastIndexOf('.') + 1), q);
                    }
                }
                for (TypeDeclaration<?> t : existing.getTypes()) {
                    bySimple.put(t.getNameAsString(), pkg + "." + t.getNameAsString());
                }
            }
        }

        void add(String qualified) {
            String simple = qualified.substring(qualified.lastIndexOf('.') + 1);
            use(qualified.substring(0, qualified.lastIndexOf('.')), simple);
        }

        /** True when the simple name {@code top} reaches {@code pkg.top} in this file. */
        boolean use(String typePkg, String top) {
            String q = typePkg.isEmpty() ? top : typePkg + "." + top;
            String there = bySimple.get(top);
            if (there != null) {
                return there.equals(q);
            }
            if (typePkg.equals("java.lang")) {
                return true;
            }
            bySimple.put(top, q);
            if (!typePkg.equals(pkg)) {
                added.add(q);
            }
            return true;
        }

        Set<String> added() {
            return added;
        }
    }
}
