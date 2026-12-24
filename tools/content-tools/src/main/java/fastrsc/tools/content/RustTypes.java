package fastrsc.tools.content;

import com.github.javaparser.ast.body.TypeDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedReferenceTypeDeclaration;
import com.github.javaparser.resolution.types.ResolvedReferenceType;
import com.github.javaparser.resolution.types.ResolvedType;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

/** Java types as Rust writes them, and where each lives. */
final class RustTypes {

    enum Kind { PRIM, VOID, NULL, STRING, HANDLE, ENUM, TRAIT, CLASS, ARR, LIST, MAP, SET, OPT, SB, TUPLE, FN, FAULT, TYPEVAR, OBJECT, UNKNOWN }

    /** A Java type in Rust: {@code name} is the primitive's or type variable's name, {@code qn} a declared type's. */
    record Ty(Kind kind, String name, String qn, List<Ty> args) {
        boolean copy() {
            return switch (kind) {
                case PRIM, HANDLE, ENUM, VOID -> true;
                case OPT -> args.get(0).copy();
                default -> false;
            };
        }

        boolean is(Kind k) {
            return kind == k;
        }

        boolean numeric() {
            return kind == Kind.PRIM && !name.equals("bool");
        }

        boolean integer() {
            return numeric() && !name.startsWith("f") && !name.equals("char");
        }

        boolean floating() {
            return kind == Kind.PRIM && name.startsWith("f");
        }

        Ty arg(int i) {
            return i < args.size() ? args.get(i) : OBJECT;
        }
    }

    static final Ty VOID = new Ty(Kind.VOID, "()", null, List.of());
    static final Ty NULL = new Ty(Kind.NULL, null, null, List.of());
    static final Ty STRING = new Ty(Kind.STRING, "String", null, List.of());
    static final Ty OBJECT = new Ty(Kind.OBJECT, null, "java.lang.Object", List.of());
    static final Ty UNKNOWN = new Ty(Kind.UNKNOWN, null, null, List.of());
    static final Ty BOOL = prim("bool");
    static final Ty I32 = prim("i32");
    static final Ty I64 = prim("i64");
    static final Ty F64 = prim("f64");
    static final Ty FAULT = new Ty(Kind.FAULT, "Fault", null, List.of());

    static Ty prim(String name) {
        return new Ty(Kind.PRIM, name, null, List.of());
    }

    private static final Map<String, String> PRIMS = Map.ofEntries(Map.entry("boolean", "bool"), Map.entry("int", "i32"),
            Map.entry("long", "i64"), Map.entry("double", "f64"), Map.entry("float", "f32"), Map.entry("char", "char"),
            Map.entry("byte", "i8"), Map.entry("short", "i16"), Map.entry("java.lang.Boolean", "bool"),
            Map.entry("java.lang.Integer", "i32"), Map.entry("java.lang.Long", "i64"), Map.entry("java.lang.Double", "f64"),
            Map.entry("java.lang.Float", "f32"), Map.entry("java.lang.Character", "char"), Map.entry("java.lang.Byte", "i8"),
            Map.entry("java.lang.Short", "i16"), Map.entry("java.lang.Number", "f64"));
    private static final Set<String> LISTS = Set.of("java.util.List", "java.util.ArrayList", "java.util.Collection",
            "java.util.LinkedList", "java.lang.Iterable", "java.util.AbstractList", "com.google.common.collect.ImmutableList");
    private static final Set<String> MAPS = Set.of("java.util.Map", "java.util.HashMap", "java.util.LinkedHashMap",
            "java.util.concurrent.ConcurrentHashMap", "com.google.common.collect.ImmutableMap",
            "com.google.common.collect.ImmutableMap.Builder", "java.util.AbstractMap");
    private static final Set<String> SETS = Set.of("java.util.Set", "java.util.HashSet", "java.util.LinkedHashSet");
    private static final Set<String> TUPLES = Set.of("java.util.Map.Entry", "java.util.AbstractMap.SimpleImmutableEntry",
            "java.util.AbstractMap.SimpleEntry", "org.apache.commons.lang3.tuple.Pair", "org.apache.commons.lang3.tuple.ImmutablePair");
    static final Set<String> FUNCTIONAL = Set.of("java.lang.Runnable", "java.util.concurrent.Callable", "java.util.Comparator");

    private final RustModel m;
    private final Map<String, Ty> cache = new HashMap<>();
    /** Told each declared type a rendered signature names. */
    java.util.function.Consumer<String> used = qn -> {};

