package fastrsc.tools.content;

import com.github.javaparser.ast.CompilationUnit;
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
import com.github.javaparser.ast.comments.Comment;
import com.github.javaparser.ast.expr.*;
import com.github.javaparser.ast.stmt.*;
import com.github.javaparser.resolution.declarations.ResolvedConstructorDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedMethodDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedMethodLikeDeclaration;
import com.github.javaparser.resolution.types.ResolvedType;
import fastrsc.tools.content.RustModel.Local;
import fastrsc.tools.content.RustModel.Ref;
import fastrsc.tools.content.RustTypes.Imports;
import fastrsc.tools.content.RustTypes.Kind;
import fastrsc.tools.content.RustTypes.Ty;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.TreeMap;

/**
 * One Java file as a Rust module: the same types, members and statements in the same order, with their comments.
 * What it cannot write it reports, and writes a marker in its place that does not compile.
 */
final class RustEmit {

    private final RustModel m;
    private final RustTypes types;
    private final RustFacade facade;
    private final String crate;
    private final Imports imp = new Imports();
    /** What this file could not translate. */
    final List<String> unsupported = new ArrayList<>();
    /** The awkward constructs met, by name, counted across files by the caller. */
    final Map<String, Integer> met;
    private StringBuilder out = new StringBuilder();
    private final StringBuilder hoisted = new StringBuilder();
    private List<Comment> comments = new ArrayList<>();
    private final Set<Comment> written = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
    private int labels;
    private int anons;
    private String topName;

    /** Where the emitter is: which class, which method, and how names read there. */
    private static final class Ctx {
        Node cls;
        String classKey;
        String classQn;
        String selfExpr = "self";
        boolean instance;
        boolean isAsync;
        boolean closure;
        String callerKey;
        Ty returns = RustTypes.VOID;
        boolean returnsNullable;
        boolean returnsElems;
        /** The class whose instance fields are locals now: its constructor runs. */
        String constructing;
        /** The class whose statics are locals now: its initializer runs. */
        String staticInit;
        /** An anonymous class's body: the locals it captures, and the handle of the object. */
        Map<String, Local> captures;
        String outerExpr;
        String handleQn;
        /** The enum whose constants' fields are read through accessors. */
        boolean enumSelf;
        Set<String> plain = new HashSet<>();
        Deque<String> tries = new ArrayDeque<>();
        Deque<String[]> breaks = new ArrayDeque<>();

        Ctx copy() {
            Ctx c = new Ctx();
            c.cls = cls;
            c.classKey = classKey;
            c.classQn = classQn;
            c.selfExpr = selfExpr;
            c.instance = instance;
            c.isAsync = isAsync;
            c.closure = closure;
            c.callerKey = callerKey;
            c.returns = returns;
            c.returnsNullable = returnsNullable;
            c.returnsElems = returnsElems;
            c.constructing = constructing;
            c.staticInit = staticInit;
            c.captures = captures;
            c.outerExpr = outerExpr;
            c.handleQn = handleQn;
            c.enumSelf = enumSelf;
            c.plain = new HashSet<>(plain);
            return c;
        }
    }

    private Ctx cx = new Ctx();

    RustEmit(RustModel m, RustTypes types, RustFacade facade, String crate, Map<String, Integer> met) {
        this.m = m;
        this.types = types;
        this.facade = facade;
        this.crate = crate;
        this.met = met;
    }

    private void count(String what) {
        met.merge(what, 1, Integer::sum);
    }

    private String bad(Node at, String why) {
        String line = at.getRange().map(r -> String.valueOf(r.begin.line)).orElse("?");
        unsupported.add(line + ": " + why);
        count("unsupported: " + why);
        return "unsupported!(" + RustNames.literal(why) + ")";
    }

    // ---- comments

    private static int line(Node n) {
        return n.getRange().map(r -> r.begin.line).orElse(Integer.MAX_VALUE);
    }

    private static int endLine(Node n) {
        return n.getRange().map(r -> r.end.line).orElse(Integer.MAX_VALUE);
    }

    static String docComment(String content) {
        StringBuilder b = new StringBuilder();
        for (String l : content.split("\n")) {
            String t = l.strip();
            if (t.startsWith("*")) {
                t = t.substring(1);
            }
            if (t.startsWith(" ")) {
                t = t.substring(1);
            }
            b.append("///").append(t.isEmpty() ? "" : " " + t.stripTrailing()).append('\n');
        }
        return b.toString();
    }

    private String text(Comment c, boolean doc) {
        if (c.isLineComment()) {
            String content = c.getContent();
            return "//" + (content.startsWith("/") || content.startsWith("!") ? " " : "") + content.stripTrailing() + "\n";
        }
        if (c.isJavadocComment() && doc) {
            String d = docComment(c.getContent());
            return d.replaceFirst("^///\n", "").replaceFirst("///\n$", "");
        }
        String content = c.getContent().replace("*/", "* /");
        // Not a Rust doc comment, which must have an item after it.
        return "/*" + (content.startsWith("*") || content.startsWith("!") ? " " : "") + content + "*/\n";
    }

    /** Writes every comment not yet written that starts before {@code line}. */
    private void commentsBefore(int line) {
        if (silent) {
            return;
        }
        for (Comment c : comments) {
            // A comment inside a method is written with that method, wherever its impl block puts it.
            boolean here = floor > 0 ? line(c) >= floor : !inBody.contains(c);
            if (line(c) < line && here && written.add(c)) {
                comment(c);
            }
        }
    }

    /** The Java file's lines, to tell a comment that ends a line of code from one on a line of its own. */
    private List<String> javaLines = List.of();

    /** Where the last comment that ends a line of code was written. */
    private StringBuilder ended;
    private int endedAt;

    /** Writes a comment: one that ends a line of Java ends the line of Rust written last, where that line is code. */
    private void comment(Comment c) {
        String text = text(c, false);
        int at = out.length();
        if (c.isLineComment() && c.getRange().isPresent() && at >= 2 && out.charAt(at - 1) == '\n' && ";{,}".indexOf(out.charAt(at - 2)) >= 0) {
            var begin = c.getRange().get().begin;
            String java = begin.line <= javaLines.size() ? javaLines.get(begin.line - 1) : "";
            String last = out.substring(out.lastIndexOf("\n", at - 2) + 1, at - 1);
            if (begin.column - 1 <= java.length() && !java.substring(0, begin.column - 1).isBlank() && !last.contains("//") && !last.contains("\"")) {
                out.setLength(at - 1);
                out.append(' ').append(text);
                ended = out;
                endedAt = out.length();
                return;
            }
        }
        if (!c.isLineComment() && ended == out && endedAt == at) {
            // rustfmt cannot settle a block comment straight under a line that ends in a comment: a line between.
            out.append('\n');
        }
        out.append(text);
    }

