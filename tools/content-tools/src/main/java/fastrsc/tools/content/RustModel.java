package fastrsc.tools.content;

import com.github.javaparser.ast.CompilationUnit;
import com.github.javaparser.ast.Node;
import com.github.javaparser.ast.body.BodyDeclaration;
import com.github.javaparser.ast.body.CallableDeclaration;
import com.github.javaparser.ast.body.ClassOrInterfaceDeclaration;
import com.github.javaparser.ast.body.ConstructorDeclaration;
import com.github.javaparser.ast.body.EnumDeclaration;
import com.github.javaparser.ast.body.FieldDeclaration;
import com.github.javaparser.ast.body.InitializerDeclaration;
import com.github.javaparser.ast.body.MethodDeclaration;
import com.github.javaparser.ast.body.Parameter;
import com.github.javaparser.ast.body.TypeDeclaration;
import com.github.javaparser.ast.body.VariableDeclarator;
import com.github.javaparser.ast.expr.ArrayAccessExpr;
import com.github.javaparser.ast.expr.ArrayCreationExpr;
import com.github.javaparser.ast.expr.ArrayInitializerExpr;
import com.github.javaparser.ast.expr.AssignExpr;
import com.github.javaparser.ast.expr.BinaryExpr;
import com.github.javaparser.ast.expr.CastExpr;
import com.github.javaparser.ast.expr.ConditionalExpr;
import com.github.javaparser.ast.expr.EnclosedExpr;
import com.github.javaparser.ast.expr.Expression;
import com.github.javaparser.ast.expr.FieldAccessExpr;
import com.github.javaparser.ast.expr.LambdaExpr;
import com.github.javaparser.ast.expr.MethodCallExpr;
import com.github.javaparser.ast.expr.NameExpr;
import com.github.javaparser.ast.expr.NullLiteralExpr;
import com.github.javaparser.ast.expr.ObjectCreationExpr;
import com.github.javaparser.ast.expr.ThisExpr;
import com.github.javaparser.ast.expr.TypePatternExpr;
import com.github.javaparser.ast.expr.VariableDeclarationExpr;
import com.github.javaparser.ast.stmt.ReturnStmt;
import com.github.javaparser.resolution.declarations.ResolvedConstructorDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedFieldDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedMethodDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedMethodLikeDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedReferenceTypeDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedValueDeclaration;
import com.github.javaparser.resolution.types.ResolvedReferenceType;
import com.github.javaparser.resolution.types.ResolvedType;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.Deque;
import java.util.HashMap;
import java.util.HashSet;
import java.util.IdentityHashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.TreeSet;

/**
 * What the translation to Rust knows of the whole tree before it writes a file: which types it translates, what
 * each name refers to, which references can be {@code null}, which methods wait, which calls among those close a
 * cycle, and what each overload is called.
 */
final class RustModel {

    static final String PLUGINS = "fastrsc.content.plugins.";
    static final String API = "fastrsc.content.api.";
    static final String RUNTIME = "fastrsc.content.runtime.";
    static final String TRIGGERS = API + "plugins.triggers.";
    static final String SCRIPT = RUNTIME + "Script";
    /** Core classes translated with the plugins, as content-support (content-port.md §4, AbstractShop). */
    static final Set<String> SUPPORT = Set.of(API + "plugins.AbstractShop");

    final Sources src;
    final CallGraph graph;
    /** The units to translate, by the Java path under their root: the plugins, then the core files taken whole. */
    final Map<String, CompilationUnit> pluginUnits = new LinkedHashMap<>();
    final Map<String, CompilationUnit> coreTranslated = new LinkedHashMap<>();
    /** The anonymous classes' binary names, set before anything is emitted. */
    RustBinaryNames binaryNames;
    /** Every type a parsed file declares, by qualified name. */
    final Map<String, TypeDeclaration<?>> typeDecls = new HashMap<>();
    /** The qualified names of the types whose bodies are translated. */
    final Set<String> translatedTypes = new HashSet<>();
    /** Core types the translated classes implement or extend: Rust traits. */
    final Set<String> traitTypes = new TreeSet<>();
    /** Core classes anonymous classes extend: a handle and a trait of hooks. */
    final Set<String> hookTypes = new TreeSet<>();

    final Set<String> nullable = new HashSet<>();
    private final Map<String, Set<String>> nullEdges = new HashMap<>();
    private final Set<String> fixedNonNull = new HashSet<>();
    /** The methods written {@code async}. */
    final Set<String> async = new HashSet<>();
    /** The methods that must not be: {@code block*} of a trigger. */
    final Set<String> syncOnly = new HashSet<>();
    /** The strongly connected component of each async translated method that is in a cycle. */
    final Map<String, Integer> cycle = new HashMap<>();
    /** Each method's overridden declarations, nearest first. */
    final Map<String, List<String>> overridden = new HashMap<>();
    /** Fields assigned somewhere after their declaration, by {@code qualified.Type.name}. */
    final Set<String> assignedFields = new HashSet<>();

