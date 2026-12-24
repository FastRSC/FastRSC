package fastrsc.tools.content;

import com.github.javaparser.ast.body.EnumDeclaration;
import com.github.javaparser.ast.body.FieldDeclaration;
import com.github.javaparser.ast.body.MethodDeclaration;
import com.github.javaparser.ast.body.TypeDeclaration;
import com.github.javaparser.ast.body.VariableDeclarator;
import com.github.javaparser.ast.expr.Expression;
import com.github.javaparser.resolution.declarations.ResolvedConstructorDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedMethodDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedMethodLikeDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedReferenceTypeDeclaration;
import com.github.javaparser.resolution.types.ResolvedReferenceType;
import com.github.javaparser.resolution.types.ResolvedType;
import fastrsc.tools.content.RustTypes.Imports;
import fastrsc.tools.content.RustTypes.Kind;
import fastrsc.tools.content.RustTypes.Ty;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;

/**
 * The content API's Rust side: a signature for every member the translated code uses of a type it does not
 * translate, written as a module per Java file. The bodies answer "not built"; the engine fills them in.
 */
final class RustFacade {

    /** A used method or constructor, attached to the type it is called on. */
    record Stub(String owner, String rust, String key, ResolvedMethodLikeDeclaration decl, boolean isStatic, boolean hooked) {}

    /** A used field: read through a getter, written through a setter. */
    record FieldStub(String owner, String name, Ty type, boolean isStatic, String slot, boolean[] written) {}

    /** Facade methods ported by hand in the crate's {@code pure} module, by Java signature. */
    static final Map<String, String> PORTED = Map.of(
            RustModel.API + "plugins.Functions.calcDelay(java.lang.String)", "crate::pure::calc_delay",
            RustModel.API + "plugins.Functions.delay(fastrsc.content.runtime.Script, int)", "crate::pure::delay",
            RustModel.API + "plugins.Functions.delay(fastrsc.content.runtime.Script)", "crate::pure::delay_one",
            RustModel.API + "plugins.RuneScript.delay(fastrsc.content.runtime.Script, int)", "crate::pure::delay",
            RustModel.API + "util.rsc.DataConversions.inArray(int[], int)", "crate::pure::in_array",
            RustModel.API + "util.rsc.DataConversions.roundUp(double)", "crate::pure::round_up",
            RustModel.API + "util.rsc.DataConversions.hashToUsername(long)", "crate::pure::hash_to_username",
            RustModel.API + "util.rsc.DataConversions.parseBoolean(java.lang.String)", "crate::pure::parse_boolean");

    /**
     * The facade members written by hand under {@code rust/content-api/src/eng}, each as its module path under
     * {@code eng} and the function's name ({@code api::plugins::functions::npcsay}): a signature whose module has one
     * of its name calls it, a method's under its type's name in snake case and the method's
     * ({@code player_message}), with the receiver after the context.
     */
    static Set<String> built = Set.of();

    /** {@link #built} of the hand-written modules under {@code eng}: every {@code pub fn} at a line's start. */
    static Set<String> scanBuilt(Path eng) throws IOException {
        Set<String> out = new TreeSet<>();
        if (!Files.isDirectory(eng)) {
            return out;
        }
        java.util.regex.Pattern fn = java.util.regex.Pattern.compile("^pub (?:async )?fn (\\w+)");
        try (java.util.stream.Stream<Path> files = Files.walk(eng)) {
            for (Path f : (Iterable<Path>) files.filter(x -> x.toString().endsWith(".rs"))::iterator) {
                String module = eng.relativize(f).toString().replace(".rs", "").replace('/', ':').replace(":", "::");
                if (module.endsWith("::mod")) {
                    module = module.substring(0, module.length() - "::mod".length());
                }
                for (String line : Files.readAllLines(f)) {
                    java.util.regex.Matcher x = fn.matcher(line);
                    if (x.find()) {
                        out.add(module + "::" + x.group(1));
                    }
                }
            }
        }
        return out;
    }

    /** The members {@link #built} named that no signature called: a hand-written function nothing reaches. */
    final Set<String> forwarded = new TreeSet<>();
    /** Each member with no body yet, as the report lists it: its Java name and the call sites the plugins have of it. */
    final Map<String, Integer> notBuilt = new TreeMap<>();