    /** The first line of the method being written, 0 between methods. */
    private int floor;
    private final Set<Comment> inBody = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());

    private void ownComment(Node n, boolean doc) {
        n.getComment().ifPresent(c -> {
            if (n instanceof Statement && c.isLineComment() && line(c) == endLine(n) && line(c) != Integer.MAX_VALUE) {
                // The comment that ends a statement's last line is written after the statement, on its line.
                return;
            }
            if (!silent && written.add(c)) {
                out.append(text(c, doc));
            }
        });
    }

    // ---- the file

    String unit(CompilationUnit cu) {
        comments = new ArrayList<>(cu.getAllContainedComments());
        javaLines = cu.getStorage().map(s -> {
            try {
                return java.nio.file.Files.readAllLines(s.getPath());
            } catch (java.io.IOException e) {
                throw new java.io.UncheckedIOException(e);
            }
        }).orElse(List.of());
        comments.sort((a, b) -> Integer.compare(line(a), line(b)));
        for (MethodDeclaration md : cu.findAll(MethodDeclaration.class)) {
            if (md.getBody().isPresent() && md.getBody().get().getRange().isPresent()) {
                var body = md.getBody().get().getRange().get();
                for (Comment c : comments) {
                    if (c.getRange().isPresent() && body.strictlyContains(c.getRange().get())) {
                        inBody.add(c);
                    }
                }
            }
        }
        TypeDeclaration<?> top = cu.getPrimaryType().orElse(cu.getType(0));
        topName = top.getNameAsString();
        for (TypeDeclaration<?> t : cu.findAll(TypeDeclaration.class)) {
            t.getFullyQualifiedName().ifPresent(qn -> {
                imp.own(types.rustName(qn), types.path(qn, crate));
                imp.own(types.rustName(qn) + "Statics", types.path(qn, crate) + "Statics");
            });
        }
        for (String p : List.of("Cx", "Fault", "Result", "Throwable", "Arr", "List", "Map", "Set", "Field", "StringBuilder", "Rc", "Option",
                "String", "Some", "None", "Ok", "Err", "Box", "Vec", "Statics", "ScriptFuture", "Obj", "Handle", "Weak")) {
            imp.own(p, "prelude::" + p);
        }
        StringBuilder body = new StringBuilder();
        for (TypeDeclaration<?> t : cu.getTypes()) {
            out = new StringBuilder();
            type(t);
            body.append(out);
        }
        out = new StringBuilder();
        commentsBefore(Integer.MAX_VALUE);
        body.append(hoisted).append(out);
        String header = "// Translated from " + cu.getPackageDeclaration().map(p -> p.getNameAsString().replace('.', '/') + "/").orElse("")
                + cu.getStorage().map(s -> s.getFileName()).orElse("") + " by tools/content-tools (RustPort); not edited by hand.\n\n";
        return header + "#[allow(unused_imports)]\nuse fastrsc_content_api::prelude::*;\n".replace("fastrsc_content_api::", crate.equals("api") ? "crate::" : "fastrsc_content_api::")
                + imp.lines() + "\n" + body;
    }

    private String ref(String qn) {
        facade.type(qn);
        return imp.ref(types.path(qn, crate));
    }

    /** The per-world statics of a translated class, by name. */
    private String staticsRef(String owner) {
        ref(owner);
        return imp.ref(types.path(owner, crate) + "Statics");
    }

    private String render(Ty t, boolean nullable, boolean elemNullable) {
        return types.render(t, nullable, elemNullable, imp, crate, false);
    }

    private String renderSlot(Ty t, String slot) {
        return render(t, m.isNullable(slot), m.isNullable(slot + "[]"));
    }

    // ---- types and members

    private void type(TypeDeclaration<?> t) {
        Ctx saved = cx;
        cx = new Ctx();
        cx.cls = t;
        cx.classKey = m.classKey(t);
        cx.classQn = t.getFullyQualifiedName().orElse(null);
        commentsBefore(line(t));
        ownComment(t, true);
        if (t instanceof EnumDeclaration e) {
            enumType(e);
        } else if (t instanceof ClassOrInterfaceDeclaration c && c.isInterface()) {
            out.append(bad(t, "an interface declared in content")).append(";\n");
        } else if (t instanceof ClassOrInterfaceDeclaration c) {
            classType(c);
        } else {
            out.append(bad(t, "a " + t.getClass().getSimpleName())).append(";\n");
        }
        for (BodyDeclaration<?> b : t.getMembers()) {
            if (b instanceof TypeDeclaration<?> nested) {
                StringBuilder mine = out;
                out = new StringBuilder();
                type(nested);
                hoisted.append(out);
                out = mine;
            }
        }
        cx = saved;
    }

    private static List<VariableDeclarator> vars(TypeDeclaration<?> t, boolean statics) {
        List<VariableDeclarator> out = new ArrayList<>();
        for (FieldDeclaration f : t.getFields()) {
            if (f.isStatic() == statics) {
                out.addAll(f.getVariables());
            }
        }
        return out;
    }

    private static boolean isStatic(VariableDeclarator v) {
        return ((FieldDeclaration) v.getParentNode().get()).isStatic();
    }

    /** A static field's text as a Rust constant, or null when its initializer is no constant or it is assigned later. */
    private String constantText(String owner, VariableDeclarator v) {
        if (m.assignedFields.contains(owner + "." + v.getNameAsString()) || v.getInitializer().isEmpty()) {
            return null;
        }
        return constExpr(v.getInitializer().get(), types.of(RustModel.resolve(v.getType())));
    }

    private String constType(Ty t) {
        if (t.is(Kind.PRIM)) {
            return t.name();
        }
        if (t.is(Kind.STRING)) {
            return "&'static str";
        }
        if (t.is(Kind.ARR) && (t.arg(0).is(Kind.PRIM) || t.arg(0).is(Kind.STRING))) {
            return "&'static [" + constType(t.arg(0)) + "]";
        }
        return null;
    }

    private String constExpr(Expression e, Ty want) {
        if (constType(want) == null) {
            return null;
        }
        if (e instanceof ArrayInitializerExpr a) {
            if (!want.is(Kind.ARR)) {
                return null;
            }
            StringBuilder b = new StringBuilder("&[");
            for (Expression v : a.getValues()) {
                String x = constExpr(v, want.arg(0));
                if (x == null) {
                    return null;
                }
                b.append(x).append(", ");
            }
            return b.append("]").toString();
        }
        if (e instanceof ArrayCreationExpr a && a.getInitializer().isPresent()) {
            return constExpr(a.getInitializer().get(), want);
        }
        if (want.is(Kind.ARR)) {
            return null;
        }
        String lit = RustFacade.literal(e);
        if (lit != null) {
            Ty have = types.of(m.typeOf(e));
            if (want.floating() && have.integer()) {
                return lit + ".0";
            }
            return want.is(Kind.STRING) == e.isStringLiteralExpr() ? lit : null;
        }
        if (e instanceof CharLiteralExpr c && want.is(Kind.PRIM)) {
            return want.name().equals("char") ? charLiteral(c) : "(" + charLiteral(c) + " as " + want.name() + ")";
        }
        if (e instanceof EnclosedExpr p) {
            String inner = constExpr(p.getInner(), want);
            return inner == null ? null : "(" + inner + ")";
        }
        if (e instanceof BinaryExpr b && want.numeric() && !isConcat(b)) {
            String l = constExpr(b.getLeft(), want);
            String r = constExpr(b.getRight(), want);
            String op = b.getOperator().asString();
            return l == null || r == null || op.equals("/") || op.equals("%") || op.contains(">>") ? null : l + " " + op + " " + r;
        }
        if (e instanceof MethodCallExpr call && call.getScope().isPresent() && call.getArguments().isEmpty()) {
            String key = m.graph.resolve(call);
            if (key != null && pureAccessor(key) && call.getScope().get() instanceof FieldAccessExpr fa
                    && types.of(m.typeOf(fa)).is(Kind.ENUM) && want.is(Kind.PRIM)) {
                return ref(types.of(m.typeOf(fa)).qn()) + "::" + fa.getNameAsString() + "." + RustNames.snake(call.getNameAsString()) + "()";
            }
            return null;
        }
        if (e instanceof NameExpr || e instanceof FieldAccessExpr) {
            String name = e instanceof NameExpr n ? n.getNameAsString() : ((FieldAccessExpr) e).getNameAsString();
            Ref r = e instanceof NameExpr n ? m.lookup(name, e, e) : fieldRef((FieldAccessExpr) e);
            if (r != null && r.fieldOwner() != null && r.fieldStatic()) {
                String c = constantRef(r.fieldOwner(), name);
                Ty have = types.of(m.typeOf(e));
                return c == null || !have.equals(want) ? null : c;
            }
        }
        return null;
    }

    private Ref fieldRef(FieldAccessExpr f) {
        try {
            var d = f.resolve();
            if (d.isField()) {
                return new Ref(null, null, d.asField().declaringType().getQualifiedName(), f.getNameAsString(), d.asField().isStatic(), d);
            }
            return new Ref(null, null, null, null, false, d);
        } catch (RuntimeException | StackOverflowError e) {
            return null;
        }
    }

    /** A static field's constant: its name in capitals, numbered where an earlier field of the class has the same letters. */
    private static String constantName(TypeDeclaration<?> t, String name) {
        String rust = RustNames.constant(name);
        int same = 1;
        for (VariableDeclarator v : vars(t, true)) {
            if (v.getNameAsString().equals(name)) {
                break;
            }
            if (RustNames.constant(v.getNameAsString()).equals(rust)) {
                same++;
            }
        }
        return same == 1 ? rust : rust + "_" + same;
    }

    private final Map<String, Optional<String>> constants = new HashMap<>();

    /** The path of the Rust constant a static field became, or null when it is no constant. */
    private String constantRef(String owner, String name) {
        if (m.isTranslated(owner)) {
            TypeDeclaration<?> t = m.typeDecls.get(owner);
            if (t == null) {
                return null;
            }
            Optional<String> known = constants.get(owner + "." + name);
            if (known == null) {
                constants.put(owner + "." + name, Optional.empty());
                known = Optional.empty();
                for (VariableDeclarator v : vars(t, true)) {
                    if (v.getNameAsString().equals(name) && constantText(owner, v) != null) {
                        known = Optional.of("");
                    }
                }
                constants.put(owner + "." + name, known);
            }
            return known.isPresent() ? ref(owner) + "::" + constantName(t, name) : null;
        }
        if (facade.constantOf(owner, name) == null) {
            return null;
        }
        facade.field(owner, name, RustTypes.UNKNOWN, true, "f:" + owner + "." + name, false);
        String top = types.topLevel(owner);
        if (top.equals(owner)) {
            return RustTypes.root(owner, crate) + types.module(owner) + "::" + RustNames.constant(name);
        }
        return ref(owner) + "::" + RustNames.constant(name);
    }

    /** Whether a method only returns a field of an enum whose constants' arguments are constants. */
    private boolean pureAccessor(String key) {
        CallableDeclaration<?> d = m.graph.declared.get(key);
        if (!(d instanceof MethodDeclaration md) || !(md.getParentNode().orElse(null) instanceof EnumDeclaration en)
                || !m.isTranslated(en.getFullyQualifiedName().orElse(null)) || !md.getParameters().isEmpty() || md.getBody().isEmpty()) {
            return false;
        }
        NodeList<Statement> s = md.getBody().get().getStatements();
        if (s.size() != 1 || !(s.get(0) instanceof ReturnStmt r) || r.getExpression().isEmpty()) {
            return false;
        }
        Expression x = r.getExpression().get();
        String field = x instanceof NameExpr n ? n.getNameAsString() : x instanceof FieldAccessExpr f && f.getScope() instanceof ThisExpr ? f.getNameAsString() : null;
        return field != null && enumFields(en).containsKey(field) && enumConst(en);
    }

    /** An enum's fields set from its constants' arguments: the field's name to the argument's index. */
    private Map<String, Integer> enumFields(EnumDeclaration en) {
        Map<String, Integer> fields = new LinkedHashMap<>();
        List<ConstructorDeclaration> ctors = en.getConstructors();
        if (ctors.size() != 1) {
            return fields;
        }
        ConstructorDeclaration c = ctors.get(0);
        for (Statement s : c.getBody().getStatements()) {
            if (s instanceof ExpressionStmt es && es.getExpression() instanceof AssignExpr a && a.getValue() instanceof NameExpr v) {
                String target = a.getTarget() instanceof FieldAccessExpr f ? f.getNameAsString() : a.getTarget() instanceof NameExpr n ? n.getNameAsString() : null;
                for (int i = 0; i < c.getParameters().size(); i++) {
                    if (target != null && c.getParameter(i).getNameAsString().equals(v.getNameAsString())) {
                        fields.put(target, i);
                    }
                }
            }
        }
        return fields;
    }

    private final Map<EnumDeclaration, Boolean> enumConsts = new HashMap<>();

    private boolean enumConst(EnumDeclaration en) {
        Boolean known = enumConsts.get(en);
        if (known == null) {
            known = computeEnumConst(en);
            enumConsts.put(en, known);
        }
        return known;
    }

    private boolean computeEnumConst(EnumDeclaration en) {
        Map<String, Integer> fields = enumFields(en);
        if (en.getConstructors().isEmpty() && vars(en, false).isEmpty()) {
            return true;
        }
        if (en.getConstructors().size() != 1) {
            return false;
        }
        ConstructorDeclaration c = en.getConstructors().get(0);
        // Every field set once, from an argument, by a constructor that does nothing else: else the constants hold data.
        if (c.getBody().getStatements().size() != fields.size()) {
            return false;
        }
        for (VariableDeclarator v : vars(en, false)) {
            Integer i = fields.get(v.getNameAsString());
            if (i == null || v.getInitializer().isPresent() || m.assignedFields.contains(m.classKey(en) + "." + v.getNameAsString())
                    || types.of(RustModel.resolve(c.getParameter(i).getType())).is(Kind.ARR) || c.getParameter(i).isVarArgs()) {
                return false;
            }
        }
        for (EnumConstantDeclaration e : en.getEntries()) {
            for (int i : fields.values()) {
                Ty want = types.of(RustModel.resolve(c.getParameter(i).getType()));
                if (i >= e.getArguments().size() || constExpr(e.getArgument(i), want) == null) {
                    return false;
                }
            }
        }
        return true;
    }

    static void enumHeader(StringBuilder b, String name, List<String> constants) {
        b.append("java_enum!(").append(name).append(" { ").append(String.join(", ", constants)).append(" });\n");
    }

    private void enumType(EnumDeclaration en) {
        String name = types.rustName(cx.classQn);
        List<String> names = new ArrayList<>();
        en.getEntries().forEach(e -> {
            names.add(e.getNameAsString());
            if (!e.getClassBody().isEmpty()) {
                out.append(bad(e, "an enum constant with a body")).append(";\n");
            }
        });
        enumHeader(out, name, names);
        cx.enumSelf = true;
        Map<String, Integer> fields = enumFields(en);
        boolean constant = enumConst(en);
        if (en.getConstructors().size() > 1) {
            out.append(bad(en, "an enum with several constructors")).append(";\n");
        }
        statics(en, name);
        if (!constant) {
            count("enum whose constants hold data: a struct per constant, made by the constructor once per world");
            List<VariableDeclarator> held = vars(en, false);
            out.append("/// The fields of a constant of `").append(name).append("`.\npub struct ").append(name).append("Data {\n");
            for (VariableDeclarator v : held) {
                ownComment(v.getParentNode().get(), true);
                Ty ty = types.of(RustModel.resolve(v.getType()));
                out.append("pub ").append(RustNames.snake(v.getNameAsString())).append(": Field<").append(renderSlot(ty, "f:" + cx.classKey + "." + v.getNameAsString())).append(">,\n");
            }
            out.append("}\n/// The constants' fields in declaration order, one set per world: made at first use, as the enum's class is initialized.\n")
                    .append("pub struct ").append(name).append("Constants(Vec<Rc<").append(name).append("Data>>);\n");
            out.append("impl Statics for ").append(name).append("Constants {\nfn init(cx: &Cx) -> Result<Self> {\nOk(").append(name).append("Constants(vec![\n");
            Ctx saved = cx;
            cx = cx.copy();
            cx.instance = false;
            cx.enumSelf = false;
            ConstructorDeclaration k = en.getConstructors().isEmpty() ? null : en.getConstructors().get(0);
            for (EnumConstantDeclaration e : en.getEntries()) {
                commentsBefore(line(e));
                ownComment(e, false);
                String args = "";
                if (k != null) {
                    try {
                        args = arguments(k.resolve(), CallGraph.key(k), e.getArguments(), false);
                    } catch (RuntimeException x) {
                        args = ", " + bad(e, "an enum constant whose constructor does not resolve");
                    }
                }
                out.append(name).append("::make(cx").append(args).append(")?,\n");
            }
            cx = saved;
            out.append("]))\n}\n}\n");
        }
        out.append("impl ").append(name).append(" {\n");
        constants(en);
        if (constant && !en.getConstructors().isEmpty()) {
            ConstructorDeclaration c = en.getConstructors().get(0);
            for (Map.Entry<String, Integer> f : fields.entrySet()) {
                Parameter p = c.getParameter(f.getValue());
                Ty t = types.of(RustModel.resolve(p.getType()));
                String slot = "f:" + cx.classKey + "." + f.getKey();
                if (!constant) {
                    break;
                }
                {
                    String ct = t.is(Kind.STRING) ? "&'static str" : constType(t);
                    out.append("pub const fn ").append(RustNames.snake(f.getKey())).append("(self) -> ").append(ct).append(" {\nmatch self {\n");
                    for (EnumConstantDeclaration e : en.getEntries()) {
                        out.append(name).append("::").append(e.getNameAsString()).append(" => ").append(constExpr(e.getArgument(f.getValue()), t)).append(",\n");
                    }
                    out.append("}\n}\n");
                }
            }
        }
        if (!constant) {
            enumData(en, name);
        }
        for (BodyDeclaration<?> b : en.getMembers()) {
            if (b instanceof MethodDeclaration md && home(md) == null) {
                method(md, null);
            }
        }
        out.append("}\n");
        traitImpls(en, name);
    }

    /** Inside the {@code impl} of an enum whose constants hold data: the constructor, and a constant's data. */
    private void enumData(EnumDeclaration en, String name) {
        if (en.getConstructors().isEmpty()) {
            constructor(en, null, name, vars(en, false));
        } else {
            constructor(en, en.getConstructors().get(0), name, vars(en, false));
        }
        out.append("/// This constant's fields.\npub fn d(self, cx: &Cx) -> Result<Rc<").append(name).append("Data>> {\nOk(cx.statics::<").append(name)
                .append("Constants>()?.0[self as usize].clone())\n}\n");
    }

    /** The constants of a class's static fields, inside its {@code impl}. */
    private void constants(TypeDeclaration<?> t) {
        for (VariableDeclarator v : vars(t, true)) {
            String c = constantText(cx.classKey, v);
            if (c != null) {
                ownComment(v.getParentNode().get(), true);
                Ty ty = types.of(RustModel.resolve(v.getType()));
                out.append("pub const ").append(constantName(t, v.getNameAsString())).append(": ").append(constType(ty)).append(" = ").append(c).append(";\n");
            }
        }
    }

    /** The statics that are no constants: a struct made at first use, as the class initializer runs at first use. */
    private void statics(TypeDeclaration<?> t, String name) {
        List<VariableDeclarator> held = new ArrayList<>();
        for (VariableDeclarator v : vars(t, true)) {
            if (constantText(cx.classKey, v) == null) {
                held.add(v);
            }
        }
        boolean blocks = t.getMembers().stream().anyMatch(b -> b instanceof InitializerDeclaration i && i.isStatic());
        if (held.isEmpty() && !blocks) {
            return;
        }
        count("statics held per world: a class with static fields that are no constants");
        out.append("/// The static fields of `").append(name).append("` that are no constants, one set per world.\n");
        out.append("pub struct ").append(name).append("Statics {\n");
        for (VariableDeclarator v : held) {
            ownComment(v.getParentNode().get(), true);
            Ty ty = types.of(RustModel.resolve(v.getType()));
            out.append("pub ").append(RustNames.snake(v.getNameAsString())).append(": Field<").append(renderSlot(ty, "f:" + cx.classKey + "." + v.getNameAsString())).append(">,\n");
        }
        out.append("}\nimpl Statics for ").append(name).append("Statics {\nfn init(cx: &Cx) -> Result<Self> {\n");
        Ctx saved = cx;
        cx = cx.copy();
        cx.staticInit = cx.classKey;
        cx.instance = false;
        for (BodyDeclaration<?> b : t.getMembers()) {
            if (b instanceof FieldDeclaration f && f.isStatic()) {
                for (VariableDeclarator v : f.getVariables()) {
                    if (held.contains(v)) {
                        fieldLocal(v, "st_");
                    }
                }
            } else if (b instanceof InitializerDeclaration i && i.isStatic()) {
                commentsBefore(line(i));
                block(i.getBody(), false);
            }
        }
        cx = saved;
        out.append("Ok(").append(name).append("Statics {\n");
        for (VariableDeclarator v : held) {
            String n = RustNames.snake(v.getNameAsString());
            out.append(n).append(": Field::new(st_").append(n).append("),\n");
        }
        out.append("})\n}\n}\n");
    }

    /** A field as a local of the constructor or initializer that sets it. */
    private void fieldLocal(VariableDeclarator v, String prefix) {
        Ty ty = types.of(RustModel.resolve(v.getType()));
        String slot = "f:" + cx.classKey + "." + v.getNameAsString();
        boolean nullable = m.isNullable(slot);
        String type = renderSlot(ty, slot);
        out.append("#[allow(unused_mut)]\nlet mut ").append(prefix).append(RustNames.snake(v.getNameAsString())).append(": ").append(type);
        if (v.getInitializer().isPresent()) {
            out.append(" = ").append(exprAs(v.getInitializer().get(), ty, nullable, m.isNullable(slot + "[]"), false));
        } else {
            String d = defaultOf(ty, nullable);
            if (d != null) {
                out.append(" = ").append(d);
            }
        }
        out.append(";\n");
    }

    private static String defaultOf(Ty t, boolean nullable) {
        if (nullable || t.is(Kind.OPT)) {
            return "None";
        }
        if (t.is(Kind.PRIM)) {
            return switch (t.name()) {
                case "bool" -> "false";
                case "char" -> "'\\0'";
                case "f64", "f32" -> "0.0";
                default -> "0";
            };
        }
        return null;
    }

    private void classType(ClassOrInterfaceDeclaration c) {
        String name = types.rustName(cx.classQn);
        boolean support = RustModel.SUPPORT.contains(cx.classQn);
        statics(c, name);
        if (support) {
            supportTrait(c, name);
            return;
        }
        List<VariableDeclarator> fields = vars(c, false);
        out.append("pub struct ").append(name).append(" {\nme: Weak<").append(name).append(">,\n");
        for (VariableDeclarator v : fields) {
            ownComment(v.getParentNode().get(), true);
            Ty ty = types.of(RustModel.resolve(v.getType()));
            out.append("pub ").append(RustNames.snake(v.getNameAsString())).append(": Field<").append(renderSlot(ty, "f:" + cx.classKey + "." + v.getNameAsString())).append(">,\n");
        }
        out.append("}\nimpl ").append(name).append(" {\n");
        constants(c);
        List<ConstructorDeclaration> ctors = c.getConstructors();
        if (ctors.isEmpty()) {
            constructor(c, null, name, fields);
        }
        for (ConstructorDeclaration k : ctors) {
            constructor(c, k, name, fields);
        }
        out.append("/// This instance, to hand to what outlives the call.\n#[allow(dead_code)]\npub fn rc(&self) -> Rc<").append(name)
                .append("> { self.me.upgrade().expect(\"a plugin instance is held by an Rc\") }\n");
        for (BodyDeclaration<?> b : c.getMembers()) {
            if (b instanceof MethodDeclaration md && home(md) == null) {
                method(md, null);
            }
        }
        out.append("}\n");
        traitImpls(c, name);
    }

    private void constructor(TypeDeclaration<?> c, ConstructorDeclaration k, String name, List<VariableDeclarator> fields) {
        Ctx saved = cx;
        cx = cx.copy();
        cx.constructing = cx.classKey;
        cx.instance = false;
        boolean data = c instanceof EnumDeclaration;
        String rust = data ? "make" : "new";
        StringBuilder params = new StringBuilder();
        if (k != null) {
            commentsBefore(line(k));
            ownComment(k, true);
            if (!data) {
                try {
                    ResolvedConstructorDeclaration d = k.resolve();
                    rust = facade.constructorName(d);
                } catch (RuntimeException e) {
                    rust = "new";
                }
            }
            params.append(parameters(k, CallGraph.key(k)));
        }
        out.append(data ? "fn " : "pub fn ").append(rust).append("(cx: &Cx").append(params).append(") -> Result<Rc<").append(name).append(data ? "Data" : "").append(">> {\n");
        if (k != null && k.getBody().getStatements().size() == 1 && k.getBody().getStatement(0) instanceof ExplicitConstructorInvocationStmt e && e.isThis()) {
            // this(..): the other constructor makes the object, its field initializers with it.
            try {
                ResolvedConstructorDeclaration d = e.resolve();
                count("constructor that only calls another: a call of it");
                out.append("Self::").append(data ? "make" : facade.constructorName(d)).append("(cx").append(arguments(d, d.getQualifiedSignature(), e.getArguments(), false)).append(")\n}\n");
            } catch (RuntimeException x) {
                out.append(bad(e, "a constructor that calls another, unresolved")).append("\n}\n");
            }
            commentsBefore(endLine(k));
            cx = saved;
            return;
        }
        for (BodyDeclaration<?> b : c.getMembers()) {
            if (b instanceof FieldDeclaration f && !f.isStatic()) {
                for (VariableDeclarator v : f.getVariables()) {
                    fieldLocal(v, "this_");
                }
            } else if (b instanceof InitializerDeclaration i && !i.isStatic()) {
                block(i.getBody(), false);
            }
        }
        if (k != null) {
            for (Statement s : k.getBody().getStatements()) {
                if (s instanceof ExplicitConstructorInvocationStmt e) {
                    if (e.isThis() || !e.getArguments().isEmpty()) {
                        out.append(bad(s, "a constructor that calls another")).append(";\n");
                    }
                } else if (!inlined(s)) {
                    statement(s);
                }
            }
            commentsBefore(endLine(k));
        }
        out.append(data ? "Ok(Rc::new(" + name + "Data {\n" : "Ok(Rc::new_cyclic(|me| " + name + " {\nme: me.clone(),\n");
        for (VariableDeclarator v : fields) {
            String n = RustNames.snake(v.getNameAsString());
            out.append(n).append(": Field::new(this_").append(n).append("),\n");
        }
        out.append("}))\n}\n");
        cx = saved;
    }

    private int inlining;

    /**
     * A constructor's call of a method of the object it is making, a statement of its own: the method's statements in
     * a block, its parameters locals of it, so that the fields stay the constructor's locals. Its comments stay with
     * the method.
     */
    private boolean inlined(Statement s) {
        if (!(s instanceof ExpressionStmt es) || !(es.getExpression() instanceof MethodCallExpr c)
                || !(c.getScope().isEmpty() || c.getScope().get() instanceof ThisExpr) || inlining > 4) {
            return false;
        }
        String key = m.graph.resolve(c);
        if (key == null || !(m.graph.declared.get(key) instanceof MethodDeclaration md) || md.isStatic() || md.getBody().isEmpty()
                || md.getParentNode().orElse(null) != cx.cls || !md.findAll(ReturnStmt.class).isEmpty() || m.async.contains(key)) {
            return false;
        }
        count("method of the object under construction called by its constructor: its statements written there");
        commentsBefore(line(s));
        ownComment(s, false);
        out.append("{\n");
        if (!md.getParameters().isEmpty()) {
            List<String> names = new ArrayList<>();
            List<String> tys = new ArrayList<>();
            for (String p : parameters(md, key).substring(2).split(", (?=(?:mut )?[a-z_0-9]+: )")) {
                names.add(p.substring(0, p.indexOf(": ")));
                tys.add(p.substring(p.indexOf(": ") + 2));
            }
            out.append("#[allow(unused_mut)]\nlet (").append(String.join(", ", names)).append(",): (").append(String.join(", ", tys)).append(",) = (")
                    .append(arguments(md.resolve(), key, c.getArguments(), false).substring(2)).append(",);\n");
        }
        inlining++;
        boolean quiet = silent;
        silent = true;
        for (Statement inner : md.getBody().get().getStatements()) {
            if (!inlined(inner)) {
                statement(inner);
            }
        }
        silent = quiet;
        inlining--;
        out.append("}\n");
        return true;
    }

    /** Whether comments are held back: the statements being written are another method's. */
    private boolean silent;

    /** The parameters of a method after the context, each with its type; the script handle is the context itself. */
    private String parameters(CallableDeclaration<?> d, String key) {
        StringBuilder b = new StringBuilder();
        Set<String> assigned = assignedNames(d);
        for (int i = 0; i < d.getParameters().size(); i++) {
            Parameter p = d.getParameter(i);
            ResolvedType rt = RustModel.resolve(p.getType());
            if (rt != null && rt.describe().equals(RustModel.SCRIPT)) {
                continue;
            }
            Ty t = types.of(rt);
            if (p.isVarArgs()) {
                t = new Ty(Kind.ARR, null, null, List.of(t));
            }
            String slot = key != null ? "p:" + key + "#" + i : "l:" + m.id(d) + ":" + p.getNameAsString();
            b.append(", ").append(assigned.contains(p.getNameAsString()) ? "mut " : "").append(RustNames.snake(p.getNameAsString())).append(": ")
                    .append(t.is(Kind.FN) || t.is(Kind.OBJECT) ? "Obj" : renderSlot(t, slot));
        }
        return b.toString();
    }

    private static Set<String> assignedNames(Node callable) {
        Set<String> names = new HashSet<>();
        for (AssignExpr a : callable.findAll(AssignExpr.class)) {
            if (a.getTarget() instanceof NameExpr n) {
                names.add(n.getNameAsString());
            }
        }
        for (UnaryExpr u : callable.findAll(UnaryExpr.class)) {
            if (u.getExpression() instanceof NameExpr n && (u.getOperator().isPostfix() || u.getOperator() == UnaryExpr.Operator.PREFIX_INCREMENT
                    || u.getOperator() == UnaryExpr.Operator.PREFIX_DECREMENT)) {
                names.add(n.getNameAsString());
            }
        }
        return names;
    }

    /** The core trait a method implements: its trigger, or a core interface's method. Null for a method of the class alone. */
    private String home(MethodDeclaration md) {
        String key = CallGraph.key(md);
        if (key == null) {
            return null;
        }
        List<String> all = homes(md);
        return all.isEmpty() ? null : all.get(0);
    }

    /** Every such trait: a method may implement the same one of two (DwarfCannon.isMembers, a shop's and a quest's). */
    private List<String> homes(MethodDeclaration md) {
        String key = CallGraph.key(md);
        List<String> found = new ArrayList<>();
        if (key == null) {
            return found;
        }
        Deque<String> todo = new ArrayDeque<>(m.overridden.getOrDefault(key, List.of()));
        Set<String> seen = new HashSet<>(todo);
        String support = null;
        while (!todo.isEmpty()) {
            String base = todo.removeFirst();
            String owner = RustModel.ownerOf(base);
            if (RustModel.SUPPORT.contains(owner)) {
                // A support class's own methods are functions; what it implements is the trait further up.
                CallableDeclaration<?> d = m.graph.declared.get(base);
                if (d instanceof MethodDeclaration sm && sm.getBody().isEmpty()) {
                    support = owner;
                }
            } else if (RustModel.isTrigger(owner) || m.traitTypes.contains(owner)) {
                if (!found.contains(owner)) {
                    found.add(owner);
                }
                continue;
            }
            for (String up : m.overridden.getOrDefault(base, List.of())) {
                if (seen.add(up)) {
                    todo.addLast(up);
                }
            }
        }
        if (support != null) {
            found.add(support);
        }
        return found;
    }

    /** The {@code impl Trait for Type} blocks: one per core interface, with the class's methods of it. */
    private void traitImpls(TypeDeclaration<?> t, String name) {
        Map<String, List<MethodDeclaration>> byTrait = new TreeMap<>();
        for (MethodDeclaration md : t.getMethods()) {
            for (String h : homes(md)) {
                byTrait.computeIfAbsent(h, k -> new ArrayList<>()).add(md);
            }
        }
        Set<String> all = new java.util.TreeSet<>(byTrait.keySet());
        List<String> supportBases = new ArrayList<>();
        try {
            for (var a : ((ClassOrInterfaceDeclaration) t).resolve().getAllAncestors()) {
                String qn = a.getQualifiedName();
                if (RustModel.isTrigger(qn) || (m.traitTypes.contains(qn) && !RustModel.SUPPORT.contains(qn))) {
                    all.add(qn);
                }
                if (RustModel.SUPPORT.contains(qn)) {
                    supportBases.add(qn);
                    all.add(qn);
                }
            }
        } catch (RuntimeException | StackOverflowError e) {
            // An enum, or ancestors that do not resolve: the traits its own methods name.
        }
        for (String trait : all) {
            out.append("impl ").append(ref(trait)).append(" for ").append(name).append(" {\n");
            Set<String> own = new HashSet<>();
            for (MethodDeclaration md : byTrait.getOrDefault(trait, List.of())) {
                method(md, trait);
                own.add(md.getSignature().asString());
            }
            // What a support class implements of this trait and the class does not: forwarded to its generic body.
            for (String base : supportBases) {
                TypeDeclaration<?> bt = m.typeDecls.get(base);
                for (MethodDeclaration md : bt.getMethods()) {
                    if (md.getBody().isEmpty() || own.contains(md.getSignature().asString()) || !trait.equals(home(md))) {
                        continue;
                    }
                    forward(md, base);
                }
            }
            out.append("}\n");
        }
    }

    private void forward(MethodDeclaration md, String base) {
        String key = CallGraph.key(md);
        boolean isAsync = m.async.contains(key);
        Ty ret = types.of(RustModel.resolve(md.getType()));
        String rust = facade.name(md.resolve());
        StringBuilder args = new StringBuilder("self, cx");
        for (Parameter p : md.getParameters()) {
            ResolvedType rt = RustModel.resolve(p.getType());
            if (rt == null || !rt.describe().equals(RustModel.SCRIPT)) {
                args.append(", ").append(RustNames.snake(p.getNameAsString()));
            }
        }
        String call = RustTypes.root(base, crate) + types.module(base) + "::" + rust + "(" + args + ")";
        if (isAsync) {
            out.append("fn ").append(rust).append("<'a>(&'a self, cx: &'a Cx").append(parameters(md, key)).append(") -> ScriptFuture<'a, ")
                    .append(renderSlot(ret, "r:" + key)).append("> {\nBox::pin(").append(call).append(")\n}\n");
        } else {
            out.append("fn ").append(rust).append("(&self, cx: &Cx").append(parameters(md, key)).append(") -> Result<")
                    .append(renderSlot(ret, "r:" + key)).append("> {\n").append(call).append("\n}\n");
        }
    }

    /** A support class (AbstractShop): a trait of what it leaves abstract, and each method it defines as a function over any implementor. */
    private void supportTrait(ClassOrInterfaceDeclaration c, String name) {
        StringBuilder supers = new StringBuilder();
        for (var i : c.getImplementedTypes()) {
            ResolvedType rt = RustModel.resolve(i);
            if (rt != null) {
                supers.append(supers.length() == 0 ? ": " : " + ").append(ref(rt.asReferenceType().getQualifiedName()));
            }
        }
        out.append("pub trait ").append(name).append(supers).append(" {\n");
        for (MethodDeclaration md : c.getMethods()) {
            if (md.getBody().isEmpty()) {
                String key = CallGraph.key(md);
                commentsBefore(line(md));
                ownComment(md, true);
                Ty ret = types.of(RustModel.resolve(md.getType()));
                out.append("fn ").append(facade.name(md.resolve())).append("(&self, cx: &Cx").append(parameters(md, key)).append(") -> Result<")
                        .append(renderSlot(ret, "r:" + key)).append(">;\n");
            }
        }
        out.append("}\n");
        for (MethodDeclaration md : c.getMethods()) {
            if (md.getBody().isPresent()) {
                Ctx saved = cx;
                cx = cx.copy();
                cx.selfExpr = "this";
                method(md, "*" + name);
                cx = saved;
            }
        }
    }

    /**
     * A method. {@code trait} is the core trait whose {@code impl} it is written in, {@code *Name} for a support
     * class's function over {@code this: &T}, null for the class's own.
     */
    private void method(MethodDeclaration md, String trait) {
        int outer = floor;
        floor = md.getBody().flatMap(Node::getRange).map(r -> r.begin.line).orElse(line(md));
        try {
            methodAt(md, trait);
            commentsBefore(endLine(md) + 1);
        } finally {
            floor = outer;
        }
    }

    private void methodAt(MethodDeclaration md, String trait) {
        String[] byHand = hand.get(cx.classQn + "#" + md.getNameAsString());
        commentsBefore(line(md));
        ownComment(md, byHand == null || !byHand[0].equals("omit"));
        String key = CallGraph.key(md);
        if (key == null) {
            out.append(bad(md, "a method whose signature does not resolve")).append(";\n");
            return;
        }
        if (byHand != null && byHand[0].equals("omit")) {
            count("method on the hand-port list, left out: " + byHand[1]);
            out.append("// ").append(md.getNameAsString()).append(" is written by hand, in ").append(handModule()).append(".\n");
            return;
        }
        if (!md.getTypeParameters().isEmpty()) {
            count("generic method");
            out.append("/* ").append(bad(md, "a generic method")).append(" */\n");
            return;
        }
        if (md.getBody().isEmpty()) {
            return;
        }
        Ctx saved = cx;
        cx = cx.copy();
        cx.callerKey = key;
        cx.isAsync = m.async.contains(key);
        cx.closure = false;
        cx.instance = !md.isStatic();
        cx.returns = types.of(RustModel.resolve(md.getType()));
        cx.returnsNullable = m.isNullable("r:" + key);
        cx.returnsElems = m.isNullable("r:" + key + "[]");
        cx.tries = new ArrayDeque<>();
        cx.breaks = new ArrayDeque<>();
        if (md.isSynchronized()) {
            count("synchronized method: the game thread is the only caller, the lock dropped");
        }
        String rust = facade.name(md.resolve());
        String ret = renderSlot(cx.returns, "r:" + key);
        boolean pure = pureAccessor(key);
        boolean support = trait != null && trait.startsWith("*");
        boolean dyn = trait != null && !support && cx.isAsync;
        String receiver = md.isStatic() ? "" : cx.enumSelf ? "self, " : cx.captures != null ? "&self, " : "&self, ";
        String handle = cx.captures != null ? ", this: " + ref(cx.handleQn) : "";
        if (pure && rust.equals(RustNames.snake(((ReturnStmt) md.getBody().get().getStatement(0)).getExpression().get().toString().replace("this.", "")))) {
            // The field's own accessor has this name and this value.
            cx = saved;
            return;
        }
        if (pure) {
            out.append("pub const fn ").append(rust).append("(self) -> ").append(cx.returns.is(Kind.STRING) ? "&'static str" : ret).append(" {\nself.")
                    .append(RustNames.snake(((ReturnStmt) md.getBody().get().getStatement(0)).getExpression().get().toString().replace("this.", ""))).append("()\n}\n");
            cx = saved;
            return;
        }
        String vis = trait == null || support ? "pub " : "";
        if (support) {
            out.append("pub ").append(cx.isAsync ? "async " : "").append("fn ").append(rust).append("<T: ").append(trait.substring(1)).append(" + ?Sized>(this: &T, cx: &Cx")
                    .append(parameters(md, key)).append(") -> Result<").append(ret).append("> {\n");
        } else if (dyn) {
            out.append("fn ").append(rust).append("<'a>(&'a self, cx: &'a Cx").append(handle).append(parameters(md, key)).append(") -> ScriptFuture<'a, ").append(ret)
                    .append("> {\nBox::pin(async move {\n");
        } else {
            out.append(vis).append(cx.isAsync ? "async " : "").append("fn ").append(rust).append("(").append(receiver).append("cx: &Cx").append(handle)
                    .append(parameters(md, key)).append(") -> Result<").append(ret).append("> {\n");
        }
        if (byHand != null) {
            // The Java body is still read, for the facade members it uses: the hand-written one calls them.
            count("method on the hand-port list, forwarded: " + byHand[1]);
            StringBuilder mine = out;
            List<String> reported = new ArrayList<>(unsupported);
            Map<String, Integer> counted = new HashMap<>(met);
            boolean quiet = silent;
            silent = true;
            out = new StringBuilder();
            body(md.getBody().get(), cx.returns.is(Kind.VOID));
            silent = quiet;
            out = mine;
            unsupported.clear();
            unsupported.addAll(reported);
            met.clear();
            met.putAll(counted);
            StringBuilder args = new StringBuilder(md.isStatic() ? "cx" : "self, cx");
            for (Parameter p : md.getParameters()) {
                ResolvedType rt = RustModel.resolve(p.getType());
                if (rt == null || !rt.describe().equals(RustModel.SCRIPT)) {
                    args.append(", ").append(RustNames.snake(p.getNameAsString()));
                }
            }
            out.append(handModule()).append("::").append(rust).append("(").append(args).append(")").append(cx.isAsync ? ".await" : "").append("\n");
        } else {
            body(md.getBody().get(), cx.returns.is(Kind.VOID));
            commentsBefore(endLine(md));
        }
        out.append(dyn ? "})\n}\n" : "}\n");
        cx = saved;
    }

    /** Members written by hand: {@code Class#method} to its mode ({@code forward}, {@code omit}) and the reason. */
    static Map<String, String[]> hand = Map.of();

    /** The hand-written module beside this file's: the same path under {@code hand} for {@code plugins}. */
    private String handModule() {
        return "crate::" + types.module(types.topLevel(cx.classQn)).replaceFirst("^plugins::", "hand::");
    }

    /** A function's statements, and what ends it where Rust cannot see that Java's control flow never reaches the end. */
    private void body(BlockStmt b, boolean isVoid) {
        for (Statement s : b.getStatements()) {
            statement(s);
        }
        Statement last = b.getStatements().isEmpty() ? null : b.getStatements().getLast().get();
        if (isVoid) {
            if (!(last instanceof ReturnStmt || last instanceof ThrowStmt)) {
                out.append("Ok(())\n");
            }
        } else if (!endsInValue(last)) {
            out.append("#[allow(unreachable_code)]\n{ unreachable!(\"Java's control flow does not reach here\") }\n");
        }
    }

    private static boolean endsInValue(Statement s) {
        if (s instanceof ReturnStmt || s instanceof ThrowStmt) {
            return true;
        }
        if (s instanceof IfStmt i) {
            return i.getElseStmt().isPresent() && endsInValue(lastOf(i.getThenStmt())) && endsInValue(lastOf(i.getElseStmt().get()));
        }
        if (s instanceof BlockStmt b) {
            return endsInValue(lastOf(b));
        }
        return false;
    }

    private static Statement lastOf(Statement s) {
        if (s instanceof BlockStmt b) {
            return b.getStatements().isEmpty() ? null : b.getStatements().getLast().get();
        }
        return s;
    }

    // ---- statements

    private void block(BlockStmt b, boolean braces) {
        if (braces) {
            out.append("{\n");
        }
        for (Statement s : b.getStatements()) {
            if (s != skipped) {
                statement(s);
            }
        }
        commentsBefore(endLine(b));
        if (braces) {
            out.append("}\n");
        }
    }

    /** A statement that Java allows without braces, in them. */
    private void braced(Statement s) {
        if (s instanceof BlockStmt b) {
            block(b, true);
        } else {
            out.append("{\n");
            statement(s);
            out.append("}\n");
        }
    }

    private String label(String kind) {
        return "'" + kind + (++labels);
    }

    private void statement(Statement s) {
        commentsBefore(line(s));
        ownComment(s, false);
        if (s instanceof BlockStmt b) {
            block(b, true);
            return;
        }
        if (s instanceof ExpressionStmt e) {
            expressionStatement(e.getExpression());
        } else if (s instanceof IfStmt i) {
            ifStatement(i);
            return;
        } else if (s instanceof WhileStmt w) {
            boolean forever = w.getCondition() instanceof BooleanLiteralExpr l && l.getValue();
            loop(forever ? "loop " : "while " + cond(w.getCondition()) + " ", w.getBody(), null, null);
            return;
        } else if (s instanceof DoStmt d) {
            loop("loop ", d.getBody(), null, d.getCondition());
            return;
        } else if (s instanceof ForStmt f) {
            forStatement(f);
            return;
        } else if (s instanceof ForEachStmt f) {
            forEach(f);
            return;
        } else if (s instanceof ReturnStmt r) {
            if (r.getExpression().isPresent()) {
                out.append("return Ok(").append(exprAs(r.getExpression().get(), cx.returns, cx.returnsNullable, cx.returnsElems, false)).append(");\n");
            } else {
                out.append("return Ok(());\n");
            }
        } else if (s instanceof BreakStmt b) {
            String[] target = cx.breaks.peek();
            if (b.getLabel().isPresent() || target == null) {
                out.append(bad(s, "a labelled break")).append(";\n");
            } else if (target[0].equals("switch")) {
                target[3] = "used";
                out.append("break ").append(target[1]).append(";\n");
            } else {
                out.append("break;\n");
            }
        } else if (s instanceof ContinueStmt c) {
            String[] loop = null;
            for (String[] t : cx.breaks) {
                if (t[0].equals("loop")) {
                    loop = t;
                    break;
                }
            }
            if (c.getLabel().isPresent() || loop == null) {
                out.append(bad(s, "a labelled continue")).append(";\n");
            } else if (loop[2] != null) {
                loop[3] = "used";
                out.append("break ").append(loop[2]).append(";\n");
            } else {
                out.append("continue;\n");
            }
        } else if (s instanceof SwitchStmt sw) {
            switchStatement(sw);
            return;
        } else if (s instanceof TryStmt t) {
            tryStatement(t);
            return;
        } else if (s instanceof ThrowStmt t) {
            out.append(raise(fault(t.getExpression()))).append(";\n");
        } else if (s instanceof SynchronizedStmt y) {
            count("synchronized block: the game thread is the only caller, the lock dropped");
            block(y.getBody(), true);
            return;
        } else if (s instanceof EmptyStmt) {
            return;
        } else if (s instanceof AssertStmt) {
            count("assert: dropped, as a JVM without -ea drops it");
        } else {
            out.append(bad(s, "a " + s.getClass().getSimpleName())).append(";\n");
        }
        // Comments inside and at the end of a one-line statement follow it.
        commentsBefore(endLine(s) + 1);
    }

    private String raise(String fault) {
        String top = cx.tries.peek();
        return top == null || top.isEmpty() ? "return Err(" + fault + ")" : "break " + top + " Err(" + fault + ")";
    }

    private static final Set<String> THROWABLES = Set.of("Throwable", "Exception", "Error", "RuntimeException", "NullPointerException",
            "ArithmeticException", "ClassCastException", "IllegalArgumentException", "NumberFormatException", "IllegalStateException",
            "IndexOutOfBoundsException", "ArrayIndexOutOfBoundsException", "StringIndexOutOfBoundsException", "NegativeArraySizeException",
            "NoSuchElementException", "ConcurrentModificationException", "UnsupportedOperationException", "StackOverflowError",
            "GameDatabaseException", "IOException", "SSLException", "CertificateException", "CertificateExpiredException",
            "CertificateNotYetValidException", "InterruptedException");

    private String throwable(Node at, String simple) {
        return THROWABLES.contains(simple) ? "Throwable::" + simple : bad(at, "the exception class " + simple);
    }

    /** The fault a thrown expression is. */
    private String fault(Expression e) {
        if (e instanceof ObjectCreationExpr o && types.of(m.typeOf(o)).is(Kind.FAULT)) {
            String kind = throwable(o, o.getType().getNameAsString());
            if (o.getArguments().isEmpty()) {
                return "Fault::new(" + kind + ")";
            }
            Expression a = o.getArgument(0);
            if (ty(a).is(Kind.STRING)) {
                return "Fault::with(" + kind + ", " + exprAs(a, RustTypes.STRING, false, false, false) + ")";
            }
            return "Fault::with(" + kind + ", " + expr(a) + ".to_string())";
        }
        return expr(e);
    }

    private void ifStatement(IfStmt i) {
        if (i.getCondition() instanceof InstanceOfExpr io && io.getPattern().isPresent() && io.getPattern().get() instanceof com.github.javaparser.ast.expr.TypePatternExpr tp
                && types.of(RustModel.resolve(io.getType())).is(Kind.HANDLE)) {
            // The pattern's variable is in scope where the test held: the then branch.
            count("instanceof with a pattern, an if's whole condition: if let over the downcast");
            String type = ref(types.of(RustModel.resolve(io.getType())).qn());
            String test = nul(io.getExpression()) ? "match " + atom(place(io.getExpression())) + " { Some(x) if cx.instance_of::<" + type + ">(x) => Some(" + q("cx.cast::<" + type + ">(x)") + "), _ => None }"
                    : "{ let x = " + expr(io.getExpression()) + "; if cx.instance_of::<" + type + ">(x) { Some(" + q("cx.cast::<" + type + ">(x)") + ") } else { None } }";
            out.append("if let Some(").append(RustNames.snake(tp.getNameAsString())).append(") = ").append(test).append(" ");
        } else {
            out.append("if ").append(cond(i.getCondition())).append(" ");
        }
        braced(i.getThenStmt());
        if (i.getElseStmt().isPresent()) {
            Statement e = i.getElseStmt().get();
            trim();
            out.append(" else ");
            if (e instanceof IfStmt nested && nested.getComment().isEmpty() && !commentBetween(i.getThenStmt(), nested)) {
                ifStatement(nested);
            } else {
                braced(e);
            }
        }
    }

    /** A switch expression of arrows that each give a value or throw: a match. */
    private String switchExpr(com.github.javaparser.ast.expr.SwitchExpr sw, Ty want, boolean nullable, boolean elems) {
        Ty t = ty(sw.getSelector());
        StringBuilder b = new StringBuilder("match ").append(t.is(Kind.STRING) ? atom(recv(sw.getSelector())) + ".as_str()" : nul(sw.getSelector()) ? q("nn(&" + atom(place(sw.getSelector())) + ")") : expr(sw.getSelector())).append(" {\n");
        boolean hasDefault = false;
        for (SwitchEntry e : sw.getEntries()) {
            List<String> labels = new ArrayList<>();
            for (Expression l : e.getLabels()) {
                labels.add(pattern(l, t));
            }
            hasDefault |= labels.isEmpty();
            b.append(labels.isEmpty() ? "_" : String.join(" | ", labels)).append(" => ");
            if (e.getType() == SwitchEntry.Type.EXPRESSION && e.getStatement(0) instanceof ExpressionStmt es) {
                b.append(exprAs(es.getExpression(), want, nullable, elems, false));
            } else if (e.getType() == SwitchEntry.Type.THROWS_STATEMENT && e.getStatement(0) instanceof ThrowStmt th) {
                b.append(raise(fault(th.getExpression())));
            } else {
                b.append(bad(e, "a switch expression's block"));
            }
            b.append(",\n");
        }
        if (!hasDefault && !t.is(Kind.ENUM)) {
            b.append("_ => ").append(bad(sw, "a switch expression with no default")).append(",\n");
        }
        return b.append("}").toString();
    }

    /** Whether a comment sits before an {@code else if}, which then cannot be written as a chain. */
    private boolean commentBetween(Statement before, Statement after) {
        for (Comment c : comments) {
            if (!written.contains(c) && line(c) < line(after) && line(c) >= endLine(before)) {
                return true;
            }
        }
        return false;
    }

    private void trim() {
        while (out.length() > 0 && out.charAt(out.length() - 1) == '\n') {
            out.setLength(out.length() - 1);
        }
    }

    private static boolean continues(Statement body) {
        for (ContinueStmt c : body.findAll(ContinueStmt.class)) {
            Node p = c.getParentNode().orElse(null);
            boolean inner = false;
            for (; p != null && p != body; p = p.getParentNode().orElse(null)) {
                if (p instanceof WhileStmt || p instanceof ForStmt || p instanceof ForEachStmt || p instanceof DoStmt || p instanceof LambdaExpr
                        || p instanceof BodyDeclaration) {
                    inner = true;
                    break;
                }
            }
            if (!inner) {
                return true;
            }
        }
        return false;
    }

    /** A loop: its head, its body, then what runs after each pass (a {@code for}'s update, a {@code do}'s test). */
    private void loop(String head, Statement body, List<Expression> update, Expression until) {
        boolean after = (update != null && !update.isEmpty()) || until != null;
        String next = after && continues(body) ? label("next") : null;
        String[] target = {"loop", null, next, null};
        cx.breaks.push(target);
        out.append(head).append("{\n");
        if (next != null) {
            out.append(next).append(": ");
            braced(body);
        } else if (body instanceof BlockStmt b) {
            block(b, false);
        } else {
            statement(body);
        }
        cx.breaks.pop();
        if (update != null) {
            for (Expression u : update) {
                expressionStatement(u);
            }
        }
        if (until != null) {
            out.append("if !(").append(expr(until)).append(") { break; }\n");
        }
        out.append("}\n");
    }

    private Statement skipped;

    /** {@code for (Iterator<T> i = xs.iterator(); i.hasNext();) { T x = i.next(); ... }} with no other use of {@code i}: the for-each it spells. */
    private boolean iteratorLoop(ForStmt f) {
        if (f.getInitialization().size() != 1 || !(f.getInitialization().get(0) instanceof VariableDeclarationExpr vd) || vd.getVariables().size() != 1
                || !(vd.getVariable(0).getInitializer().orElse(null) instanceof MethodCallExpr ic) || !ic.getNameAsString().equals("iterator")
                || !ic.getArguments().isEmpty() || ic.getScope().isEmpty() || !f.getUpdate().isEmpty()
                || !(f.getCompare().orElse(null) instanceof MethodCallExpr hc) || !hc.getNameAsString().equals("hasNext")
                || !(f.getBody() instanceof BlockStmt body) || body.getStatements().isEmpty()
                || !(body.getStatement(0) instanceof ExpressionStmt es) || !(es.getExpression() instanceof VariableDeclarationExpr nd) || nd.getVariables().size() != 1
                || !(nd.getVariable(0).getInitializer().orElse(null) instanceof MethodCallExpr nc) || !nc.getNameAsString().equals("next")) {
            return false;
        }
        String iter = vd.getVariable(0).getNameAsString();
        if (f.findAll(NameExpr.class, n -> n.getNameAsString().equals(iter)).size() != 2) {
            return false;
        }
        count("for over an Iterator that only steps: a for over its collection");
        skipped = body.getStatement(0);
        forEachOver(ic.getScope().get(), nd.getVariable(0), f.getBody(), f);
        return true;
    }

    private void forStatement(ForStmt f) {
        if (iteratorLoop(f)) {
            return;
        }
        String range = range(f);
        if (range != null) {
            loop(range, f.getBody(), null, null);
            return;
        }
        out.append("{\n");
        for (Expression i : f.getInitialization()) {
            expressionStatement(i);
        }
        loop(f.getCompare().isPresent() ? "while " + expr(f.getCompare().get()) + " " : "loop ", f.getBody(), f.getUpdate(), null);
        out.append("}\n");
    }

    /** {@code for i in a..b} for a counting loop whose bound cannot change in it, else null. */
    private String range(ForStmt f) {
        if (f.getInitialization().size() != 1 || !(f.getInitialization().get(0) instanceof VariableDeclarationExpr d) || d.getVariables().size() != 1
                || f.getCompare().isEmpty() || f.getUpdate().size() != 1 || !(f.getCompare().get() instanceof BinaryExpr c)) {
            return null;
        }
        VariableDeclarator v = d.getVariable(0);
        String name = v.getNameAsString();
        if (v.getInitializer().isEmpty() || !v.getType().asString().equals("int") || !(c.getLeft() instanceof NameExpr l) || !l.getNameAsString().equals(name)) {
            return null;
        }
        Expression u = f.getUpdate().get(0);
        boolean plusOne = u instanceof UnaryExpr x && x.getExpression() instanceof NameExpr n && n.getNameAsString().equals(name)
                && (x.getOperator() == UnaryExpr.Operator.POSTFIX_INCREMENT || x.getOperator() == UnaryExpr.Operator.PREFIX_INCREMENT);
        String op = c.getOperator() == BinaryExpr.Operator.LESS ? ".." : c.getOperator() == BinaryExpr.Operator.LESS_EQUALS ? "..=" : null;
        if (!plusOne || op == null || assignedNames(f.getBody()).contains(name)) {
            return null;
        }
        Expression bound = c.getRight();
        Set<String> assigned = assignedNames(RustModel.callableOf(f));
        boolean stable = bound instanceof IntegerLiteralExpr
                || (bound instanceof NameExpr n && m.lookup(n.getNameAsString(), n, n).local() != null && !assigned.contains(n.getNameAsString()))
                || (bound instanceof FieldAccessExpr fa && fa.getNameAsString().equals("length") && fa.getScope() instanceof NameExpr n
                        && m.lookup(n.getNameAsString(), n, n).local() != null && !assigned.contains(n.getNameAsString()) && ty(fa.getScope()).is(Kind.ARR));
        if (!stable || !ty(bound).equals(RustTypes.I32)) {
            return null;
        }
        return "for " + RustNames.snake(name) + " in " + atom(exprAs(v.getInitializer().get(), RustTypes.I32, false, false, false)) + op + atom(expr(bound)) + " ";
    }

    private void forEach(ForEachStmt f) {
        forEachOver(f.getIterable(), f.getVariable().getVariable(0), f.getBody(), f);
    }

    private void forEachOver(Expression it, VariableDeclarator v, Statement body, Statement f) {
        Ty t = ty(it);
        String items;
        if (it instanceof MethodCallExpr c && c.getScope().isPresent() && ty(c.getScope().get()).is(Kind.MAP) && c.getArguments().isEmpty()
                && Set.of("entrySet", "keySet", "values").contains(c.getNameAsString())) {
            items = recv(c.getScope().get()) + "." + Map.of("entrySet", "entries", "keySet", "keys", "values", "values").get(c.getNameAsString()) + "()";
        } else if (it instanceof MethodCallExpr c && c.getNameAsString().equals("toArray") && c.getScope().isPresent() && stream(c.getScope().get()) != null) {
            items = stream(c.getScope().get());
        } else if (it instanceof MethodCallExpr c && c.getNameAsString().equals("subList") && c.getArguments().size() == 2 && c.getScope().isPresent()
                && ty(c.getScope().get()).is(Kind.LIST)) {
            count("List.subList iterated: a copy of the range");
            items = q(recv(c.getScope().get()) + ".sub_list(" + value(c.getArgument(0), RustTypes.I32) + ", " + value(c.getArgument(1), RustTypes.I32) + ")") + ".to_vec()";
        } else if (t.is(Kind.ARR) || t.is(Kind.LIST) || t.is(Kind.SET)) {
            items = recv(it) + ".to_vec()";
        } else if (t.is(Kind.HANDLE)) {
            Ty elem = types.of(RustModel.resolve(v.getType()));
            String getter = facade.field(t.qn(), "iterate", new Ty(Kind.LIST, null, null, List.of(elem)), false, null, false);
            items = q(recv(it) + "." + getter + "(cx)") + ".to_vec()";
        } else {
            items = bad(f, "a for over " + t.kind());
        }
        boolean mut = assignedNames(body).contains(v.getNameAsString());
        Local var = m.localOf(RustModel.callableOf(f), v);
        boolean wants = var != null && var.decl() == v && m.isNullable(var.slot());
        boolean gives = (t.is(Kind.ARR) || t.is(Kind.LIST)) && elemNul(it);
        if (wants && !gives) {
            items += ".into_iter().map(Some)";
        } else if (gives && !wants) {
            items += ".into_iter().flatten()";
            count("for over an array with nulls into a variable never null: the nulls skipped");
        }
        loop("for " + (mut ? "mut " : "") + RustNames.snake(v.getNameAsString()) + " in " + items + " ", body, null, null);
    }

    private static boolean terminates(Statement s) {
        return s instanceof BreakStmt || s instanceof ReturnStmt || s instanceof ThrowStmt || s instanceof ContinueStmt
                || (s instanceof BlockStmt b && !b.getStatements().isEmpty() && terminates(b.getStatements().getLast().get()));
    }

    private final Set<VariableDeclarator> switchLocals = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());

    private void switchStatement(SwitchStmt sw) {
        Ty t0 = ty(sw.getSelector());
        if (t0.is(Kind.UNKNOWN) && sw.getSelector() instanceof MethodCallExpr sc && m.method(sc) != null) {
            t0 = types.of(m.method(sc).getReturnType());
        } else if (t0.is(Kind.UNKNOWN) && sw.getSelector() instanceof NameExpr sn && m.lookup(sn.getNameAsString(), sn, sn).local() != null) {
            t0 = types.of(RustModel.resolve(m.lookup(sn.getNameAsString(), sn, sn).local().type()));
        }
        Ty t = t0;
        String selector = t.is(Kind.STRING) ? atom(recv(sw.getSelector())) + ".as_str()" : nul(sw.getSelector()) ? recv(sw.getSelector()) : expr(sw.getSelector());
        if (t.is(Kind.STRING)) {
            count("switch on a string: a match on its str");
        }
        // A local declared in one case is in scope in those after it.
        for (int i = 0; i < sw.getEntries().size(); i++) {
            for (Statement st : sw.getEntry(i).getStatements()) {
                if (!(st instanceof ExpressionStmt es) || !(es.getExpression() instanceof VariableDeclarationExpr d)) {
                    continue;
                }
                for (VariableDeclarator v : d.getVariables()) {
                    boolean later = false;
                    for (int j = i + 1; j < sw.getEntries().size() && !later; j++) {
                        boolean own = !sw.getEntry(j).findAll(VariableDeclarator.class, o -> o.getNameAsString().equals(v.getNameAsString())).isEmpty();
                        later |= !own && !sw.getEntry(j).findAll(NameExpr.class, n -> n.getNameAsString().equals(v.getNameAsString())).isEmpty();
                    }
                    if (later && switchLocals.add(v)) {
                        count("local declared in one switch case and used in another: declared before the match");
                        Local l = m.localOf(RustModel.callableOf(d), v);
                        Ty lt = types.of(RustModel.resolve(v.getType()));
                        out.append("let mut ").append(RustNames.snake(v.getNameAsString())).append(": ").append(l == null ? render(lt, false, false) : renderSlot(lt, l.slot())).append(";\n");
                    }
                }
            }
        }
        String label = label("sw");
        String[] target = {"switch", label, null, null};
        cx.breaks.push(target);
        StringBuilder mine = out;
        out = new StringBuilder();
        List<SwitchEntry> entries = sw.getEntries();
        StringBuilder defaultArm = null;
        boolean hasDefault = false;
        List<String> pending = new ArrayList<>();
        boolean pendingDefault = false;
        for (int i = 0; i < entries.size(); i++) {
            SwitchEntry e = entries.get(i);
            commentsBefore(line(e));
            for (Expression l : e.getLabels()) {
                pending.add(pattern(l, t));
            }
            if (e.getLabels().isEmpty()) {
                pendingDefault = true;
            }
            boolean arrow = e.getType() != SwitchEntry.Type.STATEMENT_GROUP;
            if (!arrow && e.getStatements().isEmpty() && i < entries.size() - 1) {
                continue;
            }
            StringBuilder arm = new StringBuilder();
            StringBuilder before = out;
            out = arm;
            out.append(pendingDefault ? "_" : pending.stream().filter(p -> p.startsWith("_ if ")).findFirst().orElse(String.join(" | ", pending))).append(" => {\n");
            // A case that falls through runs the cases after it, to the first that ends.
            boolean fell = false;
            for (int j = i; j < entries.size(); j++) {
                List<Statement> body = new ArrayList<>(entries.get(j).getStatements());
                boolean ends = arrow || (!body.isEmpty() && terminates(body.get(body.size() - 1)));
                if (!arrow && !body.isEmpty() && body.get(body.size() - 1) instanceof BreakStmt b && b.getLabel().isEmpty()) {
                    body.remove(body.size() - 1);
                }
                if (j > i) {
                    fell = true;
                }
                for (Statement s : body) {
                    if (s instanceof BlockStmt b && body.size() == 1) {
                        block(b, false);
                    } else if (s instanceof BlockStmt b && !b.getStatements().isEmpty() && b.getStatements().getLast().get() instanceof BreakStmt k
                            && k.getLabel().isEmpty() && s == body.get(body.size() - 1)) {
                        out.append("{\n");
                        for (int n = 0; n < b.getStatements().size() - 1; n++) {
                            statement(b.getStatement(n));
                        }
                        out.append("}\n");
                    } else if (arrow && s instanceof ExpressionStmt) {
                        statement(s);
                    } else {
                        statement(s);
                    }
                }
                if (ends) {
                    break;
                }
            }
            if (fell) {
                count("switch case that falls through: the cases after it repeated in its arm");
            }
            out.append("}\n");
            out = before;
            if (pendingDefault) {
                defaultArm = arm;
                hasDefault = true;
            } else {
                out.append(arm);
            }
            pending = new ArrayList<>();
            pendingDefault = false;
        }
        if (hasDefault) {
            out.append(defaultArm);
        } else {
            out.append("_ => {}\n");
        }
        commentsBefore(endLine(sw));
        StringBuilder arms = out;
        out = mine;
        cx.breaks.pop();
        boolean labelled = target[3] != null;
        if (labelled) {
            count("break inside a switch case: a labelled block around the match");
        }
        out.append(labelled ? label + ": {\n" : "").append("match ").append(selector).append(" {\n").append(arms).append("}\n").append(labelled ? "}\n" : "");
    }

    private String pattern(Expression l, Ty selector) {
        if (selector.is(Kind.ENUM)) {
            return ref(selector.qn()) + "::" + (l instanceof NameExpr n ? n.getNameAsString() : l instanceof FieldAccessExpr f ? f.getNameAsString() : bad(l, "an enum case label"));
        }
        if (l instanceof StringLiteralExpr s) {
            return RustNames.literal(s.asString());
        }
        if (l instanceof CharLiteralExpr c) {
            return charLiteral(c);
        }
        Ty want = selector.is(Kind.PRIM) || selector.is(Kind.STRING) ? selector : RustTypes.I32;
        String c = constExpr(l, want);
        if (c == null && l instanceof NameExpr n) {
            // A final instance field with a constant initializer is a constant to Java: the label is its value.
            Ref r = m.lookup(n.getNameAsString(), n, n);
            TypeDeclaration<?> owner = r.fieldOwner() == null || r.fieldStatic() ? null : m.typeDecls.get(r.fieldOwner());
            for (VariableDeclarator v : owner == null ? List.<VariableDeclarator>of() : vars(owner, false)) {
                if (v.getNameAsString().equals(n.getNameAsString()) && ((FieldDeclaration) v.getParentNode().get()).isFinal() && v.getInitializer().isPresent()
                        && constExpr(v.getInitializer().get(), want) != null) {
                    return constExpr(v.getInitializer().get(), want) + " /* " + n.getNameAsString() + " */";
                }
            }
        }
        return c != null ? c : "_ if " + bad(l, "a case label that is no constant");
    }

    private void tryStatement(TryStmt t) {
        List<String> closes = new ArrayList<>();
        for (Expression r : t.getResources()) {
            String close = null;
            if (r instanceof VariableDeclarationExpr vd && vd.getVariables().size() == 1 && vd.getVariable(0).getInitializer().isPresent()) {
                Ty rt = types.of(RustModel.resolve(vd.getVariable(0).getType()));
                try {
                    for (var u : RustModel.resolve(vd.getVariable(0).getType()).asReferenceType().getTypeDeclaration().orElseThrow().getAllMethods()) {
                        if (rt.is(Kind.HANDLE) && u.getName().equals("close") && u.getNoParams() == 0 && close == null) {
                            close = RustNames.snake(vd.getVariable(0).getNameAsString()) + "." + facade.method(rt.qn(), u.getDeclaration()) + "(cx)";
                        }
                    }
                } catch (RuntimeException x) {
                    close = null;
                }
            }
            if (close == null) {
                out.append(bad(t, "try with a resource that is no handle with a close()")).append(";\n");
                return;
            }
            closes.add(0, close);
        }
        if (!closes.isEmpty()) {
            // Each resource is closed when the body ends, however it ends, before a catch or the finally runs.
            count("try with resources: the resource closed after the body, before what the body threw goes on");
            out.append("{\n");
            for (Expression r : t.getResources()) {
                expressionStatement(r);
            }
        }
        boolean escapes = !t.getTryBlock().findAll(ReturnStmt.class, r -> RustModel.returnsFrom(r) == RustModel.returnsFrom(t)).isEmpty()
                || !t.getTryBlock().findAll(BreakStmt.class).isEmpty() || !t.getTryBlock().findAll(ContinueStmt.class).isEmpty();
        if (t.getFinallyBlock().isPresent() && escapes) {
            out.append(bad(t, "a finally around a return or break")).append(";\n");
            return;
        }
        count(escapes ? "try/catch whose body returns or breaks: a labelled block" : "try/catch: its body a closure or async block");
        String id = String.valueOf(++labels);
        String caught = "caught" + id;
        out.append("let ").append(caught).append(": Result<()> = ");
        if (escapes) {
            String label = "'try" + id;
            cx.tries.push(label);
            out.append(label).append(": {\n");
            block(t.getTryBlock(), false);
            out.append("Ok(())\n};\n");
        } else {
            cx.tries.push("");
            Deque<String[]> breaks = cx.breaks;
            cx.breaks = new ArrayDeque<>();
            out.append(cx.isAsync && !cx.closure ? "async {\n" : "(|| -> Result<()> {\n");
            block(t.getTryBlock(), false);
            out.append(cx.isAsync && !cx.closure ? "Ok(())\n}.await;\n" : "Ok(())\n})();\n");
            cx.breaks = breaks;
        }
        cx.tries.pop();
        for (String close : closes) {
            out.append(q(close)).append(";\n");
        }
        if (!t.getCatchClauses().isEmpty()) {
            String var = RustNames.snake(t.getCatchClauses().get(0).getParameter().getNameAsString());
            out.append("if let Err(").append(var).append(") = ").append(caught).append(" {\n");
            boolean first = true;
            for (CatchClause c : t.getCatchClauses()) {
                commentsBefore(line(c));
                List<String> kinds = new ArrayList<>();
                com.github.javaparser.ast.type.Type ct = c.getParameter().getType();
                List<com.github.javaparser.ast.type.Type> each = ct.isUnionType() ? new ArrayList<>(ct.asUnionType().getElements()) : List.of(ct);
                for (com.github.javaparser.ast.type.Type one : each) {
                    String simple = one.asString().substring(one.asString().lastIndexOf('.') + 1);
                    kinds.add(var + ".is(" + throwable(c, simple) + ")");
                }
                out.append(first ? "" : " else ").append("if ").append(String.join(" || ", kinds)).append(" {\n");
                String own = RustNames.snake(c.getParameter().getNameAsString());
                if (!own.equals(var)) {
                    out.append("let ").append(own).append(" = ").append(var).append(".clone();\n");
                }
                block(c.getBody(), false);
                out.append("}");
                first = false;
            }
            out.append(" else {\n").append(raise(var)).append(";\n}\n}\n");
        } else {
            out.append("let rethrown = ").append(caught).append(";\n");
        }
        if (t.getFinallyBlock().isPresent()) {
            block(t.getFinallyBlock().get(), true);
        }
        if (t.getCatchClauses().isEmpty()) {
            out.append(q("rethrown")).append(";\n");
        }
        if (!closes.isEmpty()) {
            out.append("}\n");
        }
    }

    private void expressionStatement(Expression e) {
        if (e instanceof VariableDeclarationExpr d) {
            Set<String> assigned = assignedNames(RustModel.callableOf(d));
            for (VariableDeclarator v : d.getVariables()) {
                String name = v.getNameAsString();
                if (name.equals("_")) {
                    out.append("let _ = ").append(expr(v.getInitializer().get())).append(";\n");
                    continue;
                }
                Local l = m.localOf(RustModel.callableOf(d), v);
                if (switchLocals.contains(v)) {
                    if (v.getInitializer().isPresent()) {
                        Ty st = types.of(RustModel.resolve(v.getType()));
                        String slot0 = l == null ? null : l.slot();
                        out.append(RustNames.snake(name)).append(" = ").append(exprAs(v.getInitializer().get(), st, m.isNullable(slot0), m.isNullable(slot0 + "[]"), false)).append(";\n");
                    }
                    continue;
                }
                ResolvedType rt = RustModel.resolve(v.getType());
                Ty t = rt == null && v.getInitializer().isPresent() ? ty(v.getInitializer().get()) : types.of(rt);
                String slot = l == null ? null : l.slot();
                boolean nullable = m.isNullable(slot);
                boolean elems = m.isNullable(slot + "[]");
                boolean mut = assigned.contains(name) || v.getInitializer().isEmpty();
                out.append("let ").append(mut ? "mut " : "").append(RustNames.snake(name));
                if (!t.is(Kind.UNKNOWN) && !t.is(Kind.FN) && !t.is(Kind.NULL)) {
                    out.append(": ").append(render(t, nullable, elems));
                }
                if (v.getInitializer().isPresent()) {
                    out.append(" = ").append(exprAs(v.getInitializer().get(), t, nullable, elems, false));
                } else if (defaultOf(t, nullable) != null) {
                    out.append(" = ").append(defaultOf(t, nullable));
                } else if (assignedInTry(v)) {
                    count("local assigned first in a try: it starts unset()");
                    out.append(" = unset()");
                }
                out.append(";\n");
            }
        } else if (e instanceof AssignExpr a) {
            out.append(assign(a)).append(";\n");
        } else if (e instanceof UnaryExpr u && step(u) != null) {
            out.append(step(u)).append(";\n");
        } else {
            out.append(expr(e)).append(";\n");
        }
    }

    /** Whether a local declared with no value is assigned in the body of a {@code try} that starts after it. */
    private static boolean assignedInTry(VariableDeclarator v) {
        Node scope = RustModel.callableOf(v);
        for (AssignExpr a : scope.findAll(AssignExpr.class)) {
            if (!(a.getTarget() instanceof NameExpr n) || !n.getNameAsString().equals(v.getNameAsString())) {
                continue;
            }
            for (Node p = a.getParentNode().orElse(null); p != null && p != scope; p = p.getParentNode().orElse(null)) {
                if (p instanceof TryStmt t && inside(a, t.getTryBlock()) && !inside(v, t)) {
                    return true;
                }
            }
        }
        return false;
    }

    // ---- expressions

    private Ty ty(Expression e) {
        return types.of(m.typeOf(e));
    }

    /** Whether an expression can be {@code null}: its Rust type is an {@code Option}. */
    private boolean nul(Expression e) {
        if (e instanceof NullLiteralExpr) {
            return true;
        }
        if (e instanceof EnclosedExpr p) {
            return nul(p.getInner());
        }
        if (e instanceof CastExpr c) {
            return !c.getType().isPrimitiveType() && nul(c.getExpression());
        }
        if (e instanceof ConditionalExpr c) {
            return nul(c.getThenExpr()) || nul(c.getElseExpr());
        }
        if (e instanceof AssignExpr a) {
            return nul(a.getTarget());
        }
        if (e instanceof MethodCallExpr c) {
            String key = m.graph.resolve(c);
            if (key != null && RustModel.nullAnswer(key)) {
                return true;
            }
            if (key != null && pureAccessorKey(key)) {
                return false;
            }
        }
        if (e instanceof NameExpr n && cx.plain.contains(n.getNameAsString())) {
            return m.isNullable(m.slotOf(e));
        }
        return m.isNullable(m.slotOf(e));
    }

    private boolean pureAccessorKey(String key) {
        return pureAccessor(key);
    }

    private boolean elemNul(Expression e) {
        if (e instanceof EnclosedExpr p) {
            return elemNul(p.getInner());
        }
        if (e instanceof ArrayCreationExpr a) {
            return a.getInitializer().isEmpty() ? !a.getElementType().isPrimitiveType() : a.getInitializer().get().getValues().stream().anyMatch(this::nul);
        }
        if (e instanceof MethodCallExpr c && c.getNameAsString().equals("clone") && c.getArguments().isEmpty() && c.getScope().isPresent() && ty(c.getScope().get()).is(Kind.ARR)) {
            return elemNul(c.getScope().get());
        }
        String s = m.slotOf(e);
        if (s != null && RustModel.library(s)) {
            return false;
        }
        return s != null && m.isNullable(s + "[]");
    }

    /** A fallible expression's value: {@code ?}, or inside a labelled {@code try} the break to its handler. */
    private String q(String x) {
        String top = cx.tries.peek();
        return top == null || top.isEmpty() ? x + "?" : "tri!(" + top + ", " + x + ")";
    }

    /** An expression that can stand as an operand or a receiver: in parentheses when it has a space outside any bracket. */
    static String atom(String text) {
        int depth = 0;
        boolean quote = false;
        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);
            if (quote) {
                if (c == '\\') {
                    i++;
                } else if (c == '"') {
                    quote = false;
                }
            } else if (c == '"') {
                quote = true;
            } else if (c == '(' || c == '[' || c == '{') {
                depth++;
            } else if (c == ')' || c == ']' || c == '}') {
                depth--;
            } else if ((c == ' ' || (c == '-' && i == 0) || (c == '!' && i == 0) || (c == '&' && i == 0)) && depth == 0) {
                return "(" + text + ")";
            }
        }
        return text;
    }

    private static String charLiteral(CharLiteralExpr c) {
        String v = c.getValue();
        return v.equals("\"") ? "'\"'" : "'" + v.replace("\\u", "\\u{").replaceAll("(\\\\u\\{[0-9a-fA-F]{4})", "$1}") + "'";
    }

    /** A string expression as a {@code &str}. */
    private String strRef(Expression e) {
        if (e instanceof StringLiteralExpr s) {
            return RustNames.literal(s.asString());
        }
        if (e instanceof EnclosedExpr p) {
            return strRef(p.getInner());
        }
        String c = constOf(e);
        if (c != null) {
            return c;
        }
        if (nul(e)) {
            return "&" + q("nn(&" + place(e) + ")");
        }
        return "&" + atom(place(e));
    }

    /** The constant a name or field access reads, or null. */
    private String constOf(Expression e) {
        if (e instanceof NameExpr n) {
            Ref r = m.lookup(n.getNameAsString(), n, n);
            if (r.local() == null && r.fieldOwner() != null && r.fieldStatic()) {
                return constantRef(r.fieldOwner(), n.getNameAsString());
            }
        } else if (e instanceof FieldAccessExpr f && !(f.getScope() instanceof ThisExpr)) {
            Ref r = fieldRef(f);
            if (r != null && r.fieldOwner() != null && r.fieldStatic()) {
                return constantRef(r.fieldOwner(), f.getNameAsString());
            }
        }
        return null;
    }

    /** An expression where it is read in place: a variable without the clone its value takes. */
    private String place(Expression e) {
        if (e instanceof NameExpr n) {
            return name(n, false);
        }
        if (e instanceof EnclosedExpr p) {
            return place(p.getInner());
        }
        return expr(e);
    }

    /** An expression as the receiver of a call: unwrapped when it can be {@code null}. */
    private String recv(Expression e) {
        if (nul(e)) {
            count("dereference of a nullable: nn(&x)?");
            return q("nn(&" + place(e) + ")");
        }
        return atom(place(e));
    }

    private String cast(String text, Ty have, Ty want, Expression e) {
        if (have.name().equals(want.name())) {
            return text;
        }
        Expression bare = e instanceof EnclosedExpr p ? p.getInner() : e;
        if (bare instanceof IntegerLiteralExpr && want.integer()) {
            // A hex literal is written as its int: widened, it keeps that int's sign.
            return text.contains(" as i32") && !want.name().equals("i32") ? "(" + text + ") as " + want.name() : text;
        }
        if (bare instanceof IntegerLiteralExpr i && want.floating() && i.getValue().matches("[0-9_]+")) {
            return text + ".0";
        }
        if (want.name().equals("char")) {
            return "char::from_u32(" + atom(text) + " as u32).unwrap_or('\\0')";
        }
        if (have.name().equals("bool") || want.name().equals("bool")) {
            return text;
        }
        return atom(text) + " as " + want.name();
    }

    /** An expression as a value of {@code want}: widened, wrapped in {@code Some}, unwrapped, lent or cloned as that takes. */
    private String exprAs(Expression e, Ty want, boolean nullable, boolean elemNullable, boolean borrow) {
        if (e instanceof EnclosedExpr p && (p.getInner() instanceof LiteralExpr || p.getInner() instanceof NameExpr || p.getInner() instanceof ConditionalExpr)) {
            return exprAs(p.getInner(), want, nullable, elemNullable, borrow);
        }
        if (e instanceof NullLiteralExpr) {
            return "None";
        }
        if (e instanceof LambdaExpr l) {
            return closure(l, true, null);
        }
        if (e instanceof com.github.javaparser.ast.expr.SwitchExpr sw) {
            return switchExpr(sw, want, nullable, elemNullable);
        }
        if (e instanceof ArrayInitializerExpr a) {
            return arrayOf(a, want, elemNullable);
        }
        if (e instanceof ArrayCreationExpr a) {
            String made = arrayCreate(a, want.is(Kind.ARR) ? want : ty(a), elemNullable);
            return nullable ? "Some(" + made + ")" : made;
        }
        if (e instanceof ConditionalExpr c && want.is(Kind.STRING) && borrow) {
            String then = exprAs(c.getThenExpr(), want, nullable, elemNullable, true);
            String otherwise = exprAs(c.getElseExpr(), want, nullable, elemNullable, true);
            if (then.contains("(") || otherwise.contains("(")) {
                // A branch that makes its string would lend a temporary: the string is made, then lent.
                String owned = "(if " + expr(c.getCondition()) + " { " + exprAs(c.getThenExpr(), want, nullable, elemNullable, false) + " } else { "
                        + exprAs(c.getElseExpr(), want, nullable, elemNullable, false) + " })";
                return nullable ? owned + ".as_deref()" : "&" + owned;
            }
        }
        if (e instanceof ConditionalExpr c && !want.is(Kind.UNKNOWN)) {
            return "if " + expr(c.getCondition()) + " { " + exprAs(c.getThenExpr(), want, nullable, elemNullable, borrow) + " } else { "
                    + exprAs(c.getElseExpr(), want, nullable, elemNullable, borrow) + " }";
        }
        Ty have = e instanceof MethodCallExpr cl && cl.getNameAsString().equals("clone") && cl.getArguments().isEmpty() && cl.getScope().isPresent()
                && ty(cl.getScope().get()).is(Kind.ARR) ? ty(cl.getScope().get()) : ty(e);
        boolean hn = nul(e);
        if (want.is(Kind.STRING) && have.is(Kind.STRING)) {
            if (borrow) {
                if (hn) {
                    return nullable ? atom(place(e)) + ".as_deref()" : strRef(e);
                }
                return nullable ? "Some(" + strRef(e) + ")" : strRef(e);
            }
            String c = e instanceof StringLiteralExpr s ? RustNames.literal(s.asString()) : constOf(e);
            if (c != null) {
                return nullable ? "Some(" + c + ".to_string())" : c + ".to_string()";
            }
        }
        if (want.is(Kind.OPT) && have.is(Kind.OPT)) {
            return expr(e);
        }
        if (e instanceof ObjectCreationExpr o && want.is(Kind.LIST) && o.getArguments().size() == 1 && !elemNullable && o.getAnonymousClassBody().isEmpty()) {
            Expression from = o.getArgument(0);
            Expression inner = from instanceof MethodCallExpr mc && mc.getNameAsString().equals("asList") && mc.getArguments().size() == 1 ? mc.getArgument(0) : from;
            if ((ty(inner).is(Kind.ARR) || ty(inner).is(Kind.LIST)) && !ty(inner).arg(0).is(Kind.PRIM) && elemNul(inner)) {
                count("new list of what is never null from a collection that allows nulls: present(..)");
                String made = "List::from_vec(" + q("present(" + recv(inner) + ".to_vec())") + ")";
                return nullable ? "Some(" + made + ")" : made;
            }
        }
        String text = expr(e);
        if (want.is(Kind.PRIM) && have.is(Kind.PRIM) && !hn) {
            text = cast(text, have, want, e);
        }
        if (want.is(Kind.HANDLE) && have.is(Kind.HANDLE) && !want.qn().equals(have.qn())) {
            facade.upcast(have.qn(), want.qn());
            text = hn ? atom(text) + ".map(Into::into)" : atom(text) + ".into()";
        }
        if ((want.is(Kind.ARR) || want.is(Kind.LIST)) && have.is(want.kind()) && !have.arg(0).is(Kind.PRIM) && !hn && elemNul(e) != elemNullable
                && !(e instanceof ObjectCreationExpr)) {
            // Only an array nothing else holds may change its elements' type: a copy of a shared one would lose Java's aliasing.
            boolean fresh = e instanceof MethodCallExpr mc && (mc.getNameAsString().equals("toArray") || mc.getNameAsString().equals("clone"));
            if (fresh && elemNullable) {
                count("new array from toArray, its elements made Options for where it goes");
                text = atom(text) + ".some()";
            } else if (fresh && want.is(Kind.ARR)) {
                count("new array of what is never null from one that allows nulls: present()");
                text = q(atom(text) + ".present()");
            } else {
                text = bad(e, "an array whose elements' nullness differs from its target's");
            }
        }
        if (hn && !nullable) {
            count("nullable given where the target is never null: nn(&x)?");
            text = q("nn(&" + atom(place(e)) + ")");
            if (want.is(Kind.PRIM) && have.is(Kind.PRIM)) {
                text = cast(text, have, want, e);
            }
        } else if (!hn && nullable && !want.is(Kind.OPT)) {
            text = "Some(" + text + ")";
        }
        return borrow && want.is(Kind.STRING) && !nullable ? "&" + atom(text) : text;
    }

    private String arrayOf(ArrayInitializerExpr a, Ty want, boolean elemNullable) {
        Ty elem = want.is(Kind.ARR) ? want.arg(0) : RustTypes.UNKNOWN;
        StringBuilder b = new StringBuilder("arr![");
        for (Expression v : a.getValues()) {
            b.append(exprAs(v, elem, elemNullable, false, false)).append(", ");
        }
        return b.append("]").toString();
    }

    private String arrayCreate(ArrayCreationExpr a, Ty want, boolean elemNullable) {
        if (a.getInitializer().isPresent()) {
            return arrayOf(a.getInitializer().get(), want, elemNullable);
        }
        Ty t = want;
        String fill = null;
        List<String> sizes = new ArrayList<>();
        for (var level : a.getLevels()) {
            sizes.add(level.getDimension().map(d -> exprAs(d, RustTypes.I32, false, false, false)).orElse(null));
            t = t.arg(0);
        }
        if (sizes.contains(null)) {
            return bad(a, "an array creation with an open dimension");
        }
        fill = t.is(Kind.PRIM) ? defaultOf(t, false) : "None";
        if (!t.is(Kind.PRIM) && !elemNullable) {
            count("array of references made empty: its elements are Options");
        }
        String made = fill;
        for (int i = sizes.size() - 1; i >= 0; i--) {
            made = q("Arr::filled(" + sizes.get(i) + ", " + made + ")");
        }
        return made;
    }

    private String literalText(LiteralExpr l) {
        if (l instanceof StringLiteralExpr s) {
            return RustNames.literal(s.asString()) + ".to_string()";
        }
        if (l instanceof CharLiteralExpr c) {
            return charLiteral(c);
        }
        if (l instanceof IntegerLiteralExpr i) {
            String v = i.getValue().replace("_", "");
            if (v.length() > 1 && v.startsWith("0") && v.matches("[0-7]+")) {
                return "0o" + v.substring(1);
            }
            return v.startsWith("0x") || v.startsWith("0X") ? "0x" + v.substring(2) + "_u32 as i32" : v;
        }
        if (l instanceof LongLiteralExpr i) {
            return i.getValue().replaceAll("[lL_]", "") + "_i64";
        }
        if (l instanceof DoubleLiteralExpr d) {
            String v = d.getValue().replace("_", "");
            boolean f = v.endsWith("f") || v.endsWith("F");
            v = v.replaceAll("[dDfF]$", "");
            if (!v.contains(".") && !v.contains("e") && !v.contains("E")) {
                v = v + ".0";
            }
            if (v.endsWith(".")) {
                v = v + "0";
            }
            return f ? v + "_f32" : v;
        }
        if (l instanceof BooleanLiteralExpr b) {
            return String.valueOf(b.getValue());
        }
        if (l instanceof NullLiteralExpr) {
            return "None";
        }
        return bad(l, "a " + l.getClass().getSimpleName());
    }

    private String expr(Expression e) {
        if (e instanceof LiteralExpr l) {
            return literalText(l);
        }
        if (e instanceof NameExpr n) {
            return name(n, true);
        }
        if (e instanceof EnclosedExpr p) {
            return "(" + expr(p.getInner()) + ")";
        }
        if (e instanceof FieldAccessExpr f) {
            return fieldAccess(f);
        }
        if (e instanceof MethodCallExpr c) {
            return call(c);
        }
        if (e instanceof ObjectCreationExpr o) {
            return create(o);
        }
        if (e instanceof BinaryExpr b) {
            return binary(b);
        }
        if (e instanceof UnaryExpr u) {
            return unary(u);
        }
        if (e instanceof AssignExpr a) {
            count("assignment used as a value");
            Place p = placeOf(a.getTarget());
            return "{ " + assign(a) + "; " + p.get + " }";
        }
        if (e instanceof ConditionalExpr c) {
            Ty t = ty(c);
            boolean n = nul(c);
            return "if " + expr(c.getCondition()) + " { " + exprAs(c.getThenExpr(), t, n, false, false) + " } else { " + exprAs(c.getElseExpr(), t, n, false, false) + " }";
        }
        if (e instanceof CastExpr c) {
            return castExpr(c);
        }
        if (e instanceof InstanceOfExpr i) {
            Ty t = types.of(RustModel.resolve(i.getType()));
            if (i.getPattern().isPresent() && t.is(Kind.HANDLE) && patterns.containsKey(i)) {
                return patterns.get(i);
            }
            if (i.getPattern().isPresent() || !t.is(Kind.HANDLE)) {
                return bad(e, "instanceof of a " + t.kind() + (i.getPattern().isPresent() ? " with a pattern" : ""));
            }
            count("instanceof: Cx::instance_of");
            return nul(i.getExpression()) ? atom(place(i.getExpression())) + (ty(i.getExpression()).copy() ? "" : ".as_ref()") + ".is_some_and(|x| cx.instance_of::<" + ref(t.qn()) + ">(x" + (ty(i.getExpression()).copy() ? "" : ".clone()") + "))"
                    : "cx.instance_of::<" + ref(t.qn()) + ">(" + expr(i.getExpression()) + ")";
        }
        if (e instanceof ArrayAccessExpr a) {
            return q(recv(a.getName()) + ".get(" + exprAs(a.getIndex(), RustTypes.I32, false, false, false) + ")");
        }
        if (e instanceof ArrayCreationExpr a) {
            return arrayCreate(a, ty(a), false);
        }
        if (e instanceof ArrayInitializerExpr a) {
            return arrayOf(a, RustTypes.UNKNOWN, false);
        }
        if (e instanceof ThisExpr) {
            if (cx.captures != null || !cx.instance || !cx.selfExpr.equals("self") || cx.enumSelf) {
                return cx.enumSelf ? "self" : cx.selfExpr.equals("this") && cx.captures == null ? "this.clone()" : bad(e, "this as a value in an anonymous class or a constructor");
            }
            return "self.rc()";
        }
        if (e instanceof LambdaExpr l) {
            return closure(l, true, null);
        }
        if (e instanceof ClassExpr c) {
            return RustNames.literal(c.getType().asString()) + ".to_string()";
        }
        if (e instanceof MethodReferenceExpr) {
            count("method reference");
        }
        return bad(e, "a " + e.getClass().getSimpleName());
    }

    /** A condition: a {@code Boolean} that can be null unboxed. */
    private String cond(Expression e) {
        return nul(e) ? exprAs(e, RustTypes.prim("bool"), false, false, false) : expr(e);
    }

    private String castExpr(CastExpr c) {
        Ty want = types.of(RustModel.resolve(c.getType()));
        Ty have = ty(c.getExpression());
        if (want.is(Kind.PRIM) && have.is(Kind.PRIM)) {
            String inner = nul(c.getExpression()) ? q("nn(&" + place(c.getExpression()) + ")") : expr(c.getExpression());
            return cast(inner, have, want, c.getExpression());
        }
        if (want.is(Kind.PRIM) && c.getExpression() instanceof MethodCallExpr && (have.is(Kind.TYPEVAR) || have.is(Kind.OBJECT) || have.is(Kind.UNKNOWN))) {
            // (int) of a call that returns its own type variable: Java infers the box, and unboxes it.
            turbofishHint = want.name();
            String got = nul(c.getExpression()) ? q("nn(&" + place(c.getExpression()) + ")") : expr(c.getExpression());
            turbofishHint = null;
            return got;
        }
        if (want.is(Kind.HANDLE) && (have.is(Kind.OBJECT) || have.is(Kind.HANDLE) && !want.qn().equals(have.qn()))) {
            boolean up = false;
            try {
                up = have.is(Kind.HANDLE) && m.typeOf(c.getExpression()).asReferenceType().getAllAncestors().stream().anyMatch(a -> a.getQualifiedName().equals(want.qn()));
            } catch (RuntimeException | StackOverflowError x) {
                up = false;
            }
            if (up) {
                facade.upcast(have.qn(), want.qn());
                return nul(c.getExpression()) ? atom(expr(c.getExpression())) + ".map(Into::into)" : ref(want.qn()) + "::from(" + expr(c.getExpression()) + ")";
            }
            count("downcast: Cx::cast, a ClassCastException when it fails");
            if (nul(c.getExpression())) {
                return "match " + expr(c.getExpression()) + " { Some(x) => Some(" + q("cx.cast::<" + ref(want.qn()) + ">(x)") + "), None => None }";
            }
            return q("cx.cast::<" + ref(want.qn()) + ">(" + expr(c.getExpression()) + ")");
        }
        return expr(c.getExpression());
    }

    /** A pattern {@code instanceof} whose statement binds the variable: the condition's text. */
    private final Map<InstanceOfExpr, String> patterns = new java.util.IdentityHashMap<>();

    private static boolean inside(Node n, Node container) {
        return n == container || container.isAncestorOf(n);
    }

    /** A simple name: a local, a captured local, a field or a constant. */
    private String name(NameExpr n, boolean value) {
        String java = n.getNameAsString();
        Ref r = m.lookup(java, n, n);
        if (r.local() != null) {
            String rust = RustNames.snake(java);
            Ty t = null;
            boolean captured = cx.captures != null && !inside(r.callable(), cx.cls) && !cx.plain.contains(java);
            if (captured) {
                cx.captures.put(java, r.local());
                rust = "self." + rust;
            }
            if (!value) {
                return rust;
            }
            ResolvedType rt = RustModel.resolve(r.local().type());
            t = rt == null ? ty(n) : types.of(rt);
            if (r.local().decl() instanceof Parameter p && p.isVarArgs()) {
                return rust + ".clone()";
            }
            boolean copy = t.copy() && !(m.isNullable(r.local().slot()) && !t.copy());
            return copy ? rust : rust + ".clone()";
        }
        if (r.fieldOwner() != null) {
            return field(r.fieldOwner(), java, r.fieldStatic(), null, n, value);
        }
        if (r.resolved() != null && r.resolved().isEnumConstant()) {
            return ref(ty(n).qn()) + "::" + java;
        }
        return bad(n, "the name " + java);
    }

    /** A field's read. {@code scope} is the object's text for a field of another object, null for this class's. */
    private String field(String owner, String java, boolean isStatic, String scope, Expression at, boolean value) {
        String rust = RustNames.snake(java);
        Ty t = ty(at);
        String slot = "f:" + owner + "." + java;
        boolean copy = t.copy() && !m.isNullable(slot) || (t.copy());
        boolean ownClass = owner.equals(cx.classKey);
        if (m.isTranslated(owner) || owner.startsWith("anon$") || owner.startsWith("local$")) {
            if (isStatic) {
                String c = constantRef(owner, java);
                if (c != null) {
                    if (!value) {
                        return t.is(Kind.ARR) ? (t.arg(0).is(Kind.STRING) ? "str_arr(" + c + ")" : "Arr::of(" + c + ")") : c;
                    }
                    return t.is(Kind.STRING) ? c + ".to_string()" : t.is(Kind.ARR) ? (t.arg(0).is(Kind.STRING) ? "str_arr(" + c + ")" : "Arr::of(" + c + ")") : c;
                }
                if (owner.equals(cx.staticInit)) {
                    return "st_" + rust + (value && !copy ? ".clone()" : "");
                }
                return q("cx.statics::<" + staticsRef(owner) + ">()") + "." + rust + ".get()";
            }
            if (scope != null) {
                TypeDeclaration<?> decl = m.typeDecls.get(owner);
                String text = t.is(Kind.STRING) && value ? ".to_string()" : "";
                return decl instanceof EnumDeclaration en ? (enumConst(en) ? scope + "." + rust + "()" + text : q(scope + ".d(cx)") + "." + rust + ".get()") : scope + "." + rust + ".get()";
            }
            if (ownClass && owner.equals(cx.constructing)) {
                return "this_" + rust + (value && !copy ? ".clone()" : "");
            }
            if (ownClass && cx.enumSelf) {
                TypeDeclaration<?> decl = m.typeDecls.get(owner);
                return decl instanceof EnumDeclaration en && enumConst(en) ? "self." + rust + "()" + (t.is(Kind.STRING) && value ? ".to_string()" : "") : q("self.d(cx)") + "." + rust + ".get()";
            }
            if (ownClass) {
                return cx.selfExpr + "." + rust + ".get()";
            }
            if (cx.outerExpr != null) {
                return cx.outerExpr + "." + rust + ".get()";
            }
            return bad(at, "a field of an outer class read where there is no instance of it");
        }
        // A field of a core type.
        if (isStatic) {
            String c = constantRef(owner, java);
            if (c != null) {
                return value && t.is(Kind.STRING) ? c + ".to_string()" : c;
            }
            String getter = facade.field(owner, java, t, true, slot, false);
            String path = types.topLevel(owner).equals(owner) ? imp.ref(RustTypes.root(owner, crate) + types.module(owner)) + "::" + getter : ref(owner) + "::" + getter;
            return q(path + "(cx)");
        }
        String on = scope != null ? scope : cx.captures != null ? "this" : null;
        if (on == null) {
            return bad(at, "a field of a core class read with no object");
        }
        String holder = scope != null && at instanceof FieldAccessExpr f && ty(f.getScope()).qn() != null ? ty(f.getScope()).qn() : scope == null ? cx.handleQn : owner;
        String getter = facade.field(holder, java, t, false, slot, false);
        return q(on + "." + getter + "(cx)");
    }

    private String fieldAccess(FieldAccessExpr f) {
        Expression scope = f.getScope();
        if (f.getNameAsString().equals("length") && ty(scope).is(Kind.ARR)) {
            return recv(scope) + ".len()";
        }
        if (scope instanceof ThisExpr) {
            return field(cx.classKey, f.getNameAsString(), false, null, f, true);
        }
        Ref r = fieldRef(f);
        if (r == null) {
            return bad(f, "the field access " + f);
        }
        if (r.resolved() != null && r.resolved().isEnumConstant()) {
            return ref(ty(f).qn()) + "::" + f.getNameAsString();
        }
        if (r.fieldOwner() == null) {
            return bad(f, "the field access " + f);
        }
        if (r.fieldStatic()) {
            return field(r.fieldOwner(), f.getNameAsString(), true, null, f, true);
        }
        return field(r.fieldOwner(), f.getNameAsString(), false, recv(scope), f, true);
    }

    /** Somewhere a value is stored. */
    private static final class Place {
        String get;
        java.util.function.Function<String, String> set;
        boolean direct;
        Ty ty;
        boolean nullable;
        boolean elems;
    }

    private Place placeOf(Expression target) {
        Place p = new Place();
        p.ty = ty(target);
        p.nullable = nul(target);
        p.elems = elemNul(target);
        if (target instanceof EnclosedExpr e) {
            return placeOf(e.getInner());
        }
        if (target instanceof ArrayAccessExpr a) {
            String arr = recv(a.getName());
            String index = exprAs(a.getIndex(), RustTypes.I32, false, false, false);
            p.get = q(arr + ".get(" + index + ")");
            p.set = v -> q(arr + ".set(" + index + ", " + v + ")");
            return p;
        }
        String java = target instanceof NameExpr n ? n.getNameAsString() : target instanceof FieldAccessExpr f ? f.getNameAsString() : null;
        Ref r = target instanceof NameExpr n ? m.lookup(java, n, n) : target instanceof FieldAccessExpr f && f.getScope() instanceof ThisExpr
                ? new Ref(null, null, cx.classKey, java, false, null) : target instanceof FieldAccessExpr f ? fieldRef(f) : null;
        if (r == null || java == null) {
            p.get = bad(target, "an assignment to " + target);
            p.set = v -> p.get;
            return p;
        }
        String rust = RustNames.snake(java);
        if (r.local() != null) {
            p.direct = true;
            p.get = name((NameExpr) target, true);
            p.set = v -> rust + " = " + v;
            if (cx.captures != null && !inside(r.callable(), cx.cls) && !cx.plain.contains(java)) {
                p.get = bad(target, "an assignment to a captured local");
            }
            return p;
        }
        String owner = r.fieldOwner();
        if (owner == null) {
            p.get = bad(target, "an assignment to " + target);
            p.set = v -> p.get;
            return p;
        }
        String scope = target instanceof FieldAccessExpr f && !(f.getScope() instanceof ThisExpr) && !r.fieldStatic() ? recv(f.getScope()) : null;
        boolean translated = m.isTranslated(owner) || owner.startsWith("anon$") || owner.startsWith("local$");
        if (translated && ((r.fieldStatic() && owner.equals(cx.staticInit)) || (!r.fieldStatic() && scope == null && owner.equals(cx.constructing) && owner.equals(cx.classKey)))) {
            String local = (r.fieldStatic() ? "st_" : "this_") + rust;
            p.direct = true;
            p.get = local + (p.ty.copy() ? "" : ".clone()");
            p.set = v -> local + " = " + v;
            return p;
        }
        if (translated) {
            boolean data = !r.fieldStatic() && m.typeDecls.get(owner) instanceof EnumDeclaration;
            String holder = r.fieldStatic() ? q("cx.statics::<" + staticsRef(owner) + ">()") : scope != null ? (data ? q(scope + ".d(cx)") : scope)
                    : owner.equals(cx.classKey) ? (data ? q(cx.selfExpr + ".d(cx)") : cx.selfExpr) : cx.outerExpr != null ? cx.outerExpr : bad(target, "a field of an outer class with no instance");
            p.get = holder + "." + rust + ".get()";
            p.set = v -> holder + "." + rust + ".set(" + v + ")";
            return p;
        }
        String slot = "f:" + owner + "." + java;
        String holderQn = scope != null && ty(((FieldAccessExpr) target).getScope()).qn() != null ? ty(((FieldAccessExpr) target).getScope()).qn()
                : scope == null && !r.fieldStatic() && cx.captures != null && cx.handleQn != null ? cx.handleQn : owner;
        String setter = facade.field(holderQn, java, p.ty, r.fieldStatic(), slot, true);
        String getter = facade.field(holderQn, java, p.ty, r.fieldStatic(), slot, false);
        String on = r.fieldStatic() ? (types.topLevel(owner).equals(owner) ? imp.ref(RustTypes.root(owner, crate) + types.module(owner)) + "::" : ref(owner) + "::")
                : (scope != null ? scope : cx.captures != null ? "this" : bad(target, "a core field with no object")) + ".";
        p.get = q(on + getter + "(cx)");
        p.set = v -> q(on + setter + "(cx, " + v + ")");
        return p;
    }

    private static Ty promote(Ty a, Ty b) {
        if (a.name() == null || b.name() == null) {
            return RustTypes.UNKNOWN;
        }
        if (a.name().equals("f64") || b.name().equals("f64")) {
            return RustTypes.F64;
        }
        if (a.name().equals("f32") || b.name().equals("f32")) {
            return RustTypes.prim("f32");
        }
        if (a.name().equals("i64") || b.name().equals("i64")) {
            return RustTypes.I64;
        }
        return RustTypes.I32;
    }

    private String arithmetic(String l, String op, String r, Ty p, Expression right) {
        if ((op.equals("/") || op.equals("%")) && p.integer()) {
            Expression bare = right instanceof EnclosedExpr e ? e.getInner() : right;
            boolean safe = (bare instanceof IntegerLiteralExpr i && !i.getValue().matches("0+")) || (bare instanceof LongLiteralExpr g && !g.getValue().matches("0+[lL]"));
            if (!safe) {
                String f = (p.name().equals("i64") ? "l" : "i") + (op.equals("/") ? "div" : "rem");
                return q("num::" + f + "(" + l + ", " + r + ")");
            }
        }
        if (op.equals("<<") || op.equals(">>") || op.equals(">>>")) {
            String f = (p.name().equals("i64") ? "l" : "i") + (op.equals("<<") ? "shl" : op.equals(">>") ? "shr" : "ushr");
            return "fastrsc_java::number::" + f + "(" + l + ", " + atom(r) + " as i64)";
        }
        return atom(l) + " " + op + " " + atom(r);
    }

    private String assign(AssignExpr a) {
        Place p = placeOf(a.getTarget());
        if (a.getOperator() == AssignExpr.Operator.ASSIGN) {
            return p.set.apply(exprAs(a.getValue(), p.ty, p.nullable, p.elems, false));
        }
        String op = a.getOperator().asString().replace("=", "");
        if (p.ty.is(Kind.STRING)) {
            List<Expression> parts = new ArrayList<>();
            flatten(a.getValue(), parts);
            String added = concat(parts, p.nullable ? "jstr(&" + atom(p.get.endsWith(".clone()") ? p.get.substring(0, p.get.length() - 8) : p.get) + ")" : p.get);
            return p.set.apply(p.nullable ? "Some(" + added + ")" : added);
        }
        Ty vt = ty(a.getValue());
        if (!p.ty.is(Kind.PRIM) || !vt.is(Kind.PRIM)) {
            return bad(a, "a compound assignment on " + p.ty.kind());
        }
        if (p.ty.name().equals("bool")) {
            return p.set.apply(atom(p.get) + " " + op + " " + atom(expr(a.getValue())));
        }
        boolean shift = op.contains("<") || op.contains(">");
        Ty wide = shift ? promote(p.ty, p.ty) : promote(p.ty, vt);
        String left = cast(p.get, p.ty, wide, a.getTarget());
        String right = shift ? expr(a.getValue()) : exprAs(a.getValue(), wide, false, false, false);
        String value = arithmetic(left, op, right, wide, a.getValue());
        boolean plain = p.direct && wide.name().equals(p.ty.name()) && !value.contains("num::") && !shift;
        if (plain) {
            return RustNames.snake(((NameExpr) (a.getTarget() instanceof EnclosedExpr e ? e.getInner() : a.getTarget())).getNameAsString()).replaceFirst("^", prefixOf(p)) + " " + op + "= " + right;
        }
        return p.set.apply(cast(value, wide, p.ty, a));
    }

    private static String prefixOf(Place p) {
        String set = p.set.apply("");
        return set.startsWith("this_") ? "this_" : set.startsWith("st_") ? "st_" : "";
    }

    /** {@code x++} and its kin as a statement, or null for another unary expression. */
    private String step(UnaryExpr u) {
        boolean up = u.getOperator() == UnaryExpr.Operator.POSTFIX_INCREMENT || u.getOperator() == UnaryExpr.Operator.PREFIX_INCREMENT;
        boolean down = u.getOperator() == UnaryExpr.Operator.POSTFIX_DECREMENT || u.getOperator() == UnaryExpr.Operator.PREFIX_DECREMENT;
        if (!up && !down) {
            return null;
        }
        Place p = placeOf(u.getExpression());
        String one = p.ty.floating() ? "1.0" : "1";
        if (p.direct) {
            String set = p.set.apply("");
            return set.substring(0, set.indexOf(" = ")) + (up ? " += " : " -= ") + one;
        }
        return p.set.apply(atom(p.get) + (up ? " + " : " - ") + one);
    }

    private String unary(UnaryExpr u) {
        String s = step(u);
        if (s != null) {
            count("increment used as a value");
            Place p = placeOf(u.getExpression());
            return u.getOperator().isPostfix() ? "{ let old = " + p.get + "; " + s + "; old }" : "{ " + s + "; " + p.get + " }";
        }
        Ty t = ty(u.getExpression());
        String inner = t.is(Kind.PRIM) ? exprAs(u.getExpression(), t, false, false, false) : expr(u.getExpression());
        return switch (u.getOperator()) {
            case LOGICAL_COMPLEMENT -> "!" + atom(inner);
            case MINUS -> u.getExpression() instanceof LiteralExpr ? "-" + inner : "-" + atom(t.name() != null && (t.name().equals("char") || t.name().equals("i8") || t.name().equals("i16")) ? inner + " as i32" : inner);
            case PLUS -> inner;
            case BITWISE_COMPLEMENT -> "!" + atom(inner);
            default -> bad(u, "the operator " + u.getOperator());
        };
    }

    private boolean isConcat(BinaryExpr b) {
        return b.getOperator() == BinaryExpr.Operator.PLUS && ty(b).is(Kind.STRING);
    }

    private void flatten(Expression e, List<Expression> parts) {
        if (e instanceof BinaryExpr b && isConcat(b)) {
            flatten(b.getLeft(), parts);
            flatten(b.getRight(), parts);
        } else if (e instanceof EnclosedExpr p && p.getInner() instanceof BinaryExpr b && isConcat(b)) {
            flatten(b, parts);
        } else {
            parts.add(e);
        }
    }

    /** A string concatenation as one {@code format!}; {@code head} is text already a string that it starts with. */
    private String concat(List<Expression> parts, String head) {
        StringBuilder format = new StringBuilder();
        List<String> args = new ArrayList<>();
        if (head != null) {
            format.append("{}");
            args.add(head);
        }
        for (Expression e : parts) {
            if (e instanceof StringLiteralExpr s) {
                format.append(RustNames.formatText(s.asString()));
                continue;
            }
            if (e instanceof CharLiteralExpr c && !c.getValue().startsWith("\\")) {
                format.append(c.getValue().replace("{", "{{").replace("}", "}}"));
                continue;
            }
            Ty t = ty(e);
            format.append("{}");
            boolean n = nul(e);
            if (t.is(Kind.STRING)) {
                args.add(n ? "jstr(&" + atom(place(e)) + ")" : constOf(e) != null ? constOf(e) : atom(place(e)));
            } else if (t.is(Kind.PRIM) && !n) {
                args.add(t.floating() ? "jstr(" + expr(e) + ")" : expr(e));
            } else if (t.is(Kind.PRIM)) {
                args.add("jstr(" + expr(e) + ")");
            } else if (t.is(Kind.ENUM) && !n) {
                args.add(expr(e));
            } else if (t.is(Kind.SB) || t.is(Kind.FAULT)) {
                args.add(t.is(Kind.SB) ? "jstr(&" + atom(place(e)) + ")" : atom(place(e)));
            } else if ((t.is(Kind.LIST) || t.is(Kind.SET)) && (t.arg(0).is(Kind.STRING) || t.arg(0).is(Kind.PRIM))) {
                // AbstractCollection.toString; a null collection prints as "null".
                args.add("jstr(&" + atom(place(e)) + ")");
            } else if (t.is(Kind.HANDLE) && !n) {
                String getter = facade.field(t.qn(), "toJavaString", RustTypes.STRING, false, null, false);
                args.add(q(recv(e) + "." + getter + "(cx)"));
            } else if (t.is(Kind.HANDLE)) {
                // Java's concatenation prints a null reference as "null".
                count("nullable handle in a string concatenation: \"null\" for none");
                String getter = facade.field(t.qn(), "toJavaString", RustTypes.STRING, false, null, false);
                args.add("match " + place(e) + " { Some(x) => " + q("x." + getter + "(cx)") + ", None => \"null\".to_string() }");
            } else {
                args.add(bad(e, "the string form of a " + t.kind() + (n ? " that can be null" : "")));
            }
        }
        if (args.isEmpty()) {
            return "\"" + format.toString().replace("{{", "{").replace("}}", "}") + "\".to_string()";
        }
        return "format!(\"" + format + "\", " + String.join(", ", args) + ")";
    }

    private String binary(BinaryExpr b) {
        if (isConcat(b)) {
            List<Expression> parts = new ArrayList<>();
            flatten(b, parts);
            return concat(parts, null);
        }
        BinaryExpr.Operator op = b.getOperator();
        if (op == BinaryExpr.Operator.EQUALS || op == BinaryExpr.Operator.NOT_EQUALS) {
            return equality(b);
        }
        if (op == BinaryExpr.Operator.AND || op == BinaryExpr.Operator.OR) {
            return atom(cond(b.getLeft())) + " " + op.asString() + " " + atom(cond(b.getRight()));
        }
        Ty lt = ty(b.getLeft());
        Ty rt = ty(b.getRight());
        if (!lt.is(Kind.PRIM) || !rt.is(Kind.PRIM)) {
            return bad(b, "the operator " + op.asString() + " on " + lt.kind() + " and " + rt.kind());
        }
        if (lt.name().equals("bool")) {
            return atom(expr(b.getLeft())) + " " + op.asString() + " " + atom(expr(b.getRight()));
        }
        boolean shift = op == BinaryExpr.Operator.LEFT_SHIFT || op == BinaryExpr.Operator.SIGNED_RIGHT_SHIFT || op == BinaryExpr.Operator.UNSIGNED_RIGHT_SHIFT;
        boolean chars = lt.name().equals("char") && rt.name().equals("char") && ty(b).name().equals("bool");
        Ty p = chars ? lt : shift ? promote(lt, lt) : promote(lt, rt);
        String l = exprAs(b.getLeft(), p, false, false, false);
        String r = shift ? expr(b.getRight()) : exprAs(b.getRight(), p, false, false, false);
        return arithmetic(l, op.asString(), r, p, b.getRight());
    }

    /** The type a call that returns its own type variable is to name: its other operand's, in a comparison. */
    private String turbofishHint;

    private String equality(BinaryExpr b) {
        boolean eq = b.getOperator() == BinaryExpr.Operator.EQUALS;
        Expression l = b.getLeft();
        Expression r = b.getRight();
        for (int side = 0; side < 2; side++) {
            Expression any = side == 0 ? l : r;
            Expression prim = side == 0 ? r : l;
            Ty at = ty(any);
            if (any instanceof MethodCallExpr && (at.is(Kind.OBJECT) || at.is(Kind.TYPEVAR) || at.is(Kind.UNKNOWN)) && ty(prim).is(Kind.PRIM) && !nul(prim) && nul(any)) {
                // An Object against a primitive: javac boxes the primitive. Compared by value here, as boxes of one cache are.
                count("Object compared with a primitive: by value");
                turbofishHint = ty(prim).name();
                String got = atom(place(any));
                turbofishHint = null;
                return got + (eq ? " == " : " != ") + "Some(" + expr(prim) + ")";
            }
        }
        if (l instanceof NullLiteralExpr || r instanceof NullLiteralExpr) {
            Expression x = l instanceof NullLiteralExpr ? r : l;
            if (x instanceof NullLiteralExpr) {
                return String.valueOf(eq);
            }
            if (nul(x)) {
                return atom(place(x)) + (eq ? ".is_none()" : ".is_some()");
            }
            count("comparison with null of what is never null: constant");
            return String.valueOf(!eq);
        }
        if ((freshPoint(l) && plainPoint(r)) || (freshPoint(r) && plainPoint(l))) {
            // A mob's getLocation makes a new Point each call (content-api Player.java:98-100, Npc.java:53-55), so
            // no other reference is it; the Rust Point is its tile, so == there would compare the tiles.
            count("a point compared by reference with a mob's new location: never the same");
            return String.valueOf(!eq);
        }
        Ty lt = ty(l);
        Ty rt = ty(r);
        String op = eq ? " == " : " != ";
        boolean ln = nul(l);
        boolean rn = nul(r);
        if (lt.is(Kind.PRIM) && rt.is(Kind.PRIM) && !ln && !rn) {
            if (lt.name().equals(rt.name()) || lt.name().equals("bool")) {
                return atom(expr(l)) + op + atom(expr(r));
            }
            Ty p = promote(lt, rt);
            return atom(exprAs(l, p, false, false, false)) + op + atom(exprAs(r, p, false, false, false));
        }
        if (lt.is(Kind.STRING) && rt.is(Kind.STRING)) {
            count("strings compared with ==: by value");
        }
        if (lt.is(Kind.CLASS) && rt.is(Kind.CLASS) && !ln && !rn) {
            return (eq ? "" : "!") + "Rc::ptr_eq(&" + atom(place(l)) + ", &" + atom(place(r)) + ")";
        }
        if (lt.is(Kind.HANDLE) && rt.is(Kind.HANDLE) && !lt.qn().equals(rt.qn()) && !ln && !rn) {
            return "Handle::from(" + expr(l) + ")" + op + "Handle::from(" + expr(r) + ")";
        }
        String lv = atom(expr(l));
        String rv = atom(expr(r));
        if (ln && !rn) {
            rv = "Some(" + rv + ")";
        } else if (rn && !ln) {
            lv = "Some(" + lv + ")";
        }
        return lv + op + rv;
    }

    private static final String POINT = "fastrsc.content.api.model.Point";
    private static final java.util.Set<String> MOBS = java.util.Set.of("fastrsc.content.api.model.entity.Mob",
            "fastrsc.content.api.model.entity.player.Player", "fastrsc.content.api.model.entity.npc.Npc");

    /** A mob's {@code getLocation()}: a Point made by the call, never null. */
    private boolean freshPoint(Expression e) {
        if (e instanceof EnclosedExpr p) {
            return freshPoint(p.getInner());
        }
        return e instanceof MethodCallExpr c && c.getNameAsString().equals("getLocation") && c.getArguments().isEmpty()
                && c.getScope().isPresent() && MOBS.contains(m.typeOf(c.getScope().get()).describe());
    }

    /** A Point read with no effect to keep: a name, a field, or a mob's location. */
    private boolean plainPoint(Expression e) {
        if (e instanceof EnclosedExpr p) {
            return plainPoint(p.getInner());
        }
        return (e instanceof NameExpr || e instanceof FieldAccessExpr || freshPoint(e)) && m.typeOf(e).describe().equals(POINT);
    }

    // ---- calls

    /** The receiver of calls with no scope inside a double-brace initializer: the collection being made. */
    private String implicit;
    private Ty implicitTy;

    /** The context to pass: the caller's, or a detached one where Java passes no script. */
    private String contextArg(ResolvedMethodLikeDeclaration d, List<Expression> args) {
        for (int i = 0; i < d.getNumberOfParams() && i < args.size(); i++) {
            if (d.getParam(i).describeType().equals(RustModel.SCRIPT)) {
                Expression a = args.get(i);
                if (a instanceof NullLiteralExpr || (a instanceof FieldAccessExpr f && f.getNameAsString().equals("NO_SCRIPT"))
                        || (a instanceof NameExpr n && n.getNameAsString().equals("NO_SCRIPT"))) {
                    count("call with no script (Detached.NO_SCRIPT): a detached context");
                    return "&cx.detached()";
                }
                if (a instanceof NameExpr n && ty(n).qn() != null && ty(n).qn().equals(RustModel.SCRIPT)) {
                    return "cx";
                }
                return bad(a, "a script handle that is no parameter");
            }
        }
        return "cx";
    }

    /** The arguments after the context. {@code lend} is a call into the facade, which borrows its strings. */
    private String arguments(ResolvedMethodLikeDeclaration d, String key, List<Expression> args, boolean lend) {
        StringBuilder b = new StringBuilder();
        int n = d.getNumberOfParams();
        for (int i = 0; i < n; i++) {
            if (d.getParam(i).describeType().equals(RustModel.SCRIPT)) {
                continue;
            }
            Ty t = types.of(d.getParam(i).getType());
            String slot = "p:" + key + "#" + i;
            b.append(", ");
            if (d.getParam(i).isVariadic()) {
                Ty elem = t.is(Kind.ARR) ? t.arg(0) : t;
                boolean elems = m.isNullable(slot + "[]");
                boolean spread = args.size() != n || !ty(args.get(i)).is(Kind.ARR);
                if (!spread) {
                    Expression a = args.get(i);
                    if (lend && a instanceof ArrayCreationExpr ac && ac.getInitializer().isPresent()) {
                        b.append(slice(ac.getInitializer().get().getValues(), elem, elems, true));
                    } else if (lend && elem.is(Kind.OBJECT)) {
                        b.append("&" + recv(a) + ".to_vec().into_iter().map(Obj::from).collect::<Vec<_>>()");
                    } else if (lend) {
                        boolean have = elemNul(a) || elems && elem.is(Kind.STRING);
                        b.append("&" + recv(a) + ".to_vec()" + (have == elems ? "" : elems ? ".into_iter().map(Some).collect::<Vec<_>>()" : bad(a, "an array of nullables spread into varargs that are never null")));
                    } else {
                        b.append(exprAs(a, t, false, elems, false));
                    }
                } else if (lend) {
                    b.append(slice(args.subList(Math.min(i, args.size()), args.size()), elem, elems, lend));
                } else {
                    StringBuilder items = new StringBuilder("arr![");
                    for (int j = i; j < args.size(); j++) {
                        items.append(exprAs(args.get(j), elem, elems, false, false)).append(", ");
                    }
                    b.append(items).append("]");
                }
            } else if (i < args.size()) {
                Expression a = args.get(i);
                if (a instanceof LambdaExpr l) {
                    b.append(closure(l, true, null));
                } else if (t.is(Kind.OBJECT)) {
                    b.append(obj(a));
                } else if (t.is(Kind.ARR) && t.arg(0).is(Kind.OBJECT) && ty(a).is(Kind.ARR) && !ty(a).arg(0).is(Kind.OBJECT)) {
                    // An array of anything is an Object[] to Java.
                    if (a instanceof ArrayCreationExpr ac && ac.getInitializer().isPresent()) {
                        StringBuilder items = new StringBuilder("arr![");
                        ac.getInitializer().get().getValues().forEach(v -> items.append(obj(v)).append(", "));
                        b.append(items).append("]");
                    } else {
                        b.append("Arr::from_vec(" + recv(a) + ".to_vec().into_iter().map(Obj::from).collect())");
                    }
                } else if (t.is(Kind.TYPEVAR)) {
                    boolean wants = m.isNullable(slot);
                    b.append(a instanceof NullLiteralExpr ? "None" : wants && !nul(a) ? "Some(" + expr(a) + ")" : !wants && nul(a) ? q("nn(&" + place(a) + ")") : expr(a));
                } else if (t.is(Kind.FN)) {
                    b.append(a instanceof NullLiteralExpr ? "None::<()>" : expr(a));
                } else {
                    b.append(exprAs(a, t, m.isNullable(slot), m.isNullable(slot + "[]"), lend));
                }
            } else {
                b.append(bad(args.isEmpty() ? null : args.get(0), "a missing argument"));
            }
        }
        return b.toString();
    }

    /** An argument of a parameter that is a Java {@code Object}. */
    private String obj(Expression a) {
        count("argument of an Object parameter: Obj::from");
        if (a instanceof ObjectCreationExpr o && o.getArguments().isEmpty() && o.getAnonymousClassBody().isEmpty() && (ty(o).is(Kind.SET) || ty(o).is(Kind.LIST))
                && !ty(o).arg(0).is(Kind.UNKNOWN) && !ty(o).arg(0).is(Kind.TYPEVAR)) {
            // Nothing else names the element type of a collection that goes straight into an Object.
            return "Obj::from(" + (ty(o).is(Kind.SET) ? "Set::<" + render(ty(o).arg(0), false, false) + ">::hash()" : "List::<" + render(ty(o).arg(0), false, false) + ">::new()") + ")";
        }
        return a instanceof NullLiteralExpr ? "Obj::Null" : "Obj::from(" + (ty(a).is(Kind.STRING) && !nul(a) ? exprAs(a, RustTypes.STRING, false, false, false) : expr(a)) + ")";
    }

    private String slice(List<Expression> items, Ty elem, boolean elems, boolean plain) {
        if (plain && elem.is(Kind.STRING) && elems && !items.isEmpty() && items.stream().allMatch(Expression::isStringLiteralExpr)) {
            // Literals for strings that may be null where the facade takes either: as they are.
            StringBuilder b = new StringBuilder("&[");
            for (Expression a : items) {
                b.append(expr(a).replaceFirst("\\.to_string\\(\\)$", "")).append(", ");
            }
            return b.append("]").toString();
        }
        StringBuilder b = new StringBuilder("&[");
        for (Expression a : items) {
            if (elem.is(Kind.OBJECT)) {
                b.append(obj(a));
            } else if (elem.is(Kind.STRING) && !elems) {
                String s = strRef(a);
                b.append(s.startsWith("&") ? atom(s.substring(1)) + ".as_str()" : s);
            } else {
                b.append(exprAs(a, elem, elems, false, false));
            }
            b.append(", ");
        }
        return b.append("]").toString();
    }

    private String awaited(String text, String key, Node at) {
        if (!m.async.contains(key)) {
            return q(text);
        }
        if (cx.isAsync && !cx.closure) {
            return q((m.boxes(cx.callerKey, key) ? "Box::pin(" + text + ")" : text) + ".await");
        }
        count("waiting method called where nothing can wait (a block*, an event's body, a lambda): detached(..)");
        return q("detached(" + text + ")");
    }

    private String call(MethodCallExpr c) {
        ResolvedMethodDeclaration d = m.method(c);
        String key = m.graph.resolve(c);
        if ((d == null || key == null) && c.getNameAsString().equals("equals") && c.getArguments().size() == 1 && c.getScope().isPresent()
                && c.getScope().get() instanceof MethodCallExpr) {
            // A receiver whose type Java infers from nothing is an Object.
            Expression on = c.getScope().get();
            return q((nul(on) ? q("nn(&" + atom(place(on)) + ")") : recv(on)) + ".equals(cx, " + obj(c.getArgument(0)) + ")");
        }
        if (d == null || key == null) {
            return bad(c, "the unresolved call " + c.getNameAsString());
        }
        if (c.getScope().isPresent() && c.getNameAsString().equals("clone") && c.getArguments().isEmpty() && ty(c.getScope().get()).is(Kind.ARR)) {
            return "Arr::from_vec(" + recv(c.getScope().get()) + ".to_vec())";
        }
        String owner;
        try {
            owner = d.declaringType().getQualifiedName();
        } catch (RuntimeException e) {
            return bad(c, "a call whose declaring type does not resolve");
        }
        Expression scope = c.getScope().orElse(null);
        String known = intrinsic(c, d, owner, scope);
        if (known != null) {
            return known;
        }
        if (d.isStatic() && d.declaringType().isEnum() && c.getArguments().isEmpty() && c.getNameAsString().equals("values")) {
            return (scope == null ? ref(owner) : ref(owner)) + "::values()";
        }
        if (d.isStatic() && d.declaringType().isEnum() && c.getArguments().size() == 1 && c.getNameAsString().equals("valueOf")) {
            return q(ref(owner) + "::value_of(" + strRef(c.getArgument(0)) + ")");
        }
        String ctx = contextArg(d, c.getArguments());
        boolean anonOwn = d.declaringType().isAnonymousClass() || owner.isEmpty();
        boolean intoContent = m.isTranslated(owner) || anonOwn || RustModel.isTrigger(owner) || m.traitTypes.contains(owner);
        if (intoContent) {
            String rust = facade.name(d);
            CallableDeclaration<?> decl = m.graph.declared.get(key);
            if (pureAccessor(key)) {
                return (scope == null ? "self" : recv(scope)) + "." + rust + "()" + (types.of(d.getReturnType()).is(Kind.STRING) ? ".to_string()" : "");
            }
            String args = arguments(d, key, c.getArguments(), false);
            String homeTrait = decl instanceof MethodDeclaration md ? home(md) : RustModel.isTrigger(owner) || m.traitTypes.contains(owner) ? owner : null;
            if (homeTrait != null) {
                imp.trait(types.path(homeTrait, crate));
                facade.type(homeTrait);
            }
            boolean supportBody = RustModel.SUPPORT.contains(owner) && decl instanceof MethodDeclaration md && md.getBody().isPresent();
            String text;
            if (d.isStatic()) {
                text = ref(owner) + "::" + rust + "(" + ctx + args + ")";
            } else if (scope == null || scope instanceof ThisExpr || scope instanceof SuperExpr) {
                if (supportBody && (scope instanceof SuperExpr || homeTrait == null)) {
                    text = RustTypes.root(owner, crate) + types.module(owner) + "::" + rust + "(" + cx.selfExpr + ", " + ctx + args + ")";
                } else if (cx.captures != null && anonOwn) {
                    text = "self." + rust + "(" + ctx + ", this" + args + ")";
                } else if (cx.captures != null) {
                    text = (cx.outerExpr != null ? cx.outerExpr : bad(c, "a method of an outer class called where there is no instance of it")) + "." + rust + "(" + ctx + args + ")";
                } else if (!cx.instance && cx.constructing != null) {
                    text = bad(c, "an instance method called in a constructor");
                } else {
                    text = cx.selfExpr + "." + rust + "(" + ctx + args + ")";
                }
            } else {
                text = recv(scope) + "." + rust + "(" + ctx + args + ")";
            }
            return awaited(text, key, c);
        }
        // A method of a core, engine or library type: a signature in the facade.
        String args = arguments(d, key, c.getArguments(), true);
        String turbofish = "";
        Ty ret = types.of(d.getReturnType());
        if (!ret.is(Kind.TYPEVAR) && scope != null) {
            // A null given for a class's type variable has no type of its own: the receiver's type argument names it.
            for (int i = 0; i < d.getNumberOfParams() && i < c.getArguments().size(); i++) {
                if (c.getArgument(i) instanceof NullLiteralExpr && d.getParam(i).getType().isTypeVariable()) {
                    try {
                        var bound = m.typeOf(scope).asReferenceType().getGenericParameterByName(d.getParam(i).getType().asTypeParameter().getName());
                        Ty actual = bound.map(types::of).orElse(RustTypes.OBJECT);
                        turbofish = "::<" + (actual.is(Kind.UNKNOWN) || actual.is(Kind.OBJECT) || actual.is(Kind.TYPEVAR) ? "Obj" : render(actual, false, false)) + ">";
                    } catch (RuntimeException x) {
                        turbofish = "::<Obj>";
                    }
                }
            }
        }
        if (ret.is(Kind.TYPEVAR)) {
            Ty actual = ty(c);
            // With nothing to infer it from (a comparison, a receiver), Java's T is Object.
            Node up = c.getParentNode().orElse(null);
            while (up instanceof EnclosedExpr) {
                up = up.getParentNode().orElse(null);
            }
            boolean bare = up instanceof BinaryExpr || (up instanceof MethodCallExpr pc && pc.getScope().isPresent() && inside(c, pc.getScope().get()));
            String shown = actual.is(Kind.UNKNOWN) || actual.is(Kind.OBJECT) || actual.is(Kind.TYPEVAR) || actual.is(Kind.NULL)
                    ? (turbofishHint != null ? turbofishHint : (actual.is(Kind.TYPEVAR) || actual.is(Kind.NULL)) && !bare ? "_" : "Obj") : render(actual, false, false);
            turbofish = "::<" + (shown.contains("Unknown") ? "_" : shown) + ">";
        }
        String text;
        if (d.isStatic()) {
            String rust = facade.method(owner, d);
            if (types.topLevel(owner).equals(owner)) {
                boolean bare = owner.equals(RustModel.API + "plugins.Functions") && !m.hasLocal(RustModel.callableOf(c), c.getNameAsString());
                String path = RustTypes.root(owner, crate) + types.module(owner);
                text = (bare ? imp.ref(path + "::" + rust) : imp.ref(path) + "::" + rust) + turbofish + "(" + ctx + args + ")";
            } else {
                text = ref(owner) + "::" + rust + turbofish + "(" + ctx + args + ")";
            }
        } else if (scope == null || scope instanceof ThisExpr || scope instanceof SuperExpr) {
            if (cx.captures == null || cx.handleQn == null) {
                return bad(c, "a core method called on this");
            }
            text = "this." + facade.method(cx.handleQn, d) + turbofish + "(" + ctx + args + ")";
        } else {
            Ty st = ty(scope);
            String on = st.qn() != null && (st.is(Kind.HANDLE) || st.is(Kind.ENUM)) ? st.qn() : owner;
            text = recv(scope) + "." + facade.method(on, d) + turbofish + "(" + ctx + args + ")";
        }
        return awaited(text, key, c);
    }

    private String value(Expression e, Ty want) {
        return exprAs(e, want, false, false, false);
    }

    private String key(Expression e, Ty want) {
        return "&" + atom(exprAs(e, want, false, false, false));
    }

    private static Ty streamElem(ResolvedType t, RustTypes types) {
        if (t == null || !t.isReferenceType()) {
            return RustTypes.UNKNOWN;
        }
        String qn = t.asReferenceType().getQualifiedName();
        return switch (qn) {
            case "java.util.stream.IntStream" -> RustTypes.I32;
            case "java.util.stream.LongStream" -> RustTypes.I64;
            case "java.util.stream.DoubleStream" -> RustTypes.F64;
            default -> types.of(t).arg(0);
        };
    }

    /** A stream expression as a {@code Vec}, or null when {@code e} is no stream the translation knows. */
    private String stream(Expression e) {
        if (!(e instanceof MethodCallExpr c)) {
            return null;
        }
        String key = m.graph.resolve(c);
        if (key == null) {
            return null;
        }
        String name = c.getNameAsString();
        Expression scope = c.getScope().orElse(null);
        if (key.startsWith("java.util.Arrays.stream(") && c.getArguments().size() == 1) {
            return recv(c.getArgument(0)) + ".to_vec()";
        }
        if (key.startsWith("java.util.stream.IntStream.of(") || key.startsWith("java.util.stream.Stream.of(")) {
            if (c.getArguments().size() == 1 && ty(c.getArgument(0)).is(Kind.ARR)) {
                return recv(c.getArgument(0)) + ".to_vec()";
            }
            StringBuilder b = new StringBuilder("vec![");
            c.getArguments().forEach(a -> b.append(expr(a)).append(", "));
            return b.append("]").toString();
        }
        if (name.equals("stream") && scope != null && (ty(scope).is(Kind.LIST) || ty(scope).is(Kind.SET)) && c.getArguments().isEmpty()) {
            return recv(scope) + ".to_vec()";
        }
        if (!key.startsWith("java.util.stream.") || scope == null) {
            return null;
        }
        String from = stream(scope);
        if (from == null) {
            return null;
        }
        Ty elem = streamElem(m.typeOf(scope), types);
        if ((name.equals("map") || name.equals("mapToObj") || name.equals("mapToInt") || name.equals("filter")) && c.getArguments().size() == 1
                && c.getArgument(0) instanceof LambdaExpr l) {
            count("stream: a Vec and lang::stream's helpers");
            return q("stream::" + (name.equals("filter") ? "filter" : "map") + "(" + from + ", " + closure(l, false, List.of(elem)) + ")");
        }
        if (name.equals("boxed")) {
            return from;
        }
        return null;
    }

    /** A call the translation writes itself: the JDK's strings, numbers and collections. Null for any other. */
    private String intrinsic(MethodCallExpr c, ResolvedMethodDeclaration d, String owner, Expression scope) {
        String name = c.getNameAsString();
        List<Expression> a = c.getArguments();
        int n = a.size();
        if (!owner.startsWith("java.") && !owner.startsWith("com.google.common.") && !owner.startsWith("org.apache.commons.")) {
            return null;
        }
        // Streams end in a value.
        if (owner.startsWith("java.util.stream.") && scope != null) {
            String from = stream(scope);
            Ty elem = streamElem(m.typeOf(scope), types);
            if (from != null) {
                if (name.equals("anyMatch") && a.get(0) instanceof LambdaExpr l) {
                    return q("stream::any_match(" + from + ", " + closure(l, false, List.of(elem)) + ")");
                }
                if (name.equals("toArray")) {
                    return "Arr::from_vec(" + from + ")";
                }
                if (name.equals("collect") && a.size() == 1 && a.get(0) instanceof MethodCallExpr j && j.getNameAsString().equals("joining") && j.getArguments().size() <= 1) {
                    return atom(from) + ".join(" + (j.getArguments().isEmpty() ? "\"\"" : strRef(j.getArgument(0))) + ")";
                }
                if (name.equals("forEach") && a.get(0) instanceof LambdaExpr l) {
                    return q("stream::for_each(" + from + ", " + closure(l, false, List.of(elem)) + ")");
                }
            }
            String self = stream(c);
            return self != null ? "List::from_vec(" + self + ")" : bad(c, "the stream call " + name);
        }
        if (stream(c) != null) {
            return bad(c, "a stream used as a value");
        }
        switch (owner + "." + name + "/" + n) {
            case "java.lang.Integer.parseInt/1", "java.lang.Integer.valueOf/1":
                return ty(a.get(0)).is(Kind.STRING) ? q("text::parse_int(" + strRef(a.get(0)) + ")") : expr(a.get(0));
            case "java.lang.Long.parseLong/1":
                return q("text::parse_long(" + strRef(a.get(0)) + ")");
            case "java.lang.Integer.toString/1", "java.lang.Long.toString/1", "java.lang.String.valueOf/1":
                return ty(a.get(0)).is(Kind.STRING) ? value(a.get(0), RustTypes.STRING) : "jstr(" + expr(a.get(0)) + ")";
            case "java.lang.Integer.toUnsignedLong/1":
                return "(" + atom(expr(a.get(0))) + " as u32 as i64)";
            case "java.lang.Math.min/2", "java.lang.Math.max/2": {
                Ty p = promote(ty(a.get(0)), ty(a.get(1)));
                return atom(value(a.get(0), p)) + "." + name + "(" + value(a.get(1), p) + ")";
            }
            case "java.lang.Math.abs/1":
                return atom(expr(a.get(0))) + (ty(a.get(0)).floating() ? ".abs()" : ".wrapping_abs()");
            case "java.lang.Math.ceil/1", "java.lang.Math.floor/1", "java.lang.Math.sqrt/1":
                return atom(value(a.get(0), RustTypes.F64)) + "." + name + "()";
            case "java.lang.Math.round/1":
                return ty(a.get(0)).name().equals("f32") ? "fastrsc_java::number::round_float(" + expr(a.get(0)) + ")" : "fastrsc_java::number::round(" + value(a.get(0), RustTypes.F64) + ")";
            case "java.lang.Math.pow/2":
                return "f64::powf(" + value(a.get(0), RustTypes.F64) + ", " + value(a.get(1), RustTypes.F64) + ")";
            case "java.util.Optional.of/1":
                return "Some(" + expr(a.get(0)) + ")";
            case "java.util.Optional.ofNullable/1":
                return expr(a.get(0));
            case "java.util.Optional.empty/0":
                return "None";
            case "java.util.Collections.sort/1": {
                Ty elem = ty(a.get(0)).arg(0);
                if (elem.is(Kind.CLASS) && m.typeDecls.get(elem.qn()) != null) {
                    for (MethodDeclaration md : m.typeDecls.get(elem.qn()).getMethodsByName("compareTo")) {
                        count("Collections.sort of a class with a compareTo: List::sort_by, stable as Java's");
                        return q(recv(a.get(0)) + ".sort_by(|a, b| a." + facade.name(md.resolve()) + "(cx, b.clone()))");
                    }
                }
                return recv(a.get(0)) + ".sort()";
            }
            case "java.util.Collections.rotate/2":
                return recv(a.get(0)) + ".rotate(" + value(a.get(1), RustTypes.I32) + ")";
            case "java.util.Arrays.copyOfRange/3":
                return q(recv(a.get(0)) + (ty(a.get(0)).arg(0).is(Kind.PRIM) || elemNul(a.get(0)) ? ".copy_of_range(" : ".copy_of_range_present(")
                        + value(a.get(1), RustTypes.I32) + ", " + value(a.get(2), RustTypes.I32) + ")");
            case "java.util.Arrays.toString/1":
                if (ty(a.get(0)).is(Kind.ARR) && !nul(a.get(0)) && !elemNul(a.get(0))) {
                    return "jstr(&" + recv(a.get(0)) + ")";
                }
                break;
            case "java.util.Map.entry/2":
                return "(" + expr(a.get(0)) + ", " + expr(a.get(1)) + ")";
            case "java.util.Objects.equals/2":
                return atom(expr(a.get(0))) + " == " + atom(expr(a.get(1)));
            case "org.apache.commons.lang.StringUtils.join/2":
                return recv(a.get(0)) + ".to_vec()" + (elemNul(a.get(0)) ? ".iter().map(jstr).collect::<Vec<_>>()" : "") + ".join(" + strRef(a.get(1)) + ")";
            default:
                break;
        }
        if (owner.equals("java.util.Map") && name.equals("ofEntries")) {
            count("Map.ofEntries: a HashMap; its one use (Mining.JAGEX_EMPTY_TICKS) only looks keys up, so no order shows");
            if (!(RustModel.callableOf(c) instanceof FieldDeclaration fd && fd.getVariable(0).getNameAsString().equals("JAGEX_EMPTY_TICKS"))) {
                return bad(c, "Map.ofEntries, whose iteration order the JVM salts, outside the one reviewed use");
            }
            StringBuilder b = new StringBuilder("Map::of_entries(vec![");
            a.forEach(x -> b.append(expr(x)).append(", "));
            return b.append("])").toString();
        }
        if (owner.equals("java.lang.String") && name.equals("format") && d.isStatic()) {
            return format(c);
        }
        if (owner.equals("java.lang.String") && name.equals("join") && d.isStatic()) {
            if (n == 2 && (ty(a.get(1)).is(Kind.LIST) || ty(a.get(1)).is(Kind.ARR) || ty(a.get(1)).is(Kind.SET))) {
                // A null element joins as "null".
                return recv(a.get(1)) + ".to_vec()" + (elemNul(a.get(1)) ? ".iter().map(jstr).collect::<Vec<_>>()" : "") + ".join(" + strRef(a.get(0)) + ")";
            }
            StringBuilder b = new StringBuilder("[");
            for (int i = 1; i < n; i++) {
                b.append(value(a.get(i), RustTypes.STRING)).append(", ");
            }
            return b + "].join(" + strRef(a.get(0)) + ")";
        }
        if ((owner.equals("java.util.Arrays") && name.equals("asList")) || (owner.equals("java.util.List") && name.equals("of"))
                || (owner.equals("com.google.common.collect.Lists") && name.equals("newArrayList"))) {
            if (n == 1 && ty(a.get(0)).is(Kind.ARR)) {
                return recv(a.get(0)) + ".as_list()";
            }
            Ty elem = ty(c).arg(0);
            StringBuilder b = new StringBuilder("list![");
            a.forEach(x -> b.append(exprAs(x, elem, false, false, false)).append(", "));
            return b.append("]").toString();
        }
        if (owner.equals("java.util.Collections") && name.equals("addAll")) {
            Ty elem = ty(a.get(0)).arg(0);
            StringBuilder b = new StringBuilder(recv(a.get(0)) + ".add_each(&[");
            for (int i = 1; i < n; i++) {
                b.append(exprAs(a.get(i), elem, false, false, false)).append(", ");
            }
            return b.append("])").toString();
        }
        if (d.isStatic()) {
            return null;
        }
        Ty rt = scope != null ? ty(scope) : implicitTy;
        if (rt == null) {
            return null;
        }
        java.util.function.Supplier<String> r = () -> scope != null ? recv(scope) : implicit;
        String sel = name + "/" + n;
        if (name.equals("equals") && n == 1) {
            if (rt.is(Kind.STRING) && ty(a.get(0)).is(Kind.STRING)) {
                String left = strRef(scope);
                return nul(a.get(0)) ? atom(place(a.get(0))) + ".as_deref() == Some(" + left + ")" : (left.startsWith("&") ? left.substring(1) : left) + " == " + strArg(a.get(0));
            }
            if (rt.is(Kind.CLASS)) {
                return "Rc::ptr_eq(&" + r.get() + ", &" + atom(place(a.get(0))) + ")";
            }
            if (rt.is(Kind.HANDLE) && !(ty(a.get(0)).is(Kind.HANDLE) || ty(a.get(0)).is(Kind.NULL))) {
                // What a handle's class makes of another kind of value is the facade's to say.
                return null;
            }
            if (rt.is(Kind.ENUM) || rt.is(Kind.HANDLE) || rt.is(Kind.PRIM)) {
                boolean an = nul(a.get(0));
                return (an ? "Some(" + r.get() + ")" : r.get()) + " == " + atom(expr(a.get(0)));
            }
        }
        switch (rt.kind()) {
            case STRING:
                switch (sel) {
                    case "equalsIgnoreCase/1":
                        if (nul(a.get(0))) {
                            // What can fault is evaluated outside the closure, the receiver first as Java does.
                            String left = strRef(scope);
                            return left.contains("?") ? "{ let this: &str = " + left + "; " + atom(place(a.get(0))) + ".as_deref().is_some_and(|x| fastrsc_java::string::equals_ignore_case(this, x)) }"
                                    : atom(place(a.get(0))) + ".as_deref().is_some_and(|x| fastrsc_java::string::equals_ignore_case(" + left + ", x))";
                        }
                        return "fastrsc_java::string::equals_ignore_case(" + strRef(scope) + ", " + strRef(a.get(0)) + ")";
                    case "toLowerCase/1", "toUpperCase/1":
                        return a.get(0).toString().endsWith("Locale.ROOT") ? "fastrsc_java::string::" + (name.equals("toLowerCase") ? "to_lower_case(" : "to_upper_case(") + strRef(scope) + ")"
                                : bad(c, "String." + name + " in a locale");
                    case "toLowerCase/0":
                        return "fastrsc_java::string::to_lower_case(" + strRef(scope) + ")";
                    case "toUpperCase/0":
                        return "fastrsc_java::string::to_upper_case(" + strRef(scope) + ")";
                    case "trim/0":
                        return "fastrsc_java::string::trim(" + strRef(scope) + ").to_string()";
                    case "length/0":
                        return "text::length(" + strRef(scope) + ")";
                    case "isEmpty/0":
                        return r.get() + ".is_empty()";
                    case "toString/0":
                        return value(scope, RustTypes.STRING);
                    case "contains/1":
                        return r.get() + ".contains(" + strArg(a.get(0)) + ")";
                    case "startsWith/1":
                        return r.get() + ".starts_with(" + strArg(a.get(0)) + ")";
                    case "endsWith/1":
                        return r.get() + ".ends_with(" + strArg(a.get(0)) + ")";
                    case "substring/1":
                        return q("text::substring_from(" + strRef(scope) + ", " + value(a.get(0), RustTypes.I32) + ")");
                    case "substring/2":
                        return q("text::substring(" + strRef(scope) + ", " + value(a.get(0), RustTypes.I32) + ", " + value(a.get(1), RustTypes.I32) + ")");
                    case "charAt/1":
                        return q("text::char_at(" + strRef(scope) + ", " + value(a.get(0), RustTypes.I32) + ")");
                    case "indexOf/1":
                        return ty(a.get(0)).is(Kind.STRING) ? "text::index_of(" + strRef(scope) + ", " + strRef(a.get(0)) + ")"
                                : "text::index_of_char(" + strRef(scope) + ", " + value(a.get(0), RustTypes.prim("char")) + ")";
                    case "lastIndexOf/1":
                        return ty(a.get(0)).is(Kind.STRING) ? "text::last_index_of(" + strRef(scope) + ", " + strRef(a.get(0)) + ")" : bad(c, "String.lastIndexOf(char)");
                    case "replace/2":
                        return ty(a.get(0)).is(Kind.STRING) ? r.get() + ".replace(" + strArg(a.get(0)) + ", " + strRef(a.get(1)) + ")"
                                : r.get() + ".replace(" + expr(a.get(0)) + ", " + atom(expr(a.get(1))) + ".encode_utf8(&mut [0; 4]))";
                    case "replaceAll/2":
                        return q("text::replace_all(" + strRef(scope) + ", " + strRef(a.get(0)) + ", " + strRef(a.get(1)) + ")");
                    case "replaceFirst/2":
                        return q("text::replace_first(" + strRef(scope) + ", " + strRef(a.get(0)) + ", " + strRef(a.get(1)) + ")");
                    case "split/1":
                        return q("text::split(" + strRef(scope) + ", " + strRef(a.get(0)) + ")");
                    case "compareTo/1":
                        return "fastrsc_java::string::compare_to(" + strRef(scope) + ", " + strRef(a.get(0)) + ")";
                    case "toCharArray/0":
                        return "text::to_char_array(" + strRef(scope) + ")";
                    default:
                        return bad(c, "String." + name);
                }
            case LIST:
                switch (sel) {
                    case "add/1":
                        return r.get() + ".add(" + value(a.get(0), rt.arg(0)) + ")";
                    case "add/2":
                        return q(r.get() + ".add_at(" + value(a.get(0), RustTypes.I32) + ", " + value(a.get(1), rt.arg(0)) + ")");
                    case "get/1":
                        return q(r.get() + ".get(" + value(a.get(0), RustTypes.I32) + ")");
                    case "set/2":
                        return q(r.get() + ".set(" + value(a.get(0), RustTypes.I32) + ", " + value(a.get(1), rt.arg(0)) + ")");
                    case "size/0":
                        return r.get() + ".size()";
                    case "isEmpty/0":
                        return r.get() + ".is_empty()";
                    case "clear/0":
                        return r.get() + ".clear()";
                    case "contains/1":
                        return r.get() + ".contains(" + key(a.get(0), rt.arg(0)) + ")";
                    case "indexOf/1":
                        return r.get() + ".index_of(" + key(a.get(0), rt.arg(0)) + ")";
                    case "remove/1":
                        return d.getParam(0).describeType().equals("int") ? q(r.get() + ".remove_at(" + value(a.get(0), RustTypes.I32) + ")")
                                : r.get() + ".remove(" + key(a.get(0), rt.arg(0)) + ")";
                    case "addAll/1":
                        return ty(a.get(0)).is(Kind.LIST) ? r.get() + ".add_all(&" + recv(a.get(0)) + ")" : bad(c, "addAll of a " + ty(a.get(0)).kind());
                    case "toArray/0":
                        return r.get() + ".to_array()";
                    case "toArray/1":
                        // An array content names is filled where it is long enough, which the content reads after.
                        if (a.get(0) instanceof com.github.javaparser.ast.expr.NameExpr) {
                            count("List.toArray into a named array: filled, and a copy returned");
                            return r.get() + ".to_array_into(&" + recv(a.get(0)) + ")";
                        }
                        return r.get() + ".to_array()";
                    case "removeIf/1":
                        return a.get(0) instanceof LambdaExpr l ? q(r.get() + ".remove_if(" + closure(l, false, List.of(rt.arg(0))).replaceFirst("^\\|(\\w+): ", "|$1: &") + ")") : bad(c, "removeIf");
                    case "forEach/1":
                        return a.get(0) instanceof LambdaExpr l ? q("stream::for_each(" + r.get() + ".to_vec(), " + closure(l, false, List.of(rt.arg(0))) + ")") : bad(c, "forEach");
                    default:
                        return bad(c, "List." + name);
                }
            case MAP:
                switch (sel) {
                    case "put/2":
                        return owner.endsWith("Builder") ? r.get() + ".with(" + value(a.get(0), rt.arg(0)) + ", " + value(a.get(1), rt.arg(1)) + ")"
                                : r.get() + ".put(" + value(a.get(0), rt.arg(0)) + ", " + value(a.get(1), rt.arg(1)) + ")";
                    case "build/0":
                        return r.get();
                    case "get/1":
                        return r.get() + ".get(" + key(a.get(0), rt.arg(0)) + ")";
                    case "getOrDefault/2":
                        return r.get() + ".get_or_default(" + key(a.get(0), rt.arg(0)) + ", " + value(a.get(1), rt.arg(1)) + ")";
                    case "containsKey/1":
                        return r.get() + ".contains_key(" + key(a.get(0), rt.arg(0)) + ")";
                    case "remove/1":
                        return r.get() + ".remove(" + key(a.get(0), rt.arg(0)) + ")";
                    case "size/0":
                        return r.get() + ".size()";
                    case "isEmpty/0":
                        return r.get() + ".is_empty()";
                    case "keySet/0":
                        return "List::from_vec(" + r.get() + ".keys())";
                    case "values/0":
                        return "List::from_vec(" + r.get() + ".values())";
                    case "entrySet/0":
                        return "List::from_vec(" + r.get() + ".entries())";
                    case "forEach/1":
                        return a.get(0) instanceof LambdaExpr l ? q(r.get() + ".for_each(" + closure(l, false, List.of(rt.arg(0), rt.arg(1))) + ")") : bad(c, "Map.forEach");
                    case "equals/1":
                        return ty(a.get(0)).is(Kind.MAP) && !nul(a.get(0)) ? r.get() + ".equals_map(&" + recv(a.get(0)) + ")" : bad(c, "Map.equals of a " + ty(a.get(0)).kind());
                    default:
                        return bad(c, "Map." + name);
                }
            case SET:
                switch (sel) {
                    case "add/1":
                        return r.get() + ".add(" + value(a.get(0), rt.arg(0)) + ")";
                    case "contains/1":
                        return r.get() + ".contains(" + key(a.get(0), rt.arg(0)) + ")";
                    case "remove/1":
                        return r.get() + ".remove(" + key(a.get(0), rt.arg(0)) + ")";
                    case "size/0":
                        return r.get() + ".size()";
                    case "isEmpty/0":
                        return r.get() + ".is_empty()";
                    case "toArray/0", "toArray/1":
                        return r.get() + ".to_array()";
                    case "containsAll/1":
                        return ty(a.get(0)).is(Kind.LIST) || ty(a.get(0)).is(Kind.SET) ? r.get() + ".contains_all(" + recv(a.get(0)) + ".to_vec())" : bad(c, "containsAll of a " + ty(a.get(0)).kind());
                    default:
                        return bad(c, "Set." + name);
                }
            case SB:
                switch (sel) {
                    case "append/1": {
                        Ty at = ty(a.get(0));
                        String x = at.is(Kind.STRING) ? (nul(a.get(0)) ? "&" + atom(place(a.get(0))) : strRef(a.get(0)))
                                : at.is(Kind.PRIM) || at.is(Kind.ENUM) ? (at.is(Kind.ENUM) ? atom(expr(a.get(0))) + ".name()" : expr(a.get(0)))
                                : at.is(Kind.SB) ? "&" + atom(place(a.get(0))) : bad(c, "StringBuilder.append of a " + at.kind());
                        return r.get() + ".append(" + x + ")";
                    }
                    case "toString/0":
                        return "jstr(&" + r.get() + ")";
                    case "length/0":
                        return r.get() + ".length()";
                    case "setLength/1":
                        return q(r.get() + ".set_length(" + value(a.get(0), RustTypes.I32) + ")");
                    case "insert/2":
                        return q(r.get() + ".insert(" + value(a.get(0), RustTypes.I32) + ", " + (ty(a.get(1)).is(Kind.STRING) ? strRef(a.get(1)) : expr(a.get(1))) + ")");
                    case "substring/2":
                        return q(r.get() + ".substring(" + value(a.get(0), RustTypes.I32) + ", " + value(a.get(1), RustTypes.I32) + ")");
                    default:
                        return bad(c, "StringBuilder." + name);
                }
            case OPT:
                switch (sel) {
                    case "isPresent/0":
                        return atom(place(scope)) + ".is_some()";
                    case "get/0":
                        return q("nn(&" + place(scope) + ")");
                    default:
                        return bad(c, "Optional." + name);
                }
            case TUPLE:
                switch (sel) {
                    case "getKey/0", "getLeft/0":
                        return r.get() + ".0.clone()";
                    case "getValue/0", "getRight/0":
                        return r.get() + ".1.clone()";
                    default:
                        return bad(c, "Entry." + name);
                }
            case FAULT:
                switch (sel) {
                    case "getMessage/0":
                        return r.get() + ".get_message()";
                    case "toString/0":
                        return r.get() + ".to_string()";
                    case "printStackTrace/0":
                        return "()";
                    default:
                        return bad(c, "Throwable." + name);
                }
            case ENUM:
                switch (sel) {
                    case "name/0", "toString/0":
                        return owner.equals("java.lang.Enum") ? r.get() + ".name().to_string()" : null;
                    case "ordinal/0":
                        return r.get() + ".ordinal()";
                    case "compareTo/1":
                        return "(" + r.get() + ".ordinal() - " + atom(expr(a.get(0))) + ".ordinal())";
                    default:
                        return null;
                }
            case PRIM:
                switch (sel) {
                    case "intValue/0":
                        return cast(r.get(), rt, RustTypes.I32, scope);
                    case "longValue/0":
                        return cast(r.get(), rt, RustTypes.I64, scope);
                    case "doubleValue/0":
                        return cast(r.get(), rt, RustTypes.F64, scope);
                    case "booleanValue/0":
                        return r.get();
                    case "toString/0":
                        return "jstr(" + r.get() + ")";
                    default:
                        return bad(c, "the boxed " + name);
                }
            default:
                return null;
        }
    }

    /** A string argument of a {@code str} method: a pattern, which a {@code &String} is not. */
    private String strArg(Expression e) {
        String s = strRef(e);
        return s.startsWith("&") ? atom(s.substring(1)) + ".as_str()" : s;
    }

    private String format(MethodCallExpr c) {
        List<Expression> a = c.getArguments();
        if (a.size() == 2 && ty(a.get(1)).is(Kind.ARR)) {
            return bad(c, "String.format of an array of arguments");
        }
        count("String.format: fastrsc_java::format");
        String arg = imp.ref("fastrsc_java::format::Arg");
        StringBuilder b = new StringBuilder("text::format(" + strRef(a.get(0)) + ", &[");
        for (int i = 1; i < a.size(); i++) {
            Expression x = a.get(i);
            Ty t = ty(x);
            if (nul(x) && t.is(Kind.STRING)) {
                // %s of a null reference prints "null".
                b.append(arg).append("::Str(").append(atom(place(x))).append(".as_deref().unwrap_or(\"null\"))");
            } else if (nul(x)) {
                b.append(bad(x, "a nullable argument of String.format"));
            } else if (t.is(Kind.STRING)) {
                b.append(arg).append("::Str(").append(strRef(x)).append(")");
            } else if (t.is(Kind.PRIM)) {
                String v = switch (t.name()) {
                    case "i32" -> "Int(" + expr(x) + ")";
                    case "i64" -> "Long(" + expr(x) + ")";
                    case "f64" -> "Double(" + expr(x) + ")";
                    case "f32" -> "Float(" + expr(x) + ")";
                    case "bool" -> "Boolean(" + expr(x) + ")";
                    case "char" -> "Char(" + atom(expr(x)) + " as u16)";
                    case "i16" -> "Short(" + expr(x) + ")";
                    default -> "Byte(" + expr(x) + ")";
                };
                b.append(arg).append("::").append(v);
            } else if (t.is(Kind.ENUM)) {
                b.append(arg).append("::Str(").append(atom(expr(x))).append(".name())");
            } else {
                b.append(bad(x, "an argument of String.format that is a " + t.kind()));
            }
            b.append(", ");
        }
        return q(b + "])");
    }

    // ---- lambdas, object creation, anonymous classes

    /**
     * A lambda. {@code kept} is one handed to something that may run it later: it takes its context as an argument and
     * owns what it uses. One run at once (a stream's, a {@code removeIf}'s) borrows.
     */
    private String closure(LambdaExpr l, boolean kept, List<Ty> paramTypes) {
        count(kept ? "lambda kept for later: a move closure taking its context" : "lambda run at once: a borrowing closure");
        Ctx saved = cx;
        StringBuilder before = out;
        StringBuilder pre = new StringBuilder();
        Set<String> rebound = new java.util.TreeSet<>();
        if (kept) {
            for (NameExpr n : l.findAll(NameExpr.class)) {
                Ref r = m.lookup(n.getNameAsString(), n, n);
                if (r.local() != null && !inside(r.local().decl(), l) && !n.getNameAsString().equals("script") && rebound.add(n.getNameAsString())) {
                    pre.append("let ").append(RustNames.snake(n.getNameAsString())).append(" = ").append(name(n, true)).append(";\n");
                }
            }
        }
        cx = cx.copy();
        cx.closure = true;
        cx.tries = new ArrayDeque<>();
        cx.breaks = new ArrayDeque<>();
        cx.plain.addAll(rebound);
        if (kept && saved.captures != null && saved.outerExpr != null) {
            pre.append("let outer = ").append(saved.outerExpr).append(".clone();\n");
            cx.outerExpr = "outer";
        } else if (kept && saved.captures == null && saved.instance && saved.selfExpr.equals("self") && !saved.enumSelf) {
            pre.append("let this = self.rc();\n");
            cx.selfExpr = "this";
        }
        boolean nullable = false;
        Ty returns = RustTypes.UNKNOWN;
        for (ReturnStmt r : l.findAll(ReturnStmt.class, r -> RustModel.returnsFrom(r) == l)) {
            if (r.getExpression().isPresent()) {
                nullable |= nul(r.getExpression().get());
                if (!(r.getExpression().get() instanceof NullLiteralExpr) && returns.is(Kind.UNKNOWN)) {
                    returns = ty(r.getExpression().get());
                }
            }
        }
        cx.returns = returns;
        cx.returnsNullable = nullable;
        cx.returnsElems = false;
        StringBuilder params = new StringBuilder(kept ? "cx: &Cx" : "");
        for (int i = 0; i < l.getParameters().size(); i++) {
            Parameter p = l.getParameter(i);
            Ty t = paramTypes != null && i < paramTypes.size() ? paramTypes.get(i) : p.getType().isUnknownType() ? lambdaParam(l, i) : types.of(RustModel.resolve(p.getType()));
            params.append(params.length() == 0 ? "" : ", ").append(RustNames.snake(p.getNameAsString()));
            if (!t.is(Kind.UNKNOWN) && !t.is(Kind.OBJECT) && !t.is(Kind.TYPEVAR)) {
                params.append(": ").append(render(t, false, false));
            }
        }
        out = new StringBuilder();
        if (l.getBody() instanceof BlockStmt b) {
            for (Statement s : b.getStatements()) {
                statement(s);
            }
            Statement last = b.getStatements().isEmpty() ? null : b.getStatements().getLast().get();
            if (!(last instanceof ReturnStmt) && !(last instanceof ThrowStmt)) {
                out.append("Ok(())\n");
            }
        } else {
            Expression e = ((ExpressionStmt) l.getBody()).getExpression();
            Ty t = ty(e);
            // A kept lambda of a void method (a Runnable's) drops its expression's value, as Java does.
            if (t.is(Kind.VOID) || e instanceof AssignExpr || (e instanceof UnaryExpr u && step(u) != null) || (kept && lambdaParam(l, -1).is(Kind.VOID))) {
                expressionStatement(e);
                out.append("Ok(())\n");
            } else {
                out.append("Ok(").append(expr(e)).append(")\n");
            }
        }
        String body = out.toString();
        out = before;
        cx = saved;
        Ty declared = returns.is(Kind.UNKNOWN) && nullable ? lambdaParam(l, -1) : RustTypes.UNKNOWN;
        String result = declared.is(Kind.UNKNOWN) || declared.is(Kind.TYPEVAR) || declared.is(Kind.OBJECT) || declared.is(Kind.VOID) ? "_" : render(declared, true, false);
        String text = (kept ? "move " : "") + "|" + params + "| -> Result<" + result + "> {\n" + body + "}";
        return pre.length() == 0 ? text : "{\n" + pre + text + "\n}";
    }

    /** A lambda parameter's type from the interface the lambda implements. */
    private Ty lambdaParam(LambdaExpr l, int i) {
        try {
            ResolvedType t = RustSolve.lambdaParam(l, i);
            return t == null ? RustTypes.UNKNOWN : types.of(t);
        } catch (RuntimeException | StackOverflowError e) {
            return RustTypes.UNKNOWN;
        }
    }

    private String create(ObjectCreationExpr o) {
        ResolvedType rt = RustModel.resolve(o.getType());
        Ty t = types.of(rt);
        List<Expression> a = o.getArguments();
        if (o.getAnonymousClassBody().isPresent()) {
            return anonymous(o, t);
        }
        switch (t.kind()) {
            case LIST:
                return a.size() == 1 && !ty(a.get(0)).is(Kind.PRIM) ? "List::from_vec(" + recv(a.get(0)) + ".to_vec())" : "List::new()";
            case MAP:
                if (t.qn().endsWith("ConcurrentHashMap")) {
                    count("ConcurrentHashMap: a HashMap, the game thread its only user");
                }
                return !a.isEmpty() && ty(a.get(0)).is(Kind.MAP) ? bad(o, "a map made from another")
                        : t.qn().endsWith("LinkedHashMap") || t.qn().endsWith("Builder") ? "Map::linked()" : "Map::hash()";
            case SET:
                return a.isEmpty() || ty(a.get(0)).is(Kind.PRIM) ? "Set::hash()"
                        : ty(a.get(0)).is(Kind.LIST) || ty(a.get(0)).is(Kind.SET) ? "Set::from_vec(" + recv(a.get(0)) + ".to_vec())" : bad(o, "a set made from a " + ty(a.get(0)).kind());
            case SB:
                return a.size() == 1 && ty(a.get(0)).is(Kind.STRING) ? "StringBuilder::from(" + strRef(a.get(0)) + ")" : "StringBuilder::new()";
            case TUPLE:
                return "(" + exprAs(a.get(0), t.arg(0), false, false, false) + ", " + exprAs(a.get(1), t.arg(1), false, false, false) + ")";
            case FAULT:
                return fault(o);
            case PRIM, STRING:
                return a.size() == 1 ? expr(a.get(0)) : bad(o, "new " + o.getType());
            default:
                break;
        }
        ResolvedConstructorDeclaration d = m.constructor(o);
        String key = m.graph.resolve(o);
        if (d == null || key == null || t.qn() == null) {
            return bad(o, "the unresolved constructor of " + o.getType());
        }
        if (m.isTranslated(t.qn())) {
            return q(ref(t.qn()) + "::" + facade.constructorName(d) + "(" + contextArg(d, a) + arguments(d, key, a, false) + ")");
        }
        return q(ref(t.qn()) + "::" + facade.constructor(d, false) + "(" + contextArg(d, a) + arguments(d, key, a, true) + ")");
    }

    private String anonymous(ObjectCreationExpr o, Ty base) {
        NodeList<BodyDeclaration<?>> members = o.getAnonymousClassBody().get();
        if ((base.is(Kind.LIST) || base.is(Kind.MAP) || base.is(Kind.SET)) && members.stream().allMatch(b -> b instanceof InitializerDeclaration)) {
            count("double-brace initializer: a block that fills the collection");
            String made = base.is(Kind.LIST) ? "List::new()" : base.is(Kind.SET) ? "Set::hash()" : base.qn().endsWith("LinkedHashMap") ? "Map::linked()" : "Map::hash()";
            StringBuilder before = out;
            String wasImplicit = implicit;
            Ty wasTy = implicitTy;
            out = new StringBuilder();
            implicit = "made";
            implicitTy = base;
            for (BodyDeclaration<?> b : members) {
                block(((InitializerDeclaration) b).getBody(), false);
            }
            String body = out.toString();
            out = before;
            implicit = wasImplicit;
            implicitTy = wasTy;
            return "{\nlet made = " + made + ";\n" + body + "made\n}";
        }
        if (base.qn() == null || !(base.is(Kind.HANDLE) || base.is(Kind.TRAIT))) {
            return bad(o, "an anonymous class of " + o.getType());
        }
        ResolvedConstructorDeclaration d = m.constructor(o);
        String key = m.graph.resolve(o);
        if (d == null || key == null) {
            return bad(o, "an anonymous class of the interface " + o.getType());
        }
        count("anonymous class: a struct of what it captures, implementing the class's Hooks trait");
        String name = topName + "Anon" + (++anons);
        Ctx site = cx;
        StringBuilder before = out;
        out = new StringBuilder();
        cx = new Ctx();
        cx.cls = o;
        cx.classKey = m.classKey(o);
        cx.classQn = site.classQn;
        cx.instance = true;
        cx.captures = new LinkedHashMap<>();
        cx.handleQn = base.qn();
        cx.outerExpr = site.captures != null ? (site.outerExpr == null ? null : "self.outer") : site.instance && site.selfExpr.equals("self") && !site.enumSelf ? "self.outer" : null;
        String hooksPath = types.path(base.qn(), crate) + "Hooks";
        StringBuilder hooks = new StringBuilder();
        StringBuilder own = new StringBuilder();
        List<VariableDeclarator> fields = new ArrayList<>();
        for (BodyDeclaration<?> b : members) {
            if (b instanceof MethodDeclaration md) {
                boolean overrides = !m.overridden.getOrDefault(String.valueOf(CallGraph.key(md)), List.of()).isEmpty();
                StringBuilder to = overrides ? hooks : own;
                out = new StringBuilder();
                if (overrides) {
                    try {
                        facade.hook(base.qn(), md.resolve());
                    } catch (RuntimeException e) {
                        out.append(bad(md, "an anonymous class's method that does not resolve")).append(";\n");
                    }
                    method(md, hooksPath);
                } else {
                    method(md, null);
                }
                to.append(out);
            } else if (b instanceof FieldDeclaration f) {
                fields.addAll(f.getVariables());
            } else {
                hooks.append(bad(b, "an anonymous class's " + b.getClass().getSimpleName())).append(";\n");
            }
        }
        Map<String, Local> captures = cx.captures;
        String outerExpr = cx.outerExpr;
        String anonKey = cx.classKey;
        cx = site;
        out = before;
        Node outerType = o;
        while (outerType != null && !(outerType instanceof TypeDeclaration)) {
            outerType = outerType.getParentNode().orElse(null);
        }
        String outerName = outerType == null ? null : ref(((TypeDeclaration<?>) outerType).getFullyQualifiedName().orElse("?"));
        StringBuilder struct = new StringBuilder("pub struct " + name + " {\n");
        StringBuilder init = new StringBuilder("Rc::new(" + name + " {\n");
        if (outerExpr != null) {
            struct.append("outer: Rc<").append(outerName).append(">,\n");
            init.append("outer: ").append(site.captures != null ? site.outerExpr + ".clone()" : site.closure && site.selfExpr.equals("this") ? "this.clone()" : "self.rc()").append(",\n");
        }
        for (Local l : captures.values()) {
            ResolvedType lt = RustModel.resolve(l.type());
            Ty t = types.of(lt);
            if (l.decl() instanceof Parameter p && p.isVarArgs()) {
                t = new Ty(Kind.ARR, null, null, List.of(t));
            }
            String rust = RustNames.snake(l.name());
            struct.append(rust).append(": ").append(renderSlot(t, l.slot())).append(",\n");
            String at = site.captures != null && !site.plain.contains(l.name()) && !inside(l.decl(), site.cls) ? "self." + rust : rust;
            if (site.captures != null && at.startsWith("self.")) {
                site.captures.put(l.name(), l);
            }
            init.append(rust).append(": ").append(at).append(".clone(),\n");
        }
        for (VariableDeclarator v : fields) {
            Ty t = types.of(RustModel.resolve(v.getType()));
            String slot = "f:" + anonKey + "." + v.getNameAsString();
            String rust = RustNames.snake(v.getNameAsString());
            struct.append(rust).append(": Field<").append(renderSlot(t, slot)).append(">,\n");
            String d0 = v.getInitializer().isPresent() ? exprAs(v.getInitializer().get(), t, m.isNullable(slot), m.isNullable(slot + "[]"), false) : defaultOf(t, m.isNullable(slot));
            init.append(rust).append(": Field::new(").append(d0 == null ? bad(v, "an anonymous class's field with no initial value") : d0).append("),\n");
        }
        struct.append("}\n");
        init.append("})");
        hooks.append("fn java_class(&self) -> &'static str {\n\"").append(m.binaryNames.of(o)).append("\"\n}\n");
        hoisted.append(struct).append("impl ").append(imp.ref(hooksPath)).append(" for ").append(name).append(" {\n").append(hooks).append("}\n");
        if (own.length() > 0) {
            hoisted.append("impl ").append(name).append(" {\n").append(own).append("}\n");
        }
        String args = arguments(d, key, o.getArguments(), true);
        return q(ref(base.qn()) + "::" + facade.constructor(d, true) + "(" + contextArg(d, o.getArguments()) + args + ", " + init + ")");
    }
}