    private final Map<Node, Integer> ids = new IdentityHashMap<>();
    private final Map<Node, List<Local>> locals = new IdentityHashMap<>();

    /** A local variable or parameter. */
    record Local(String name, Node decl, com.github.javaparser.ast.type.Type type, String slot, boolean param, Node scope) {}

    /** What a simple name refers to. */
    record Ref(Local local, Node callable, String fieldOwner, String fieldName, boolean fieldStatic, ResolvedValueDeclaration resolved) {
        String slot() {
            return local != null ? local.slot() : fieldOwner != null ? "f:" + fieldOwner + "." + fieldName : null;
        }
    }

    RustModel(Sources src, CallGraph graph) {
        this.src = src;
        this.graph = graph;
    }

    RustModel build() {
        pluginUnits.putAll(src.pluginUnits);
        for (Map.Entry<String, CompilationUnit> e : src.coreUnits.entrySet()) {
            CompilationUnit cu = e.getValue();
            for (TypeDeclaration<?> t : cu.findAll(TypeDeclaration.class)) {
                t.getFullyQualifiedName().ifPresent(n -> typeDecls.put(n, t));
            }
            Optional<TypeDeclaration<?>> top = cu.getPrimaryType();
            if (top.isEmpty() || top.get().getFullyQualifiedName().isEmpty()) {
                continue;
            }
            String qn = top.get().getFullyQualifiedName().get();
            boolean generated = cu.getStorage().map(s -> s.getPath().toString().contains("/src/generated/")).orElse(false);
            if ((generated && !qn.startsWith(TRIGGERS)) || SUPPORT.contains(qn)) {
                coreTranslated.put(e.getKey(), cu);
            }
        }
        for (CompilationUnit cu : pluginUnits.values()) {
            for (TypeDeclaration<?> t : cu.findAll(TypeDeclaration.class)) {
                t.getFullyQualifiedName().ifPresent(n -> {
                    typeDecls.put(n, t);
                    translatedTypes.add(n);
                });
            }
        }
        for (CompilationUnit cu : coreTranslated.values()) {
            for (TypeDeclaration<?> t : cu.findAll(TypeDeclaration.class)) {
                t.getFullyQualifiedName().ifPresent(translatedTypes::add);
            }
        }
        hierarchy();
        nullness();
        waiting();
        return this;
    }

    List<CompilationUnit> translatedUnits() {
        List<CompilationUnit> all = new ArrayList<>(pluginUnits.values());
        all.addAll(coreTranslated.values());
        return all;
    }

    boolean isTranslated(String qn) {
        return qn != null && translatedTypes.contains(qn);
    }

    static boolean isTrigger(String qn) {
        return qn.startsWith(TRIGGERS);
    }

    int id(Node n) {
        return ids.computeIfAbsent(n, k -> ids.size() + 1);
    }

    // ---- types of expressions

    /** An expression's type, or null where the solver fails. */
    ResolvedType typeOf(Expression e) {
        if (e instanceof NameExpr n && inSwitchBody(n)) {
            // The solver takes a name in a case's statements for a constant of the selector's enum, as only a label is.
            Ref r = lookup(n.getNameAsString(), n, n);
            if (r.local() != null && r.local().type() != null && resolve(r.local().type()) != null) {
                return resolve(r.local().type());
            }
            TypeDeclaration<?> owner = r.local() == null && r.fieldOwner() != null ? typeDecls.get(r.fieldOwner()) : null;
            if (owner != null) {
                for (FieldDeclaration f : owner.getFields()) {
                    for (VariableDeclarator v : f.getVariables()) {
                        if (v.getNameAsString().equals(n.getNameAsString()) && resolve(v.getType()) != null) {
                            return resolve(v.getType());
                        }
                    }
                }
            }
        }
        return RustSolve.type(e);
    }

    private static boolean inSwitchBody(Node n) {
        for (Node c = n, p = n.getParentNode().orElse(null); p != null; c = p, p = p.getParentNode().orElse(null)) {
            if (p instanceof com.github.javaparser.ast.stmt.SwitchEntry) {
                return c instanceof com.github.javaparser.ast.stmt.Statement;
            }
        }
        return false;
    }

    static ResolvedType resolve(com.github.javaparser.ast.type.Type t) {
        if (RustSolve.types != null) {
            return RustSolve.declared(t);
        }
        try {
            return t.resolve();
        } catch (RuntimeException | StackOverflowError x) {
            return null;
        }
    }

    ResolvedMethodDeclaration method(MethodCallExpr call) {
        return RustSolve.method(call);
    }

    ResolvedConstructorDeclaration constructor(ObjectCreationExpr call) {
        return RustSolve.constructor(call);
    }

    // ---- names

    /** The method, constructor, initializer or field declaration a node sits in; an anonymous class's members are their own. */
    static Node callableOf(Node n) {
        for (Node p = n; p != null; p = p.getParentNode().orElse(null)) {
            if (p instanceof CallableDeclaration || p instanceof InitializerDeclaration || p instanceof FieldDeclaration) {
                return p;
            }
        }
        return null;
    }