    /**
     * A type as Rust text. {@code borrow} is a parameter of the facade: a string is lent, not given.
     */
    String render(Ty t, boolean nullable, boolean elemNullable, Imports imp, String crate, boolean borrow) {
        String base = switch (t.kind()) {
            case PRIM, VOID, TYPEVAR -> t.name();
            case STRING -> borrow ? "&str" : "String";
            case HANDLE, ENUM -> named(t.qn(), imp, crate);
            case TRAIT -> "Rc<dyn " + named(t.qn(), imp, crate) + ">";
            case CLASS -> "Rc<" + named(t.qn(), imp, crate) + ">";
            case ARR -> "Arr<" + render(t.arg(0), elemNullable, false, imp, crate, false) + ">";
            case LIST -> "List<" + render(t.arg(0), false, false, imp, crate, false) + ">";
            case SET -> "Set<" + render(t.arg(0), false, false, imp, crate, false) + ">";
            case MAP -> "Map<" + render(t.arg(0), false, false, imp, crate, false) + ", " + render(t.arg(1), false, false, imp, crate, false) + ">";
            case OPT -> "Option<" + render(t.arg(0), false, false, imp, crate, borrow) + ">";
            case TUPLE -> "(" + render(t.arg(0), false, false, imp, crate, false) + ", " + render(t.arg(1), false, false, imp, crate, false) + ")";
            case SB -> "StringBuilder";
            case FAULT -> "Fault";
            case OBJECT -> "Obj";
            case FN -> "Fn0<()>";
            case NULL, UNKNOWN -> "Unknown";
        };
        return nullable && t.kind() != Kind.OPT ? "Option<" + base + ">" : base;
    }

    private String named(String qn, Imports imp, String crate) {
        used.accept(qn);
        return imp.ref(path(qn, crate));
    }

    RustTypes(RustModel m) {
        this.m = m;
    }

    Ty of(ResolvedType t) {
        if (t == null) {
            return UNKNOWN;
        }
        if (t.isPrimitive()) {
            return prim(PRIMS.get(t.describe()));
        }
        if (t.isVoid()) {
            return VOID;
        }
        if (t.isNull()) {
            return NULL;
        }
        if (t.isArray()) {
            return new Ty(Kind.ARR, null, null, List.of(of(t.asArrayType().getComponentType())));
        }
        if (t.isTypeVariable()) {
            return new Ty(Kind.TYPEVAR, t.asTypeParameter().getName(), null, List.of());
        }
        if (t.isWildcard()) {
            return t.asWildcard().isBounded() ? of(t.asWildcard().getBoundedType()) : OBJECT;
        }
        if (!t.isReferenceType()) {
            return UNKNOWN;
        }
        ResolvedReferenceType r = t.asReferenceType();
        String qn = r.getQualifiedName();
        List<Ty> args = new ArrayList<>();
        try {
            for (ResolvedType a : r.typeParametersValues()) {
                args.add(of(a));
            }
        } catch (RuntimeException e) {
            args.clear();
        }
        if (PRIMS.containsKey(qn)) {
            return prim(PRIMS.get(qn));
        }
        if (qn.equals("java.lang.String") || qn.equals("java.lang.CharSequence") || qn.equals("java.lang.Class")) {
            return STRING;
        }
        if (qn.equals("java.lang.Object")) {
            return OBJECT;
        }
        if (LISTS.contains(qn)) {
            return new Ty(Kind.LIST, null, qn, args);
        }
        if (MAPS.contains(qn)) {
            return new Ty(Kind.MAP, null, qn, args);
        }
        if (SETS.contains(qn)) {
            return new Ty(Kind.SET, null, qn, args);
        }
        if (qn.equals("java.util.Optional")) {
            return new Ty(Kind.OPT, null, qn, args);
        }
        if (qn.equals("java.lang.StringBuilder") || qn.equals("java.lang.StringBuffer") || qn.equals("java.lang.AbstractStringBuilder")) {
            return new Ty(Kind.SB, null, qn, List.of());
        }
        if (TUPLES.contains(qn)) {
            return new Ty(Kind.TUPLE, null, qn, args);
        }
        if (qn.startsWith("java.util.function.") || FUNCTIONAL.contains(qn)) {
            return new Ty(Kind.FN, null, qn, args);
        }
        Ty known = cache.get(qn);
        if (known == null) {
            known = declared(r, qn);
            cache.put(qn, known);
        }
        return known.kind == Kind.HANDLE || known.kind == Kind.ENUM || known.kind == Kind.FAULT ? known
                : new Ty(known.kind, known.name, qn, args);
    }

    private Ty declared(ResolvedReferenceType r, String qn) {
        ResolvedReferenceTypeDeclaration d = r.getTypeDeclaration().orElse(null);
        try {
            if (qn.equals("java.lang.Throwable") || r.getAllAncestors().stream().anyMatch(a -> a.getQualifiedName().equals("java.lang.Throwable"))) {
                return FAULT;
            }
        } catch (RuntimeException | StackOverflowError e) {
            // A type whose ancestors do not resolve is no exception the plugins throw.
        }
        if (d != null && d.isEnum()) {
            return new Ty(Kind.ENUM, null, qn, List.of());
        }
        if (RustModel.isTrigger(qn) || m.traitTypes.contains(qn) || RustModel.SUPPORT.contains(qn)) {
            return new Ty(Kind.TRAIT, null, qn, List.of());
        }
        if (m.isTranslated(qn)) {
            return new Ty(d != null && d.isInterface() ? Kind.TRAIT : Kind.CLASS, null, qn, List.of());
        }
        return new Ty(Kind.HANDLE, null, qn, List.of());
    }