    private final RustModel m;
    private final RustTypes types;
    final Map<String, Map<String, Stub>> methods = new TreeMap<>();
    final Map<String, Map<String, FieldStub>> fields = new TreeMap<>();
    /** The methods anonymous classes override, by the class they extend. */
    final Map<String, Map<String, Stub>> hooks = new TreeMap<>();
    final Set<String> usedTypes = new TreeSet<>();
    final Set<String> upcasts = new TreeSet<>();
    private final Map<String, Map<String, String>> names = new HashMap<>();
    private final Map<String, Map<String, String>> constructorNames = new HashMap<>();
    /** The text of each translated core file, by its module path. */
    final Map<String, String> translated = new TreeMap<>();

    RustFacade(RustModel m, RustTypes types) {
        this.m = m;
        this.types = types;
        types.used = this::type;
    }

    void type(String qn) {
        if (!m.isTranslated(qn) && !qn.startsWith(RustModel.PLUGINS)) {
            usedTypes.add(qn);
        }
    }

    // ---- names

    private static String shortType(String described) {
        String t = described.trim();
        boolean many = t.endsWith("[]") || t.endsWith("...");
        t = t.replace("[]", "").replace("...", "");
        int generic = t.indexOf('<');
        if (generic >= 0) {
            t = t.substring(0, generic);
        }
        String simple = t.substring(t.lastIndexOf('.') + 1);
        String s = switch (simple) {
            case "int", "Integer" -> "i32";
            case "long", "Long" -> "i64";
            case "boolean", "Boolean" -> "bool";
            case "double", "Double" -> "f64";
            case "String", "CharSequence" -> "str";
            default -> RustNames.snake(simple).replaceAll("_$", "");
        };
        return many ? s + "s" : s;
    }