    /** The class body a node sits in: a type declaration, or the creation of an anonymous class. */
    static Node classOf(Node n) {
        for (Node p = n.getParentNode().orElse(null); p != null; p = p.getParentNode().orElse(null)) {
            if (p instanceof TypeDeclaration || (p instanceof ObjectCreationExpr o && o.getAnonymousClassBody().isPresent() && !inArguments(o, n))) {
                return p;
            }
        }
        return null;
    }

    private static boolean inArguments(ObjectCreationExpr o, Node n) {
        for (Expression a : o.getArguments()) {
            if (a == n || a.isAncestorOf(n)) {
                return true;
            }
        }
        return o.getScope().map(s -> s == n || s.isAncestorOf(n)).orElse(false);
    }

    /** A callable's parameters and locals, each declaration its own: two of one name in different scopes are two. */
    List<Local> localsOf(Node callable) {
        return locals.computeIfAbsent(callable, c -> {
            List<Local> all = new ArrayList<>();
            String key = c instanceof CallableDeclaration<?> cd ? CallGraph.key(cd) : null;
            if (c instanceof CallableDeclaration<?> cd) {
                for (int i = 0; i < cd.getParameters().size(); i++) {
                    Parameter p = cd.getParameter(i);
                    String slot = key != null ? "p:" + key + "#" + i : "l:" + id(c) + ":" + p.getNameAsString();
                    all.add(new Local(p.getNameAsString(), p, p.getType(), slot, true, c));
                }
            }
            for (Node n : descendants(c)) {
                String name = null;
                com.github.javaparser.ast.type.Type type = null;
                if (n instanceof VariableDeclarator v && v.getParentNode().orElse(null) instanceof VariableDeclarationExpr) {
                    name = v.getNameAsString();
                    type = v.getType();
                } else if (n instanceof Parameter p && !(p.getParentNode().orElse(null) instanceof CallableDeclaration)) {
                    name = p.getNameAsString();
                    type = p.getType();
                } else if (n instanceof TypePatternExpr tp) {
                    name = tp.getNameAsString();
                    type = tp.getType();
                }
                if (name != null) {
                    String at = n.getBegin().map(p -> p.line + "." + p.column).orElse("?");
                    all.add(new Local(name, n, type, "l:" + id(c) + ":" + name + "@" + at, false, scopeOf(n, c)));
                }
            }
            for (Local l : all) {
                byDecl.put(l.decl(), l);
            }
            return all;
        });
    }

    private final Map<Node, Local> byDecl = new java.util.IdentityHashMap<>();

    /** The local a declaration node declares. */
    Local localOf(Node callable, Node decl) {
        localsOf(callable);
        return byDecl.get(decl);
    }

    /** Whether the callable declares any local of that name. */
    boolean hasLocal(Node callable, String name) {
        return localsOf(callable).stream().anyMatch(l -> l.name().equals(name));
    }

    /** The node a declaration is in scope within: its block, loop, lambda, catch or switch; a pattern's, the block around its statement. */
    private static Node scopeOf(Node decl, Node callable) {
        boolean pattern = decl instanceof TypePatternExpr;
        for (Node p = decl.getParentNode().orElse(null); p != null && p != callable; p = p.getParentNode().orElse(null)) {
            if (p instanceof com.github.javaparser.ast.stmt.BlockStmt || p instanceof com.github.javaparser.ast.stmt.SwitchStmt) {
                return p;
            }
            if (!pattern && (p instanceof com.github.javaparser.ast.stmt.ForStmt || p instanceof com.github.javaparser.ast.stmt.ForEachStmt
                    || p instanceof LambdaExpr || p instanceof com.github.javaparser.ast.stmt.CatchClause
                    || p instanceof com.github.javaparser.ast.stmt.TryStmt)) {
                return p;
            }
        }
        return callable;
    }

    /** The local {@code name} names at {@code at}: of those in scope there and declared before it, the innermost. */
    Local localAt(Node callable, String name, Node at) {
        Local best = null;
        for (Local l : localsOf(callable)) {
            if (!l.name().equals(name) || !(l.scope() == at || l.scope().isAncestorOf(at))) {
                continue;
            }
            if (!l.param() && l.decl().getBegin().isPresent() && at.getBegin().isPresent() && l.decl().getBegin().get().isAfter(at.getBegin().get())) {
                continue;
            }
            if (best == null || best.scope().isAncestorOf(l.scope()) || (best.scope() == l.scope() && l.decl().getBegin().isPresent()
                    && best.decl().getBegin().isPresent() && l.decl().getBegin().get().isAfter(best.decl().getBegin().get()))) {
                best = l;
            }
        }
        return best;
    }