    // ---- where a type lives

    /** The qualified name of the top-level type that holds {@code qn}. */
    String topLevel(String qn) {
        TypeDeclaration<?> t = m.typeDecls.get(qn);
        if (t != null) {
            while (t.getParentNode().orElse(null) instanceof TypeDeclaration<?> outer) {
                t = outer;
            }
            return t.getFullyQualifiedName().orElse(qn);
        }
        String[] parts = qn.split("\\.");
        StringBuilder b = new StringBuilder();
        for (String p : parts) {
            b.append(b.length() == 0 ? "" : ".").append(p);
            if (!p.isEmpty() && Character.isUpperCase(p.charAt(0))) {
                break;
            }
        }
        return b.toString();
    }

    /** A type's Rust name: its simple name, with its outer types' names in front when it is nested in a type not parsed here. */
    String rustName(String qn) {
        String top = topLevel(qn);
        if (qn.equals(top)) {
            return qn.substring(qn.lastIndexOf('.') + 1);
        }
        String simple = qn.substring(qn.lastIndexOf('.') + 1);
        TypeDeclaration<?> t = m.typeDecls.get(qn);
        if (t != null) {
            TypeDeclaration<?> outer = m.typeDecls.get(top);
            long same = outer.findAll(TypeDeclaration.class).stream().filter(x -> x.getNameAsString().equals(simple)).count();
            if (same == 1 && !outer.getNameAsString().equals(simple)) {
                return simple;
            }
        }
        return qn.substring(top.lastIndexOf('.') + 1).replace(".", "");
    }

    /** The crate a type's module is in: {@code content} for the plugins, {@code api} for everything else. */
    static String crateOf(String qn) {
        if (!qn.startsWith(RustModel.PLUGINS)) {
            return "api";
        }
        for (String q = qn; ; q = q.substring(0, q.lastIndexOf('.'))) {
            String dealt = CRATES.get(q);
            if (dealt != null) {
                return dealt;
            }
            if (q.lastIndexOf('.') < 0) {
                return "content";
            }
        }
    }

    /**
     * The crate of each plugin file, by its top-level class: RustPort deals the files out once it knows which use
     * which. Until then, and for the table of them all, the crate is {@code content}.
     */
    static final Map<String, String> CRATES = new HashMap<>();

    /** A crate's name in a path: {@code fastrsc_content_authentic_npcs}. */
    static String crateIdent(String crate) {
        return crate.equals("api") ? "fastrsc_content_api" : crate.equals("content") ? "fastrsc_content" : "fastrsc_content_" + crate.replace('-', '_');
    }

    /** The module of the file that declares {@code qn}, from its crate's root: {@code plugins::authentic::npcs::varrock::baraek}. */
    String module(String qn) {
        String top = topLevel(qn);
        String rest;
        if (top.startsWith(RustModel.PLUGINS)) {
            rest = "plugins." + top.substring(RustModel.PLUGINS.length());
        } else if (top.startsWith(RustModel.API)) {
            rest = "api." + top.substring(RustModel.API.length());
        } else if (top.startsWith(RustModel.RUNTIME)) {
            rest = "rt." + top.substring(RustModel.RUNTIME.length());
        } else {
            rest = "ext." + top;
        }
        StringBuilder b = new StringBuilder();
        for (String p : rest.split("\\.")) {
            b.append(b.length() == 0 ? "" : "::").append(RustNames.snake(p));
        }
        return b.toString();
    }

    /** A type's path from {@code fromCrate}'s point of view. */
    String path(String qn, String fromCrate) {
        return root(qn, fromCrate) + module(qn) + "::" + rustName(qn);
    }

    static String root(String qn, String fromCrate) {
        return crateOf(qn).equals(fromCrate) ? "crate::" : crateIdent(crateOf(qn)) + "::";
    }

    /** The {@code use} lines of one file: each short name bound to one path. */
    static final class Imports {
        private final Map<String, String> byShort = new TreeMap<>();

        private final Set<String> own = new java.util.HashSet<>();

        /** Binds a name the file declares itself, or the prelude gives: no {@code use} is written for it. */
        void own(String name, String path) {
            byShort.put(name, path);
            own.add(name);
        }

        /** The name to write for {@code path}: its last segment once imported, the whole path when that name is taken. */
        String ref(String path) {
            String name = path.substring(path.lastIndexOf("::") + 2);
            String bound = byShort.get(name);
            if (bound == null) {
                byShort.put(name, path);
                return name;
            }
            return bound.equals(path) ? name : path;
        }

        /** Brings a trait's methods into scope. */
        void trait(String path) {
            ref(path);
        }

        String lines() {
            StringBuilder b = new StringBuilder();
            for (Map.Entry<String, String> e : byShort.entrySet()) {
                if (!own.contains(e.getKey())) {
                    b.append("use ").append(e.getValue()).append(";\n");
                }
            }
            return b.toString();
        }
    }
}