    private static String suffix(ResolvedMethodLikeDeclaration d) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < d.getNumberOfParams(); i++) {
            String t = d.getParam(i).describeType();
            if (t.equals(RustModel.SCRIPT)) {
                continue;
            }
            b.append('_').append(shortType(t + (d.getParam(i).isVariadic() ? "..." : "")));
        }
        return b.length() == 0 ? "_none" : b.toString();
    }

    private static int arity(ResolvedMethodLikeDeclaration d) {
        return d.getNumberOfParams();
    }

    /** How often the translated Java calls each method and constructor, by qualified signature: RustPort counts. */
    final Map<String, Integer> calls = new HashMap<>();

    private int called(ResolvedMethodLikeDeclaration d) {
        try {
            return calls.getOrDefault(d.getQualifiedSignature(), 0);
        } catch (RuntimeException | StackOverflowError e) {
            return 0;
        }
    }

    /**
     * Each method a type declares or inherits, by signature, with its Rust name: an override has its base's. Of the
     * overloads of one name the one the plugins call most has the plain name, the others their parameter types after it.
     */
    Map<String, String> namesOf(ResolvedReferenceTypeDeclaration t) {
        String qn = t.getQualifiedName() + (t.isAnonymousClass() ? "#" + System.identityHashCode(t) : "");
        Map<String, String> known = names.get(qn);
        if (known != null) {
            return known;
        }
        Map<String, String> map = new LinkedHashMap<>();
        names.put(qn, map);
        try {
            for (ResolvedReferenceType a : t.getAncestors(true)) {
                if (a.getTypeDeclaration().isPresent() && !a.getQualifiedName().equals("java.lang.Object")) {
                    namesOf(a.getTypeDeclaration().get()).forEach(map::putIfAbsent);
                }
            }
        } catch (RuntimeException | StackOverflowError e) {
            // Ancestors that do not resolve give no names.
        }
        List<ResolvedMethodDeclaration> own = new ArrayList<>();
        try {
            own.addAll(t.getDeclaredMethods());
        } catch (RuntimeException | StackOverflowError e) {
            return map;
        }
        own.sort(Comparator.comparing((ResolvedMethodDeclaration d) -> d.getName()).thenComparingInt(d -> -called(d)).thenComparingInt(RustFacade::arity)
                .thenComparing(RustFacade::signature));
        Set<String> taken = new TreeSet<>(map.values());
        for (ResolvedMethodDeclaration d : own) {
            String sig = signature(d);
            if (map.containsKey(sig)) {
                continue;
            }
            String name = RustNames.snake(d.getName());
            if (taken.contains(name)) {
                name = name + suffix(d);
            }
            while (taken.contains(name)) {
                name = name + "_";
            }
            taken.add(name);
            map.put(sig, name);
        }
        return map;
    }

    static String signature(ResolvedMethodLikeDeclaration d) {
        try {
            return d.getSignature();
        } catch (RuntimeException e) {
            return d.getName() + "/" + d.getNumberOfParams();
        }
    }

    /** A method's Rust name. */
    String name(ResolvedMethodDeclaration d) {
        String n = namesOf(d.declaringType()).get(signature(d));
        return n != null ? n : RustNames.snake(d.getName());
    }

    /** A constructor's Rust name: {@code new} for the one the plugins call most, the parameter types after it for the others. */
    String constructorName(ResolvedConstructorDeclaration d) {
        ResolvedReferenceTypeDeclaration t = d.declaringType();
        Map<String, String> map = constructorNames.computeIfAbsent(t.getQualifiedName(), k -> {
            Map<String, String> made = new HashMap<>();
            List<ResolvedConstructorDeclaration> all = new ArrayList<>(t.getConstructors());
            all.sort(Comparator.comparingInt((ResolvedConstructorDeclaration c) -> -called(c)).thenComparingInt(RustFacade::arity).thenComparing(RustFacade::signature));
            Set<String> taken = new TreeSet<>();
            for (ResolvedConstructorDeclaration c : all) {
                String name = taken.isEmpty() ? "new" : "new" + suffix(c);
                while (!taken.add(name)) {
                    name = name + "_";
                }
                made.put(signature(c), name);
            }
            return made;
        });
        return map.getOrDefault(signature(d), "new");
    }

    // ---- uses

    /** Records a call of {@code d} on a value of type {@code owner}, and answers its Rust name. */
    String method(String owner, ResolvedMethodDeclaration d) {
        String rust = name(d);
        type(owner);
        methods.computeIfAbsent(owner, k -> new TreeMap<>()).putIfAbsent(rust, new Stub(owner, rust, d.getQualifiedSignature(), d, d.isStatic(), false));
        return rust;
    }

    String constructor(ResolvedConstructorDeclaration d, boolean hooked) {
        String owner = d.declaringType().getQualifiedName();
        String rust = constructorName(d) + (hooked ? "_with" : "");
        type(owner);
        methods.computeIfAbsent(owner, k -> new TreeMap<>()).putIfAbsent(rust, new Stub(owner, rust, d.getQualifiedSignature(), d, true, hooked));
        return rust;
    }

    /** Records that an anonymous class of {@code base} overrides {@code d}. */
    String hook(String base, ResolvedMethodDeclaration d) {
        String rust = name(d);
        type(base);
        hooks.computeIfAbsent(base, k -> new TreeMap<>()).putIfAbsent(rust, new Stub(base, rust, d.getQualifiedSignature(), d, false, true));
        return rust;
    }

    /** Records a read ({@code write} false) or a write of a field, and answers the accessor's name. */
    String field(String owner, String name, Ty type, boolean isStatic, String slot, boolean write) {
        type(owner);
        FieldStub f = fields.computeIfAbsent(owner, k -> new TreeMap<>())
                .computeIfAbsent(name, k -> new FieldStub(owner, name, type, isStatic, slot, new boolean[1]));
        if (write) {
            f.written()[0] = true;
        }
        String snake = RustNames.snake(name.equals(name.toUpperCase(java.util.Locale.ROOT)) ? name.toLowerCase(java.util.Locale.ROOT) : name);
        Map<String, Stub> taken = methods.getOrDefault(owner, Map.of());
        if (taken.containsKey(snake) || declaresMethodNamed(owner, snake)) {
            snake = snake + "_field";
        }
        return write ? "set_" + snake : snake;
    }

    private boolean declaresMethodNamed(String owner, String snake) {
        TypeDeclaration<?> t = m.typeDecls.get(owner);
        return t != null && t.getMethods().stream().anyMatch(x -> RustNames.snake(x.getNameAsString()).equals(snake));
    }

    /** A static final field of a parsed core type whose initializer is a literal: a Rust constant's text, else null. */
    String constantOf(String owner, String name) {
        TypeDeclaration<?> t = m.typeDecls.get(owner);
        if (t == null) {
            return null;
        }
        for (FieldDeclaration f : t.getFields()) {
            if (!f.isStatic() || !(f.isFinal() || t instanceof com.github.javaparser.ast.body.ClassOrInterfaceDeclaration c && c.isInterface())) {
                continue;
            }
            for (VariableDeclarator v : f.getVariables()) {
                if (v.getNameAsString().equals(name) && v.getInitializer().isPresent()) {
                    return literal(v.getInitializer().get());
                }
            }
        }
        return null;
    }

    private Ty declaredType(String owner, String name) {
        TypeDeclaration<?> t = m.typeDecls.get(owner);
        if (t != null) {
            for (FieldDeclaration f : t.getFields()) {
                for (VariableDeclarator v : f.getVariables()) {
                    if (v.getNameAsString().equals(name)) {
                        return types.of(RustModel.resolve(v.getType()));
                    }
                }
            }
        }
        return RustTypes.UNKNOWN;
    }

    static String literal(Expression e) {
        if (e.isIntegerLiteralExpr()) {
            return e.asIntegerLiteralExpr().getValue().replace("_", "");
        }
        if (e.isLongLiteralExpr()) {
            return e.asLongLiteralExpr().getValue().replaceAll("[lL_]", "");
        }
        if (e.isBooleanLiteralExpr()) {
            return String.valueOf(e.asBooleanLiteralExpr().getValue());
        }
        if (e.isStringLiteralExpr()) {
            return RustNames.literal(e.asStringLiteralExpr().asString());
        }
        if (e.isDoubleLiteralExpr()) {
            String v = e.asDoubleLiteralExpr().getValue().replaceAll("[dDfF_]$", "");
            return v.contains(".") || v.contains("e") || v.contains("E") ? v : v + ".0";
        }
        if (e.isUnaryExpr() && e.asUnaryExpr().getOperator() == com.github.javaparser.ast.expr.UnaryExpr.Operator.MINUS) {
            String inner = literal(e.asUnaryExpr().getExpression());
            return inner == null ? null : "-" + inner;
        }
        return null;
    }

    void upcast(String sub, String sup) {
        type(sub);
        type(sup);
        upcasts.add(sub + ">" + sup);
    }

    // ---- writing

    private String signatureOf(Stub s, Imports imp, boolean trait, boolean self) {
        ResolvedMethodLikeDeclaration d = s.decl();
        boolean async = m.async.contains(s.key());
        StringBuilder params = new StringBuilder();
        Set<String> generics = new LinkedHashSet<>();
        List<String> callables = new ArrayList<>();
        int fn = 0;
        for (int i = 0; i < d.getNumberOfParams(); i++) {
            ResolvedType pt = d.getParam(i).getType();
            if (pt.describe().equals(RustModel.SCRIPT)) {
                continue;
            }
            Ty t = types.of(pt);
            String slot = "p:" + s.key() + "#" + i;
            String name = "_" + RustNames.snake(d.getParam(i).getName() == null ? "a" + i : d.getParam(i).getName());
            String text;
            if (d.getParam(i).isVariadic() && t.is(Kind.ARR)) {
                Ty e = t.arg(0);
                text = e.is(Kind.STRING) && !m.isNullable(slot + "[]") ? "&[impl AsRef<str>]"
                        : e.is(Kind.STRING) && !trait ? "&[impl NullableStr]"
                        : "&[" + generic(e, m.isNullable(slot + "[]"), false, imp, generics, trait) + "]";
            } else if (t.is(Kind.FN) || t.is(Kind.OBJECT)) {
                text = t.is(Kind.OBJECT) ? "Obj" : trait ? "Obj" : s.owner().startsWith("fastrsc.content.api.") ? callable(t, fn, imp, callables) : "impl Sized + 'static";
                fn++;
            } else {
                text = generic(t, m.isNullable(slot), m.isNullable(slot + "[]"), imp, generics, trait);
                if (!trait && t.is(Kind.STRING)) {
                    text = m.isNullable(slot) ? "Option<&str>" : "&str";
                }
            }
            params.append(", ").append(name).append(": ").append(text);
        }
        Ty ret = d instanceof ResolvedMethodDeclaration md ? types.of(md.getReturnType()) : new Ty(Kind.HANDLE, null, s.owner(), List.of());
        String retText = d instanceof ResolvedMethodDeclaration ? generic(ret, m.isNullable("r:" + s.key()), m.isNullable("r:" + s.key() + "[]"), imp, generics, trait)
                : types.render(ret, false, false, imp, "api", false);
        // A type variable of a model member (an attribute's) is what an erased cast of an Object gives (handle.rs, FromObj);
        // another's value is held and handed back, as a Java reference is.
        String bound = s.owner().startsWith("fastrsc.content.api.model.") ? ": crate::handle::FromObj" : ": Clone + 'static";
        // A library map's key is hashed as Java hashes it.
        boolean libraryMap = s.owner().equals("java.util.Collections");
        List<String> declared = new ArrayList<>(
                generics.stream().map(v -> v + (libraryMap && v.equals("K") ? ": fastrsc_java::JavaHash + Clone + 'static" : bound)).toList());
        declared.addAll(callables);
        String g = declared.isEmpty() ? "" : "<" + String.join(", ", declared) + ">";
        String receiver = self ? (trait ? "&self, " : "self, ") : "";
        if (trait && async) {
            return "fn " + s.rust() + "<'a>(&'a self, cx: &'a Cx" + params + ") -> ScriptFuture<'a, " + retText + ">";
        }
        return (async ? "async fn " : "fn ") + s.rust() + g + "(" + receiver + "cx: &Cx" + params + ") -> Result<" + retText + ">";
    }

    /**
     * A functional parameter's type. A {@code Runnable} and a {@code Callable} of a handle are the closure a kept lambda
     * is written as (RustEmit.closure): its context in, the block's value out, which a lambda that can return null
     * gives as an {@code Option} and another as itself. A {@code Consumer} of a known type is the closure of its context and
     * its value, the lambda's parameter as RustEmit writes it. Any other interface's is opaque until a body takes one, and so is
     * a library class's parameter, which a class that implements the interface is handed to.
     */
    private String callable(Ty t, int n, Imports imp, List<String> callables) {
        if ("java.lang.Runnable".equals(t.qn())) {
            return "impl Fn(&Cx) -> Result<()> + 'static";
        }
        if ("java.util.concurrent.Callable".equals(t.qn()) && t.args().size() == 1 && t.arg(0).is(Kind.HANDLE)) {
            String r = "R" + n;
            callables.add(r + ": Into<Option<" + types.render(t.arg(0), false, false, imp, "api", false) + ">>");
            return "impl Fn(&Cx) -> Result<" + r + "> + 'static";
        }
        if ("java.util.function.Consumer".equals(t.qn()) && t.args().size() == 1 && !t.arg(0).is(Kind.UNKNOWN)
                && !t.arg(0).is(Kind.OBJECT) && !t.arg(0).is(Kind.TYPEVAR)) {
            // As a kept lambda's parameter is written (RustEmit.closure): its type, never null.
            return "impl Fn(&Cx, " + types.render(t.arg(0), false, false, imp, "api", false) + ") -> Result<()> + 'static";
        }
        return "impl Sized + 'static";
    }

    private String generic(Ty t, boolean nullable, boolean elems, Imports imp, Set<String> generics, boolean trait) {
        collectVars(t, generics);
        return types.render(t, nullable, elems, imp, "api", false);
    }

    private static void collectVars(Ty t, Set<String> generics) {
        if (t.is(Kind.TYPEVAR)) {
            generics.add(t.name());
        }
        for (Ty a : t.args()) {
            collectVars(a, generics);
        }
    }

    private static String simple(String qn) {
        return qn.substring(qn.lastIndexOf('.') + 1);
    }

    private String body(Stub s) {
        String ported = PORTED.get(s.key());
        if (ported != null) {
            StringBuilder args = new StringBuilder("cx");
            ResolvedMethodLikeDeclaration d = s.decl();
            for (int i = 0; i < d.getNumberOfParams(); i++) {
                if (!d.getParam(i).describeType().equals(RustModel.SCRIPT)) {
                    Ty t = types.of(d.getParam(i).getType());
                    String name = "_" + RustNames.snake(d.getParam(i).getName());
                    String value = m.isNullable("p:" + s.key() + "#" + i) ? "nn(&" + name + ")?" : name;
                    args.append(", ").append(t.is(Kind.PRIM) || t.is(Kind.STRING) ? value : "&" + value);
                }
            }
            return ported + "(" + args + ")" + (m.async.contains(s.key()) ? ".await" : "");
        }
        String hand = handWritten(s.owner(), s.isStatic() && s.decl() instanceof ResolvedMethodDeclaration, s.rust());
        if (hand != null) {
            StringBuilder args = new StringBuilder("cx");
            if (!s.isStatic()) {
                args.append(", self");
            }
            ResolvedMethodLikeDeclaration d = s.decl();
            for (int i = 0; i < d.getNumberOfParams(); i++) {
                if (!d.getParam(i).getType().describe().equals(RustModel.SCRIPT)) {
                    args.append(", _").append(RustNames.snake(d.getParam(i).getName() == null ? "a" + i : d.getParam(i).getName()));
                }
            }
            if (s.hooked()) {
                args.append(", _hooks");
            }
            return hand + "(" + args + ")" + (m.async.contains(s.key()) ? ".await" : "");
        }
        notBuilt.merge(simple(s.owner()) + "." + s.decl().getName(), calls.getOrDefault(s.key(), 0), Integer::sum);
        return "Err(Fault::not_built(" + RustNames.literal(simple(s.owner()) + "." + s.decl().getName()) + "))";
    }

    /**
     * The hand-written function of a member ({@link #built}), as a path; null for one not written. {@code free} is a
     * static method, which is a function of its type's module under its own name wherever its type is declared.
     */
    private String handWritten(String owner, boolean free, String rust) {
        String module = types.module(owner);
        String name = free ? rust : RustNames.snake(types.rustName(owner)) + "_" + rust;
        if (!built.contains(module + "::" + name)) {
            return null;
        }
        forwarded.add(module + "::" + name);
        return "crate::eng::" + module + "::" + name;
    }

    /** One type's definition and its used members. */
    private String typeText(String qn, Imports imp) {
        StringBuilder b = new StringBuilder();
        String name = types.rustName(qn);
        boolean top = types.topLevel(qn).equals(qn);
        TypeDeclaration<?> ast = m.typeDecls.get(qn);
        ResolvedReferenceTypeDeclaration decl = null;
        try {
            decl = m.src.types.solveType(qn);
        } catch (RuntimeException | StackOverflowError e) {
            // A type the solver cannot find again is a plain handle.
        }
        boolean isEnum = decl != null && decl.isEnum();
        boolean isTrait = RustModel.isTrigger(qn) || m.traitTypes.contains(qn);
        Map<String, Stub> used = methods.getOrDefault(qn, Map.of());
        Map<String, FieldStub> usedFields = fields.getOrDefault(qn, Map.of());
        b.append("/// `").append(qn).append("`.\n");
        if (isTrait) {
            traitText(qn, name, ast, decl, imp, b);
        } else if (isEnum) {
            List<String> constants = new ArrayList<>();
            if (ast instanceof EnumDeclaration en) {
                en.getEntries().forEach(x -> constants.add(x.getNameAsString()));
            } else {
                decl.asEnum().getEnumConstants().forEach(x -> constants.add(x.getName()));
            }
            RustEmit.enumHeader(b, name, constants);
        } else {
            b.append("#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]\npub struct ").append(name).append("(pub Handle);\n");
            b.append("handle!(").append(name).append(");\n");
        }
        StringBuilder inherent = new StringBuilder();
        StringBuilder free = new StringBuilder();
        for (FieldStub f : usedFields.values()) {
            String getter = field(qn, f.name(), f.type(), f.isStatic(), f.slot(), false);
            String constant = f.isStatic() ? constantOf(qn, f.name()) : null;
            String type = types.render(f.type(), m.isNullable(f.slot()), m.isNullable(f.slot() + "[]"), imp, "api", false);
            if (constant != null && !f.written()[0]) {
                Ty declared = declaredType(qn, f.name());
                String ct = declared.is(Kind.STRING) ? "&str" : types.render(declared, false, false, imp, "api", false);
                (top ? free : inherent).append("pub const ").append(RustNames.constant(f.name())).append(": ").append(ct)
                        .append(" = ").append(constant).append(";\n");
                continue;
            }
            StringBuilder to = f.isStatic() && top ? free : inherent;
            String receiver = f.isStatic() ? "" : "self, ";
            String what = RustNames.literal(simple(qn) + "." + f.name());
            String self = f.isStatic() ? "" : ", self";
            String read = handWritten(qn, f.isStatic(), getter);
            if (read == null) {
                notBuilt.merge(simple(qn) + "." + f.name(), 0, Integer::sum);
            }
            to.append("pub fn ").append(getter).append("(").append(receiver).append("cx: &Cx) -> Result<").append(type).append("> { ")
                    .append(read != null ? read + "(cx" + self + ")" : "Err(Fault::not_built(" + what + "))").append(" }\n");
            if (f.written()[0]) {
                String write = handWritten(qn, f.isStatic(), "set_" + getter);
                to.append("pub fn set_").append(getter).append("(").append(receiver).append("cx: &Cx, _value: ").append(type)
                        .append(") -> Result<()> { ").append(write != null ? write + "(cx" + self + ", _value)" : "Err(Fault::not_built(" + what + "))")
                        .append(" }\n");
            }
        }
        for (Stub s : used.values()) {
            if (isTrait && !s.isStatic()) {
                continue;
            }
            StringBuilder to = s.isStatic() && top && s.decl() instanceof ResolvedMethodDeclaration ? free : inherent;
            String sig = signatureOf(s, imp, false, !s.isStatic());
            if (s.hooked()) {
                sig = sig.replace(") -> Result<", ", _hooks: Rc<dyn " + name + "Hooks>) -> Result<");
            }
            to.append("pub ").append(sig).append(" { ").append(body(s)).append(" }\n");
        }
        if (inherent.length() > 0 && !isTrait) {
            b.append("impl ").append(name).append(" {\n").append(inherent).append("}\n");
        } else if (inherent.length() > 0) {
            b.append("/// The constants and static members of `").append(name).append("`.\npub struct ").append(name)
                    .append("Statics;\nimpl ").append(name).append("Statics {\n").append(inherent).append("}\n");
        }
        b.append(free);
        Map<String, Stub> hooked = hooks.get(qn);
        if (hooked != null) {
            b.append("/// What an anonymous class of `").append(name).append("` overrides; `this` is the object made.\n");
            b.append("pub trait ").append(name).append("Hooks {\n");
            b.append("/// The binary name of the Java anonymous class: `getClass().getName()`.\nfn java_class(&self) -> &'static str;\n");
            for (Stub s : hooked.values()) {
                String sig = signatureOf(s, imp, true, true).replace("cx: &Cx", "cx: &Cx, this: " + name)
                        .replace("cx: &'a Cx", "cx: &'a Cx, this: " + name);
                b.append(sig).append(";\n");
            }
            b.append("}\n");
        }
        for (String pair : upcasts) {
            String[] p = pair.split(">");
            if (p[0].equals(qn)) {
                String sup = imp.ref(types.path(p[1], "api"));
                b.append("impl From<").append(name).append("> for ").append(sup).append(" { fn from(x: ").append(name)
                        .append(") -> ").append(sup).append(" { ").append(sup).append("(x.0) } }\n");
            }
        }
        return b.toString();
    }

    private void traitText(String qn, String name, TypeDeclaration<?> ast, ResolvedReferenceTypeDeclaration decl, Imports imp, StringBuilder b) {
        StringBuilder supers = new StringBuilder();
        if (decl != null) {
            try {
                for (ResolvedReferenceType a : decl.getAncestors(true)) {
                    String s = a.getQualifiedName();
                    if (RustModel.isTrigger(s) || m.traitTypes.contains(s)) {
                        supers.append(supers.length() == 0 ? ": " : " + ").append(imp.ref(types.path(s, "api")));
                        type(s);
                    }
                }
            } catch (RuntimeException | StackOverflowError e) {
                // No supertraits.
            }
        }
        b.append("pub trait ").append(name).append(supers).append(" {\n");
        if (ast != null) {
            for (MethodDeclaration md : ast.getMethods()) {
                if (md.isStatic() || md.isPrivate()) {
                    continue;
                }
                String key = CallGraph.key(md);
                if (key == null) {
                    continue;
                }
                ResolvedMethodDeclaration d = md.resolve();
                Stub s = new Stub(qn, name(d), key, d, false, false);
                md.getComment().ifPresent(c -> b.append(RustEmit.docComment(c.getContent())));
                b.append(signatureOf(s, imp, true, true));
                boolean hasBody = md.getBody().isPresent();
                if (hasBody && m.async.contains(key)) {
                    b.append(" { Box::pin(async move { Err(Fault::not_built(").append(RustNames.literal(name + "." + md.getNameAsString())).append(")) }) }\n");
                } else if (hasBody) {
                    b.append(" { Err(Fault::not_built(").append(RustNames.literal(name + "." + md.getNameAsString())).append(")) }\n");
                } else {
                    b.append(";\n");
                }
            }
        }
        b.append("}\n");
    }

    /** A node of the module tree: a file's text, the modules under it, or both. */
    private static final class Mod {
        final StringBuilder text = new StringBuilder();
        final Map<String, Mod> kids = new TreeMap<>();
    }

    /** Writes every module under {@code src}: {@code api}, {@code rt} and {@code ext}, stubs and translated files alike. */
    Map<String, String> files() {
        Mod root = new Mod();
        Set<String> done = new TreeSet<>();
        Map<String, StringBuilder> stubText = new TreeMap<>();
        Map<String, Imports> imports = new HashMap<>();
        // Rendering a signature can name a type not yet seen: until none is left.
        while (true) {
            List<String> todo = new ArrayList<>(usedTypes);
            todo.removeAll(done);
            if (todo.isEmpty()) {
                break;
            }
            for (String qn : todo) {
                done.add(qn);
                String module = types.module(qn);
                Imports imp = imports.computeIfAbsent(module, k -> new Imports());
                imp.own(types.rustName(qn), types.path(qn, "api"));
                if (translated.containsKey(module)) {
                    continue;
                }
                stubText.computeIfAbsent(module, k -> new StringBuilder()).append(typeText(qn, imp)).append('\n');
            }
        }
        Map<String, String> all = new TreeMap<>(translated);
        for (Map.Entry<String, StringBuilder> e : stubText.entrySet()) {
            all.put(e.getKey(), "#[allow(unused_imports)]\nuse crate::prelude::*;\n#[allow(unused_imports)]\nuse crate::handle::*;\n"
                    + imports.get(e.getKey()).lines() + "\n" + e.getValue());
        }
        for (Map.Entry<String, String> e : all.entrySet()) {
            Mod at = root;
            for (String part : e.getKey().split("::")) {
                at = at.kids.computeIfAbsent(part, k -> new Mod());
            }
            at.text.append(e.getValue());
        }
        Map<String, String> out = new TreeMap<>();
        write(root, "", out);
        return out;
    }

    private static void write(Mod mod, String path, Map<String, String> out) {
        for (Map.Entry<String, Mod> e : mod.kids.entrySet()) {
            Mod kid = e.getValue();
            String at = path.isEmpty() ? e.getKey() : path + "/" + e.getKey();
            if (kid.kids.isEmpty()) {
                out.put(at + ".rs", kid.text.toString());
            } else {
                StringBuilder b = new StringBuilder("// Written by tools/content-tools (RustPort); not edited by hand.\n");
                for (String name : kid.kids.keySet()) {
                    b.append("pub mod ").append(name).append(";\n");
                }
                out.put(at + "/mod.rs", b + "\n" + kid.text);
                write(kid, at, out);
            }
        }
    }

    static void writeAll(Path root, Map<String, String> files) throws IOException {
        for (Map.Entry<String, String> e : files.entrySet()) {
            Path p = root.resolve(e.getKey());
            Files.createDirectories(p.getParent());
            Files.writeString(p, e.getValue());
        }
    }
}