    /** A callable's own nodes: those of the anonymous and local classes inside it left out. */
    static List<Node> descendants(Node callable) {
        List<Node> out = new ArrayList<>();
        Deque<Node> todo = new ArrayDeque<>(callable.getChildNodes());
        while (!todo.isEmpty()) {
            Node n = todo.removeFirst();
            out.add(n);
            if (n instanceof BodyDeclaration) {
                continue;
            }
            List<Node> kids = n.getChildNodes();
            for (int i = kids.size() - 1; i >= 0; i--) {
                todo.addFirst(kids.get(i));
            }
        }
        return out;
    }

    /** What {@code name} refers to at {@code at}: a local of a method around it, a field of a class around it, or what the solver finds. */
    Ref lookup(String name, Node at, Expression expr) {
        Node c = callableOf(at);
        while (c != null) {
            Local l = localAt(c, name, at);
            if (l != null) {
                return new Ref(l, c, null, null, false, null);
            }
            Node cls = classOf(c);
            if (cls == null) {
                break;
            }
            List<BodyDeclaration<?>> members = cls instanceof TypeDeclaration<?> t ? new ArrayList<>(t.getMembers())
                    : new ArrayList<>(((ObjectCreationExpr) cls).getAnonymousClassBody().get());
            for (BodyDeclaration<?> b : members) {
                if (b instanceof FieldDeclaration f && declares(f, name)) {
                    return new Ref(null, null, classKey(cls), name, f.isStatic(), null);
                }
            }
            if (cls instanceof EnumDeclaration en && en.getEntries().stream().anyMatch(x -> x.getNameAsString().equals(name))) {
                return new Ref(null, null, null, null, false, solve(expr));
            }
            c = callableOf(cls);
        }
        ResolvedValueDeclaration d = solve(expr);
        if (d != null && d.isField()) {
            ResolvedFieldDeclaration f = d.asField();
            try {
                return new Ref(null, null, f.declaringType().getQualifiedName(), name, f.isStatic(), d);
            } catch (RuntimeException e) {
                return new Ref(null, null, null, null, false, d);
            }
        }
        return new Ref(null, null, null, null, false, d);
    }

    private static boolean declares(FieldDeclaration f, String name) {
        return f.getVariables().stream().anyMatch(v -> v.getNameAsString().equals(name));
    }

    private static ResolvedValueDeclaration solve(Expression e) {
        try {
            return e instanceof NameExpr n ? n.resolve() : e instanceof FieldAccessExpr f ? f.resolve() : null;
        } catch (RuntimeException | StackOverflowError x) {
            return null;
        }
    }

    /** A class body's key: its qualified name, or for an anonymous class one made from its place. */
    String classKey(Node cls) {
        if (cls instanceof TypeDeclaration<?> t) {
            return t.getFullyQualifiedName().orElseGet(() -> "local$" + id(cls) + "." + t.getNameAsString());
        }
        return "anon$" + id(cls);
    }

    // ---- hierarchy

    private void hierarchy() {
        List<CompilationUnit> all = new ArrayList<>(src.coreUnits.values());
        all.addAll(pluginUnits.values());
        for (CompilationUnit cu : all) {
            for (ClassOrInterfaceDeclaration c : cu.findAll(ClassOrInterfaceDeclaration.class)) {
                try {
                    link(c.getMethods(), c.resolve().getAllAncestors(), c.getFullyQualifiedName().map(this::isTranslated).orElse(false));
                } catch (RuntimeException | StackOverflowError e) {
                    // A class whose ancestors do not resolve overrides nothing the translation can name.
                }
            }
            for (EnumDeclaration c : cu.findAll(EnumDeclaration.class)) {
                try {
                    link(c.getMethods(), c.resolve().getAllAncestors(), false);
                } catch (RuntimeException | StackOverflowError e) {
                    // As above.
                }
            }
        }
        for (CompilationUnit cu : translatedUnits()) {
            for (ObjectCreationExpr o : cu.findAll(ObjectCreationExpr.class)) {
                if (o.getAnonymousClassBody().isEmpty()) {
                    continue;
                }
                try {
                    ResolvedReferenceType base = o.getType().resolve().asReferenceType();
                    List<ResolvedReferenceType> ancestors = new ArrayList<>(List.of(base));
                    ancestors.addAll(base.getAllAncestors());
                    List<MethodDeclaration> methods = new ArrayList<>();
                    for (BodyDeclaration<?> b : o.getAnonymousClassBody().get()) {
                        if (b instanceof MethodDeclaration m) {
                            methods.add(m);
                        }
                    }
                    link(methods, ancestors, false);
                    String qn = base.getQualifiedName();
                    if (!isJdkCollection(qn)) {
                        hookTypes.add(qn);
                    }
                } catch (RuntimeException | StackOverflowError e) {
                    // An anonymous class of an unresolved type is reported where it is translated.
                }
            }
        }
        hookTypes.removeAll(traitTypes);
    }

    static boolean isJdkCollection(String qn) {
        return qn.startsWith("java.util.");
    }

    private void link(List<MethodDeclaration> methods, List<ResolvedReferenceType> ancestors, boolean translatedClass) {
        if (translatedClass) {
            for (ResolvedReferenceType a : ancestors) {
                String qn = a.getQualifiedName();
                if ((qn.startsWith(API) || qn.startsWith(RUNTIME)) && !isTrigger(qn)) {
                    traitTypes.add(qn);
                }
            }
        }
        for (MethodDeclaration m : methods) {
            String own = CallGraph.key(m);
            if (own == null) {
                continue;
            }
            String signature = own.substring(own.lastIndexOf('.', own.indexOf('(')) + 1);
            for (ResolvedReferenceType a : ancestors) {
                Optional<ResolvedReferenceTypeDeclaration> decl = a.getTypeDeclaration();
                if (decl.isEmpty() || a.getQualifiedName().equals("java.lang.Object")) {
                    continue;
                }
                try {
                    for (ResolvedMethodDeclaration u : decl.get().getDeclaredMethods()) {
                        if (u.getSignature().equals(signature)) {
                            overridden.computeIfAbsent(own, k -> new ArrayList<>()).add(u.getQualifiedSignature());
                        }
                    }
                } catch (RuntimeException | StackOverflowError e) {
                    // An ancestor's method whose parameter types do not resolve cannot match.
                }
            }
        }
    }

    /** The trigger method a method implements, or null. */
    String triggerOf(String key) {
        for (String base : overridden.getOrDefault(key, List.of())) {
            if (base.startsWith(TRIGGERS)) {
                return base;
            }
        }
        return key.startsWith(TRIGGERS) ? key : null;
    }

    /** The simple name of the method in a key. */
    static String nameOf(String key) {
        String head = key.substring(0, key.indexOf('('));
        return head.substring(head.lastIndexOf('.') + 1);
    }

    static String ownerOf(String key) {
        String head = key.substring(0, key.indexOf('('));
        return head.substring(0, head.lastIndexOf('.'));
    }

    // ---- nullness

    private void seed(String slot) {
        if (slot != null) {
            nullable.add(slot);
        }
    }

    /** A slot of a library method: its nullness is the library's, not what one caller gives it. */
    static boolean library(String slot) {
        return slot.startsWith("r:java.") || slot.startsWith("p:java.") || slot.startsWith("r:com.google.") || slot.startsWith("p:com.google.")
                || slot.startsWith("r:org.apache.") || slot.startsWith("p:org.apache.");
    }

    private void edge(String from, String to) {
        if (from != null && to != null && !from.equals(to) && !library(from) && !library(to)) {
            nullEdges.computeIfAbsent(from, k -> new HashSet<>()).add(to);
        }
    }

    private void both(String a, String b) {
        edge(a, b);
        edge(b, a);
    }

    /** The slot whose nullness an expression has, or null for one that is never {@code null}. */
    String slotOf(Expression e) {
        if (e instanceof EnclosedExpr p) {
            return slotOf(p.getInner());
        }
        if (e instanceof CastExpr c) {
            return slotOf(c.getExpression());
        }
        if (e instanceof NameExpr n) {
            return lookup(n.getNameAsString(), n, n).slot();
        }
        if (e instanceof FieldAccessExpr f) {
            if (f.getScope() instanceof ThisExpr) {
                Node cls = classOf(f);
                return cls == null ? null : "f:" + classKey(cls) + "." + f.getNameAsString();
            }
            ResolvedValueDeclaration d = solve(f);
            if (d != null && d.isField()) {
                try {
                    return "f:" + d.asField().declaringType().getQualifiedName() + "." + f.getNameAsString();
                } catch (RuntimeException x) {
                    return null;
                }
            }
            return null;
        }
        if (e instanceof MethodCallExpr m) {
            String key = graph.resolve(m);
            return key == null ? null : "r:" + key;
        }
        if (e instanceof ArrayAccessExpr a) {
            String s = slotOf(a.getName());
            return s == null ? null : s + "[]";
        }
        return null;
    }

    /**
     * The JDK methods that answer {@code null}: a {@code Function} among them, as the engine's lookups are
     * ({@code GameWorld.account}), which answer null for what they do not find.
     */
    static boolean nullAnswer(String key) {
        return key.startsWith("java.util.function.Function.apply(") || key.startsWith("java.util.Map.get(") || key.startsWith("java.util.HashMap.get(")
                || key.startsWith("java.util.Map.remove(") || key.startsWith("java.util.HashMap.remove(")
                || key.startsWith("java.util.Map.put(") || key.startsWith("java.util.HashMap.put(")
                || key.startsWith("java.lang.Throwable.getMessage(")
                || key.startsWith("java.util.concurrent.atomic.AtomicReference.get(");
    }

    private void flow(Expression e, String to) {
        if (to == null || e == null) {
            return;
        }
        if (e instanceof NullLiteralExpr) {
            seed(to);
        } else if (e instanceof EnclosedExpr p) {
            flow(p.getInner(), to);
        } else if (e instanceof CastExpr c) {
            flow(c.getExpression(), to);
        } else if (e instanceof ConditionalExpr c) {
            flow(c.getThenExpr(), to);
            flow(c.getElseExpr(), to);
        } else if (e instanceof AssignExpr a) {
            flow(a.getValue(), to);
        } else if (e instanceof com.github.javaparser.ast.expr.SwitchExpr s) {
            for (com.github.javaparser.ast.stmt.SwitchEntry entry : s.getEntries()) {
                if (entry.getType() == com.github.javaparser.ast.stmt.SwitchEntry.Type.EXPRESSION && entry.getStatement(0) instanceof com.github.javaparser.ast.stmt.ExpressionStmt es) {
                    flow(es.getExpression(), to);
                }
            }
        } else if (e instanceof ArrayCreationExpr a) {
            if (a.getInitializer().isPresent()) {
                flow(a.getInitializer().get(), to);
            } else if (!a.getElementType().isPrimitiveType() && a.getLevels().size() == 1) {
                seed(to + "[]");
            }
        } else if (e instanceof ArrayInitializerExpr a) {
            for (Expression v : a.getValues()) {
                flow(v, to + "[]");
            }
        } else {
            if (e instanceof MethodCallExpr m) {
                String key = graph.resolve(m);
                if (key != null && nullAnswer(key)) {
                    seed(to);
                }
            }
            String from = slotOf(e);
            edge(from, to);
            if (from != null) {
                both(from + "[]", to + "[]");
            }
        }
    }

    private void nullness() {
        List<CompilationUnit> all = new ArrayList<>(src.coreUnits.values());
        all.addAll(pluginUnits.values());
        for (CompilationUnit cu : all) {
            for (FieldDeclaration f : cu.findAll(FieldDeclaration.class)) {
                Node cls = classOf(f);
                for (VariableDeclarator v : f.getVariables()) {
                    String slot = "f:" + classKey(cls) + "." + v.getNameAsString();
                    if (v.getInitializer().isPresent()) {
                        flow(v.getInitializer().get(), slot);
                    } else if (!v.getType().isPrimitiveType() && !f.isFinal()) {
                        seed(slot);
                    }
                }
            }
            for (VariableDeclarationExpr d : cu.findAll(VariableDeclarationExpr.class)) {
                for (VariableDeclarator v : d.getVariables()) {
                    if (v.getInitializer().isPresent()) {
                        Local l = localOf(callableOf(d), v);
                        flow(v.getInitializer().get(), l == null ? null : l.slot());
                    }
                }
            }
            for (AssignExpr a : cu.findAll(AssignExpr.class)) {
                flow(a.getValue(), slotOf(a.getTarget()));
                Expression t = a.getTarget();
                String field = t instanceof NameExpr || t instanceof FieldAccessExpr ? slotOf(t) : null;
                if (field != null && field.startsWith("f:") && !(callableOf(a) instanceof FieldDeclaration)) {
                    Node c = callableOf(a);
                    boolean ownInit = (c instanceof ConstructorDeclaration || c instanceof InitializerDeclaration)
                            && field.startsWith("f:" + classKey(classOf(c)) + ".");
                    if (!ownInit) {
                        assignedFields.add(field.substring(2));
                    }
                }
            }
            for (com.github.javaparser.ast.expr.UnaryExpr u : cu.findAll(com.github.javaparser.ast.expr.UnaryExpr.class)) {
                if (u.getOperator().isPostfix() || u.getOperator() == com.github.javaparser.ast.expr.UnaryExpr.Operator.PREFIX_INCREMENT
                        || u.getOperator() == com.github.javaparser.ast.expr.UnaryExpr.Operator.PREFIX_DECREMENT) {
                    String field = slotOf(u.getExpression());
                    if (field != null && field.startsWith("f:")) {
                        assignedFields.add(field.substring(2));
                    }
                }
            }
            for (ReturnStmt r : cu.findAll(ReturnStmt.class)) {
                if (r.getExpression().isPresent() && returnsFrom(r) instanceof MethodDeclaration m) {
                    String key = CallGraph.key(m);
                    flow(r.getExpression().get(), key == null ? null : "r:" + key);
                }
            }
            for (MethodCallExpr c : cu.findAll(MethodCallExpr.class)) {
                arguments(graph.resolve(c), c.getArguments(), method(c));
            }
            for (ObjectCreationExpr c : cu.findAll(ObjectCreationExpr.class)) {
                arguments(graph.resolve(c), c.getArguments(), constructor(c));
            }
            for (BinaryExpr b : cu.findAll(BinaryExpr.class)) {
                if (b.getOperator() == BinaryExpr.Operator.EQUALS || b.getOperator() == BinaryExpr.Operator.NOT_EQUALS) {
                    if (b.getRight() instanceof NullLiteralExpr) {
                        seed(slotOf(b.getLeft()));
                    } else if (b.getLeft() instanceof NullLiteralExpr) {
                        seed(slotOf(b.getRight()));
                    }
                }
            }
        }
        for (Map.Entry<String, List<String>> e : overridden.entrySet()) {
            String own = e.getKey();
            int params = paramCount(own);
            for (String base : e.getValue()) {
                both("r:" + own, "r:" + base);
                both("r:" + own + "[]", "r:" + base + "[]");
                for (int i = 0; i < params; i++) {
                    both("p:" + own + "#" + i, "p:" + base + "#" + i);
                    both("p:" + own + "#" + i + "[]", "p:" + base + "#" + i + "[]");
                }
                if (base.startsWith(TRIGGERS)) {
                    for (int i = 0; i < params; i++) {
                        fixedNonNull.add("p:" + own + "#" + i);
                        fixedNonNull.add("p:" + base + "#" + i);
                    }
                }
            }
        }
        // A primitive is never null: a null that reaches one is unboxed, and thrown, where it is handed over.
        for (CompilationUnit cu : all) {
            for (CallableDeclaration<?> cd : cu.findAll(CallableDeclaration.class)) {
                String key = CallGraph.key(cd);
                if (key == null) {
                    continue;
                }
                for (int i = 0; i < cd.getParameters().size(); i++) {
                    com.github.javaparser.ast.type.Type pt = cd.getParameter(i).getType();
                    if (pt.isPrimitiveType() && !cd.getParameter(i).isVarArgs()) {
                        fixedNonNull.add("p:" + key + "#" + i);
                    }
                    if (pt.getElementType().isPrimitiveType() && (pt.isArrayType() || cd.getParameter(i).isVarArgs())) {
                        fixedNonNull.add("p:" + key + "#" + i + "[]");
                    }
                }
                if (cd instanceof MethodDeclaration md && md.getType().isPrimitiveType()) {
                    fixedNonNull.add("r:" + key);
                }
                if (cd instanceof MethodDeclaration md && md.getType().isArrayType() && md.getType().getElementType().isPrimitiveType()) {
                    fixedNonNull.add("r:" + key + "[]");
                }
            }
            for (FieldDeclaration f : cu.findAll(FieldDeclaration.class)) {
                for (VariableDeclarator v : f.getVariables()) {
                    if (v.getType().isPrimitiveType()) {
                        fixedNonNull.add("f:" + classKey(classOf(f)) + "." + v.getNameAsString());
                    }
                    if (v.getType().isArrayType() && v.getType().getElementType().isPrimitiveType()) {
                        fixedNonNull.add("f:" + classKey(classOf(f)) + "." + v.getNameAsString() + "[]");
                    }
                }
            }
            for (VariableDeclarationExpr d : cu.findAll(VariableDeclarationExpr.class)) {
                for (VariableDeclarator v : d.getVariables()) {
                    Local l = localOf(callableOf(d), v);
                    if (v.getType().isPrimitiveType() && l != null) {
                        fixedNonNull.add(l.slot());
                    }
                    if (v.getType().isArrayType() && v.getType().getElementType().isPrimitiveType() && l != null) {
                        fixedNonNull.add(l.slot() + "[]");
                    }
                }
            }
        }
        nullable.removeAll(fixedNonNull);
        // Seeds in order, so the path -Dfastrsc.rustport.why names is the same each run.
        Deque<String> todo = new ArrayDeque<>(new java.util.TreeSet<>(nullable));
        Map<String, String> from = new HashMap<>();
        while (!todo.isEmpty()) {
            String s = todo.removeFirst();
            for (String t : new java.util.TreeSet<>(nullEdges.getOrDefault(s, Set.of()))) {
                if (!fixedNonNull.contains(t) && nullable.add(t)) {
                    from.put(t, s);
                    todo.addLast(t);
                }
            }
        }
        // Why a slot may hold null: each slot whose name contains the property's text, with the path from a null to it.
        String why = System.getProperty("fastrsc.rustport.why");
        if (why != null) {
            for (String slot : new java.util.TreeSet<>(nullable)) {
                if (slot.contains(why)) {
                    StringBuilder path = new StringBuilder(slot);
                    for (String at = from.get(slot); at != null; at = from.get(at)) {
                        path.append("\n    <- ").append(at);
                    }
                    System.err.println(path);
                }
            }
        }
    }

    static int paramCount(String key) {
        String inside = key.substring(key.indexOf('(') + 1, key.lastIndexOf(')'));
        if (inside.isBlank()) {
            return 0;
        }
        int depth = 0;
        int n = 1;
        for (char c : inside.toCharArray()) {
            if (c == '<') {
                depth++;
            } else if (c == '>') {
                depth--;
            } else if (c == ',' && depth == 0) {
                n++;
            }
        }
        return n;
    }

    /** The method a {@code return} leaves, or the lambda it is in. */
    static Node returnsFrom(Node r) {
        for (Node p = r.getParentNode().orElse(null); p != null; p = p.getParentNode().orElse(null)) {
            if (p instanceof LambdaExpr || p instanceof CallableDeclaration || p instanceof InitializerDeclaration) {
                return p;
            }
        }
        return null;
    }

    private void arguments(String key, List<Expression> args, ResolvedMethodLikeDeclaration decl) {
        if (key == null || decl == null) {
            return;
        }
        int n = decl.getNumberOfParams();
        boolean variadic = n > 0 && decl.getParam(n - 1).isVariadic();
        for (int i = 0; i < args.size(); i++) {
            if (variadic && i >= n - 1) {
                boolean spread = args.size() != n || !isArray(typeOf(args.get(i)));
                flow(args.get(i), "p:" + key + "#" + (n - 1) + (spread ? "[]" : ""));
            } else if (i < n) {
                flow(args.get(i), "p:" + key + "#" + i);
            }
        }
    }

    static boolean isArray(ResolvedType t) {
        return t != null && t.isArray();
    }

    boolean isNullable(String slot) {
        return slot != null && nullable.contains(slot);
    }

    boolean isFixedNonNull(String slot) {
        return slot != null && fixedNonNull.contains(slot);
    }

    // ---- waiting

    private void waiting() {
        async.addAll(graph.waits);
        for (String key : graph.declared.keySet()) {
            String trigger = triggerOf(key);
            if (trigger != null) {
                String name = nameOf(key);
                if (name.startsWith("on")) {
                    async.add(key);
                } else {
                    syncOnly.add(key);
                }
            }
        }
        boolean changed = true;
        while (changed) {
            changed = false;
            for (Map.Entry<String, List<String>> e : overridden.entrySet()) {
                for (String base : e.getValue()) {
                    if (async.contains(base) && !syncOnly.contains(e.getKey()) && async.add(e.getKey())) {
                        changed = true;
                    }
                }
            }
        }
        async.removeAll(syncOnly);
        // The cycles among async translated methods: Tarjan's components, iteratively.
        List<String> nodes = new ArrayList<>();
        for (String k : async) {
            if (graph.declared.containsKey(k) && isTranslated(typeOfDeclared(k))) {
                nodes.add(k);
            }
        }
        nodes.sort(Comparator.naturalOrder());
        Map<String, Integer> index = new HashMap<>();
        Map<String, Integer> low = new HashMap<>();
        Deque<String> stack = new ArrayDeque<>();
        Set<String> onStack = new HashSet<>();
        Set<String> in = new HashSet<>(nodes);
        int[] counter = {0};
        int[] components = {0};
        for (String root : nodes) {
            if (index.containsKey(root)) {
                continue;
            }
            Deque<Object[]> work = new ArrayDeque<>();
            work.push(new Object[] {root, null});
            while (!work.isEmpty()) {
                Object[] frame = work.peek();
                String v = (String) frame[0];
                if (frame[1] == null) {
                    index.put(v, counter[0]);
                    low.put(v, counter[0]++);
                    stack.push(v);
                    onStack.add(v);
                    List<String> next = new ArrayList<>();
                    for (String w : graph.callees.getOrDefault(v, Set.of())) {
                        if (in.contains(w)) {
                            next.add(w);
                        }
                    }
                    next.sort(Comparator.naturalOrder());
                    frame[1] = next.iterator();
                }
                @SuppressWarnings("unchecked")
                java.util.Iterator<String> it = (java.util.Iterator<String>) frame[1];
                boolean descended = false;
                while (it.hasNext()) {
                    String w = it.next();
                    if (!index.containsKey(w)) {
                        work.push(new Object[] {w, null});
                        descended = true;
                        break;
                    } else if (onStack.contains(w)) {
                        low.put(v, Math.min(low.get(v), index.get(w)));
                    }
                }
                if (descended) {
                    continue;
                }
                work.pop();
                if (!work.isEmpty()) {
                    String parent = (String) work.peek()[0];
                    low.put(parent, Math.min(low.get(parent), low.get(v)));
                }
                if (low.get(v).equals(index.get(v))) {
                    List<String> component = new ArrayList<>();
                    String w;
                    do {
                        w = stack.pop();
                        onStack.remove(w);
                        component.add(w);
                    } while (!w.equals(v));
                    boolean self = graph.callees.getOrDefault(v, Set.of()).contains(v);
                    if (component.size() > 1 || self) {
                        components[0]++;
                        for (String c : component) {
                            cycle.put(c, components[0]);
                        }
                    }
                }
            }
        }
    }

    private String typeOfDeclared(String key) {
        CallableDeclaration<?> d = graph.declared.get(key);
        Node cls = d == null ? null : classOf(d);
        while (cls instanceof ObjectCreationExpr) {
            cls = classOf(cls);
        }
        return cls instanceof TypeDeclaration<?> t ? t.getFullyQualifiedName().orElse(null) : null;
    }

    /** Whether a call from {@code caller} to {@code callee} must box its future: both wait, in one cycle. */
    boolean boxes(String caller, String callee) {
        Integer a = cycle.get(caller);
        return a != null && a.equals(cycle.get(callee));
    }
}
