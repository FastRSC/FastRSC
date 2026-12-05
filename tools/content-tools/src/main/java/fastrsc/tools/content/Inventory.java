package fastrsc.tools.content;

import com.github.javaparser.ast.CompilationUnit;
import com.github.javaparser.ast.Node;
import com.github.javaparser.ast.body.CallableDeclaration;
import com.github.javaparser.ast.body.ClassOrInterfaceDeclaration;
import com.github.javaparser.ast.body.MethodDeclaration;
import com.github.javaparser.ast.body.TypeDeclaration;
import com.github.javaparser.ast.expr.Expression;
import com.github.javaparser.ast.expr.FieldAccessExpr;
import com.github.javaparser.ast.expr.LambdaExpr;
import com.github.javaparser.ast.expr.MethodCallExpr;
import com.github.javaparser.ast.expr.MethodReferenceExpr;
import com.github.javaparser.ast.expr.NameExpr;
import com.github.javaparser.ast.expr.ObjectCreationExpr;
import com.github.javaparser.ast.stmt.CatchClause;
import com.github.javaparser.ast.stmt.DoStmt;
import com.github.javaparser.ast.stmt.ForEachStmt;
import com.github.javaparser.ast.stmt.ForStmt;
import com.github.javaparser.ast.stmt.TryStmt;
import com.github.javaparser.ast.stmt.WhileStmt;
import com.github.javaparser.ast.type.ClassOrInterfaceType;
import com.github.javaparser.resolution.declarations.ResolvedMethodDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedValueDeclaration;
import com.github.javaparser.resolution.types.ResolvedReferenceType;
import java.io.IOException;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.function.Predicate;
import java.util.stream.Collectors;

/**
 * The inventory of the API the reference's plugin tree uses outside itself: every core method,
 * constructor, field, constant and supertype a plugin file names, with its use count, the files that
 * use it, and whether it can wait, reads the plugin's ambient context or draws from the dispatch
 * stream ({@link CallGraph}). Writes a summary ({@code .md}) and the full table ({@code .csv}).
 *
 * <p>Usage: {@code Inventory <reference server dir> <summary.md> <table.csv>}.
 */
public final class Inventory {

    private static final int TOP = 15;
    private static final Set<String> BROAD_CATCHES = Set.of("Exception", "Throwable", "RuntimeException",
            "PluginInterruptedException", "ScriptEndedException", "InterruptedException", "Error");

    /** One API element and its uses. */
    static final class Element {
        final String key;
        final String kind;
        final String type;
        final String member;
        int uses;
        int inBlock;
        final TreeSet<String> files = new TreeSet<>();
        boolean waits;
        boolean context;
        boolean draws;

        Element(String key, String kind, String type, String member) {
            this.key = key;
            this.kind = kind;
            this.type = type;
            this.member = member;
        }

        String area() {
            return Areas.of(type, member, kind);
        }
    }

    private final Sources sources;
    private final CallGraph graph;
    private final Map<String, Element> elements = new TreeMap<>();
    private final Map<String, Integer> unresolved = new TreeMap<>();
    private final Map<String, Integer> libraries = new TreeMap<>();
    private final Map<String, Boolean> staticMethods = new HashMap<>();
    private final Map<String, Integer> chainShapes = new HashMap<>();
    private final List<String> catchHazards = new ArrayList<>();
    private final List<String> finallyHazards = new ArrayList<>();
    private final List<String> lambdaWaits = new ArrayList<>();
    private final List<String> anonymousWaits = new ArrayList<>();
    private final List<String> blockHazards = new ArrayList<>();
    private final List<String> delayLoops = new ArrayList<>();
    private int unresolvedUses;

    private Inventory(Sources sources, CallGraph graph) {
        this.sources = sources;
        this.graph = graph;
    }

    public static void main(String[] args) throws IOException {
        if (args.length != 3) {
            System.err.println("usage: Inventory <reference server dir> <summary.md> <table.csv>");
            System.exit(2);
        }
        long start = System.nanoTime();
        Sources sources = new Sources(Path.of(args[0])).load(true);
        System.out.printf("parsed %d plugin and %d core files%n", sources.pluginUnits.size(), sources.coreUnits.size());
        CallGraph graph = new CallGraph(sources).build();
        System.out.printf("call graph: %d callables, %d calls resolved, %d not (%.0f s)%n", graph.declared.size(),
                graph.resolvedCalls, graph.unresolvedCalls, (System.nanoTime() - start) / 1e9);
        Inventory inv = new Inventory(sources, graph);
        inv.collect();
        Files.writeString(Path.of(args[2]), inv.csv());
        Files.writeString(Path.of(args[1]), inv.summary(Path.of(args[0])));
        System.out.printf("%d elements, %d uses; written in %.0f s%n", inv.elements.size(),
                inv.elements.values().stream().mapToInt(e -> e.uses).sum(), (System.nanoTime() - start) / 1e9);
    }

    private void collect() {
        for (Map.Entry<String, CompilationUnit> e : sources.pluginUnits.entrySet()) {
            String file = e.getKey();
            CompilationUnit cu = e.getValue();
            for (MethodCallExpr call : cu.findAll(MethodCallExpr.class)) {
                method(file, call, graph.resolve(call), call.getNameAsString());
                chain(call);
            }
            for (ObjectCreationExpr call : cu.findAll(ObjectCreationExpr.class)) {
                String key = graph.resolve(call);
                method(file, call, key, call.getTypeAsString());
                if (call.getAnonymousClassBody().isPresent()) {
                    supertype(file, call, call.getType());
                }
            }
            for (MethodReferenceExpr ref : cu.findAll(MethodReferenceExpr.class)) {
                try {
                    ResolvedMethodDeclaration m = ref.resolve();
                    method(file, ref, m.getQualifiedSignature(), ref.getIdentifier());
                } catch (RuntimeException | StackOverflowError ex) {
                    miss(ref.toString());
                }
            }
            for (FieldAccessExpr f : cu.findAll(FieldAccessExpr.class)) {
                value(file, f, () -> f.resolve());
            }
            for (NameExpr n : cu.findAll(NameExpr.class)) {
                value(file, n, () -> n.resolve());
            }
            for (ClassOrInterfaceDeclaration c : cu.findAll(ClassOrInterfaceDeclaration.class)) {
                for (ClassOrInterfaceType t : c.getExtendedTypes()) {
                    supertype(file, c, t);
                }
                for (ClassOrInterfaceType t : c.getImplementedTypes()) {
                    supertype(file, c, t);
                }
            }
            hazards(file, cu);
        }
        for (Element el : elements.values()) {
            if (el.kind.endsWith("method") || el.kind.equals("constructor")) {
                el.waits = graph.waits.contains(el.key);
                el.context = graph.context.contains(el.key);
                el.draws = graph.draws.contains(el.key);
            }
        }
    }

    private void method(String file, Node site, String key, String name) {
        if (key == null) {
            miss(name);
            return;
        }
        int paren = key.indexOf('(');
        int dot = key.lastIndexOf('.', paren);
        String type = key.substring(0, dot);
        if (!sources.isCore(type)) {
            if (!type.startsWith("com.openrsc.server.")) {
                String[] p = type.split("\\.");
                libraries.merge(p.length > 2 ? p[0] + "." + p[1] + "." + p[2] : type, 1, Integer::sum);
            }
            return;
        }
        String kind;
        if (site instanceof ObjectCreationExpr) {
            kind = "constructor";
        } else {
            kind = isStatic(site, key) ? "static method" : "method";
        }
        use(file, site, key, kind, type, key.substring(dot + 1));
    }

    private boolean isStatic(Node site, String key) {
        return staticMethods.computeIfAbsent(key, k -> {
            try {
                if (site instanceof MethodCallExpr mc) {
                    return mc.resolve().isStatic();
                }
                if (site instanceof MethodReferenceExpr mr) {
                    return mr.resolve().isStatic();
                }
            } catch (RuntimeException | StackOverflowError e) {
                return false;
            }
            return false;
        });
    }

    private interface Resolver {
        ResolvedValueDeclaration resolve();
    }

    private void value(String file, Expression site, Resolver resolver) {
        ResolvedValueDeclaration v;
        try {
            v = resolver.resolve();
        } catch (RuntimeException | StackOverflowError e) {
            return;
        }
        String type;
        String kind;
        boolean isStatic;
        try {
            if (v.isEnumConstant()) {
                type = v.asEnumConstant().getType().describe();
                kind = "constant";
            } else if (v.isField()) {
                type = v.asField().declaringType().getQualifiedName();
                isStatic = v.asField().isStatic();
                kind = isStatic && v.getName().equals(v.getName().toUpperCase(Locale.ROOT)) ? "constant"
                        : isStatic ? "static field" : "field";
            } else {
                return;
            }
        } catch (RuntimeException | StackOverflowError e) {
            return;
        }
        if (!sources.isCore(type)) {
            return;
        }
        use(file, site, type + "." + v.getName(), kind, type, v.getName());
    }

    private void supertype(String file, Node site, ClassOrInterfaceType t) {
        String type;
        try {
            type = t.resolve().asReferenceType().getQualifiedName();
        } catch (RuntimeException | StackOverflowError e) {
            miss(t.getNameAsString());
            return;
        }
        if (sources.isCore(type)) {
            String kind = site instanceof ObjectCreationExpr ? "anonymous subclass" : "supertype";
            use(file, site, type + " (" + kind + ")", kind, type, Areas.simple(type));
        }
    }

    private void use(String file, Node site, String key, String kind, String type, String member) {
        Element el = elements.computeIfAbsent(key, k -> new Element(k, kind, type, member));
        el.uses++;
        el.files.add(file);
        if (inBlock(site)) {
            el.inBlock++;
        }
    }

    private void miss(String name) {
        unresolvedUses++;
        unresolved.merge(name, 1, Integer::sum);
    }

    /** True inside a trigger's {@code block*} method. */
    private static boolean inBlock(Node site) {
        Optional<Node> m = CallGraph.ancestor(site, MethodDeclaration.class);
        return m.isPresent() && m.get() instanceof MethodDeclaration d && CallGraph.isTriggerMethod(d, "block");
    }

    /**
     * The shape of a call chain on core types: the member names from the first core call to the
     * outermost, e.g. {@code getCarriedItems().getInventory().countId}. Only outermost calls count.
     */
    private void chain(MethodCallExpr call) {
        if (call.getParentNode().orElse(null) instanceof MethodCallExpr parent && parent.getScope().orElse(null) == call) {
            return;
        }
        List<String> names = new ArrayList<>();
        Expression e = call;
        while (e instanceof MethodCallExpr mc) {
            String key = graph.resolved.get(mc);
            if (key == null || !sources.isCore(key.substring(0, key.lastIndexOf('.', key.indexOf('('))))) {
                break;
            }
            names.addFirst(mc.getNameAsString());
            e = mc.getScope().orElse(null);
        }
        if (names.size() >= 2) {
            chainShapes.merge(String.join("().", names), 1, Integer::sum);
        }
    }

    private void hazards(String file, CompilationUnit cu) {
        Predicate<MethodCallExpr> waits = c -> {
            String k = graph.resolved.get(c);
            return k != null && graph.waits.contains(k);
        };
        for (TryStmt t : cu.findAll(TryStmt.class)) {
            Optional<CallableDeclaration<?>> owner = CallGraph.enclosing(t);
            boolean waitsInside = t.getTryBlock().findAll(MethodCallExpr.class).stream()
                    .filter(c -> CallGraph.enclosing(c).orElse(null) == owner.orElse(null))
                    .anyMatch(waits);
            if (!waitsInside) {
                continue;
            }
            for (CatchClause c : t.getCatchClauses()) {
                String caught = c.getParameter().getType().asString();
                for (String alt : caught.split("\\|")) {
                    if (BROAD_CATCHES.contains(alt.trim())) {
                        catchHazards.add(where(file, c) + " catches " + caught);
                    }
                }
            }
            if (t.getFinallyBlock().isPresent()) {
                finallyHazards.add(where(file, t) + " finally around a wait");
            }
        }
        for (MethodCallExpr c : cu.findAll(MethodCallExpr.class)) {
            if (!waits.test(c)) {
                continue;
            }
            if (CallGraph.ancestor(c, LambdaExpr.class).isPresent()) {
                lambdaWaits.add(where(file, c) + " " + c.getNameAsString() + " in a lambda");
            }
            Optional<CallableDeclaration<?>> around = CallGraph.enclosing(c);
            if (around.isPresent() && CallGraph.ancestor(around.get(), ObjectCreationExpr.class).isPresent()) {
                anonymousWaits.add(where(file, c) + " " + c.getNameAsString() + " in an anonymous class");
            }
        }
        for (MethodDeclaration m : cu.findAll(MethodDeclaration.class)) {
            if (!CallGraph.isTriggerMethod(m, "block")) {
                continue;
            }
            String k = CallGraph.key(m);
            if (k == null) {
                continue;
            }
            List<String> why = new ArrayList<>();
            if (graph.waits.contains(k)) {
                why.add("waits");
            }
            if (graph.context.contains(k)) {
                why.add("reads the plugin context");
            }
            if (graph.draws.contains(k)) {
                why.add("draws");
            }
            if (!why.isEmpty()) {
                blockHazards.add(where(file, m) + " " + m.getNameAsString() + " " + String.join(", ", why));
            }
        }
        List<Node> loops = new ArrayList<>();
        loops.addAll(cu.findAll(WhileStmt.class));
        loops.addAll(cu.findAll(DoStmt.class));
        loops.addAll(cu.findAll(ForStmt.class));
        loops.addAll(cu.findAll(ForEachStmt.class));
        for (Node loop : loops) {
            boolean delays = loop.findAll(MethodCallExpr.class).stream()
                    .filter(c -> CallGraph.ancestor(c, WhileStmt.class, DoStmt.class, ForStmt.class, ForEachStmt.class)
                            .orElse(null) == loop)
                    .anyMatch(c -> {
                        String k = graph.resolved.get(c);
                        return k != null && (k.endsWith(".delay()") || k.endsWith(".delay(int)"));
                    });
            if (delays) {
                delayLoops.add(where(file, loop) + " " + loop.getClass().getSimpleName().replace("Stmt", "").toLowerCase(Locale.ROOT));
            }
        }
    }

    private static String where(String file, Node n) {
        return file + ":" + n.getBegin().map(p -> p.line).orElse(0);
    }

    // ---------------------------------------------------------------- output

    private String csv() {
        StringBuilder s = new StringBuilder("area,kind,type,member,uses,files,in_block,waits,context,draws,file_list\n");
        for (Element e : sorted(elements.values())) {
            s.append(cell(e.area())).append(',').append(cell(e.kind)).append(',').append(cell(e.type)).append(',')
                    .append(cell(e.member)).append(',').append(e.uses).append(',').append(e.files.size()).append(',')
                    .append(e.inBlock).append(',').append(e.waits).append(',').append(e.context).append(',')
                    .append(e.draws).append(',').append(cell(String.join(";", e.files))).append('\n');
        }
        return s.toString();
    }

    private static String cell(String v) {
        return v.contains(",") || v.contains("\"") ? "\"" + v.replace("\"", "\"\"") + "\"" : v;
    }

    private static List<Element> sorted(java.util.Collection<Element> c) {
        return c.stream().sorted(Comparator.comparingInt((Element e) -> Areas.ORDER.indexOf(e.area()))
                .thenComparing(Comparator.comparingInt((Element e) -> e.uses).reversed())
                .thenComparing(e -> e.key)).toList();
    }

    private String summary(Path server) {
        StringWriter out = new StringWriter();
        PrintWriter w = new PrintWriter(out);
        List<Element> all = new ArrayList<>(elements.values());
        List<Element> callables = all.stream().filter(e -> e.kind.endsWith("method") || e.kind.equals("constructor")).toList();
        int uses = all.stream().mapToInt(e -> e.uses).sum();
        int callUses = callables.stream().mapToInt(e -> e.uses).sum();
        long typesUsed = all.stream().map(e -> e.type).distinct().count();
        w.println("# Content API inventory");
        w.println();
        w.println("Generated by `tools/content-tools` (`Inventory`, `./gradlew :content-tools:inventory`) from the");
        w.println("reference's plugin tree at `" + revision(server) + "` (`server/plugins`, " + sources.pluginUnits.size()
                + " files): every core element a plugin");
        w.println("file names, resolved with javaparser's symbol solver against `server/src` and `server/lib`. The");
        w.println("full table is `content-api-inventory.csv` beside this file: one row per element, with the files");
        w.println("that use it. Do not edit either by hand.");
        w.println();
        w.println("Flags, carried up the call graph of core and plugins together (`CallGraph`):");
        w.println("- **waits**: can pause the plugin, i.e. reaches `PluginTask.pause` (`PluginTask.java:89-100`);");
        w.println("- **context**: reads the plugin thread's ambient task (`PluginTask.getContextPluginTask`): its owner,");
        w.println("  interacting NPC, batch;");
        w.println("- **draws**: draws from the dispatch context's stream (`plugin:<class>` in a plugin), i.e. reaches a");
        w.println("  `DataConversions` draw with no stream scope of its own on the way.");
        w.println();
        w.println("A call reaches every override the sources declare, so the flags over-approximate.");
        w.println();
        w.println("## Headline");
        w.println();
        w.println("| | |");
        w.println("|---|---|");
        w.printf("| Plugin files | %d |%n", sources.pluginUnits.size());
        w.printf("| Core elements used | %,d, from %d core types |%n", all.size(), typesUsed);
        w.printf("| Uses | %,d |%n", uses);
        w.printf("| Callables (methods, constructors) | %,d elements, %,d calls |%n", callables.size(), callUses);
        for (String kind : List.of("static method", "method", "constructor", "field", "static field", "constant",
                "supertype", "anonymous subclass")) {
            List<Element> k = all.stream().filter(e -> e.kind.equals(kind)).toList();
            w.printf("| %s | %,d elements, %,d uses |%n", kind, k.size(), k.stream().mapToInt(e -> e.uses).sum());
        }
        long waiting = callables.stream().filter(e -> e.waits).count();
        long ctx = callables.stream().filter(e -> e.context).count();
        long drawing = callables.stream().filter(e -> e.draws).count();
        w.printf("| Callables that can wait | %d elements, %,d calls |%n", waiting,
                callables.stream().filter(e -> e.waits).mapToInt(e -> e.uses).sum());
        w.printf("| Callables that read the plugin context | %d elements, %,d calls |%n", ctx,
                callables.stream().filter(e -> e.context).mapToInt(e -> e.uses).sum());
        w.printf("| Callables that draw from the dispatch stream | %d elements, %,d calls |%n", drawing,
                callables.stream().filter(e -> e.draws).mapToInt(e -> e.uses).sum());
        w.printf("| Calls the symbol solver could not resolve | %,d of %,d in the plugin tree (%.2f%%) |%n",
                unresolvedUses, unresolvedUses + callUses + libraries.values().stream().mapToInt(i -> i).sum(),
                100.0 * unresolvedUses / Math.max(1, unresolvedUses + callUses));
        w.println();

        coverage(w, callables);
        areas(w, all);
        waitingHelpers(w, callables);
        contextHelpers(w, callables);
        triggers(w);
        pluginSide(w);
        topTypes(w, all);
        chains(w);
        constants(w, all);
        libraries(w);
        w.flush();
        return out.toString();
    }

    /** The reference checkout's commit, abbreviated, or "?" when git cannot say. */
    static String revision(Path server) {
        try {
            Process p = new ProcessBuilder("git", "-C", server.toString(), "rev-parse", "--short=9", "HEAD")
                    .redirectErrorStream(true).start();
            String out = new String(p.getInputStream().readAllBytes(), java.nio.charset.StandardCharsets.UTF_8).trim();
            return p.waitFor() == 0 ? out : "?";
        } catch (IOException e) {
            return "?";
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            return "?";
        }
    }

    private void coverage(PrintWriter w, List<Element> callables) {
        List<Integer> counts = callables.stream().map(e -> e.uses).sorted(Comparator.reverseOrder()).toList();
        int total = counts.stream().mapToInt(i -> i).sum();
        w.println("## How concentrated the calls are");
        w.println();
        w.println("Callables (methods and constructors) only, by use count.");
        w.println();
        w.println("| Share of calls | Callables needed |");
        w.println("|---|---|");
        for (int pct : new int[] {50, 80, 90, 95, 99, 100}) {
            int sum = 0;
            int n = 0;
            for (int c : counts) {
                if (sum * 100L >= (long) pct * total) {
                    break;
                }
                sum += c;
                n++;
            }
            w.printf("| %d%% | %,d |%n", pct, n);
        }
        long once = callables.stream().filter(e -> e.uses == 1).count();
        long oneFile = callables.stream().filter(e -> e.files.size() == 1).count();
        w.println();
        w.printf("%,d callables are called once, and %,d from one file only.%n", once, oneFile);
        w.println();
    }

    private void areas(PrintWriter w, List<Element> all) {
        Map<String, List<Element>> by = all.stream().collect(Collectors.groupingBy(Element::area, LinkedHashMap::new, Collectors.toList()));
        w.println("## By area");
        w.println();
        w.println("| Area | Elements | Uses | Files | Can wait | Read context | Draw |");
        w.println("|---|---|---|---|---|---|---|");
        for (String a : Areas.ORDER) {
            List<Element> l = by.getOrDefault(a, List.of());
            Set<String> files = new TreeSet<>();
            l.forEach(e -> files.addAll(e.files));
            w.printf("| %s | %,d | %,d | %d | %d | %d | %d |%n", a, l.size(), l.stream().mapToInt(e -> e.uses).sum(), files.size(),
                    l.stream().filter(e -> e.waits).count(), l.stream().filter(e -> e.context).count(),
                    l.stream().filter(e -> e.draws).count());
        }
        w.println();
        for (String a : Areas.ORDER) {
            List<Element> l = by.getOrDefault(a, List.of()).stream()
                    .filter(e -> !e.kind.equals("constant"))
                    .sorted(Comparator.comparingInt((Element e) -> e.uses).reversed()).toList();
            if (l.isEmpty()) {
                continue;
            }
            w.println("### " + a);
            w.println();
            w.println("| Element | Kind | Uses | Files | Flags |");
            w.println("|---|---|---|---|---|");
            for (Element e : l.subList(0, Math.min(TOP, l.size()))) {
                w.printf("| `%s` | %s | %,d | %d | %s |%n", label(e), e.kind, e.uses, e.files.size(), flags(e));
            }
            if (l.size() > TOP) {
                w.printf("| … %d more | | %,d | | |%n", l.size() - TOP, l.subList(TOP, l.size()).stream().mapToInt(e -> e.uses).sum());
            }
            w.println();
        }
    }

    private void waitingHelpers(PrintWriter w, List<Element> callables) {
        List<Element> l = callables.stream().filter(e -> e.waits)
                .sorted(Comparator.comparingInt((Element e) -> e.uses).reversed()).toList();
        w.println("## Every callable that can wait");
        w.println();
        w.println("| Element | Area | Uses | Files | In a block | Flags |");
        w.println("|---|---|---|---|---|---|");
        for (Element e : l) {
            w.printf("| `%s` | %s | %,d | %d | %d | %s |%n", label(e), e.area(), e.uses, e.files.size(), e.inBlock, flags(e));
        }
        w.println();
    }

    private void contextHelpers(PrintWriter w, List<Element> callables) {
        List<Element> l = callables.stream().filter(e -> e.context && !e.waits)
                .sorted(Comparator.comparingInt((Element e) -> e.uses).reversed()).toList();
        w.println("## Callables that read the plugin context but never wait");
        w.println();
        w.println("| Element | Area | Uses | Files | In a block |");
        w.println("|---|---|---|---|---|");
        for (Element e : l) {
            w.printf("| `%s` | %s | %,d | %d | %d |%n", label(e), e.area(), e.uses, e.files.size(), e.inBlock);
        }
        w.println();
    }

    private void triggers(PrintWriter w) {
        Map<String, Integer> classes = new TreeMap<>();
        Map<String, Integer> blocks = new TreeMap<>();
        Map<String, Integer> ons = new TreeMap<>();
        Map<String, Integer> waitingOns = new TreeMap<>();
        Map<String, List<String>> simpleNames = new TreeMap<>();
        for (Map.Entry<String, CompilationUnit> e : sources.pluginUnits.entrySet()) {
            for (TypeDeclaration<?> t : e.getValue().getTypes()) {
                if (!(t instanceof ClassOrInterfaceDeclaration c) || c.isInterface()) {
                    continue;
                }
                List<String> implemented = new ArrayList<>();
                try {
                    for (ResolvedReferenceType a : c.resolve().getAllAncestors()) {
                        if (a.getQualifiedName().startsWith(CallGraph.TRIGGERS)) {
                            implemented.add(a.getQualifiedName().substring(CallGraph.TRIGGERS.length()));
                        }
                    }
                } catch (RuntimeException | StackOverflowError ex) {
                    continue;
                }
                if (implemented.isEmpty()) {
                    continue;
                }
                simpleNames.computeIfAbsent(c.getNameAsString(), k -> new ArrayList<>()).add(e.getKey());
                for (String trig : implemented) {
                    classes.merge(trig, 1, Integer::sum);
                    String verb = trig.substring(0, trig.length() - "Trigger".length());
                    for (MethodDeclaration m : c.getMethodsByName("block" + verb)) {
                        blocks.merge(trig, 1, Integer::sum);
                        m.getParameters();
                    }
                    for (MethodDeclaration m : c.getMethodsByName("on" + verb)) {
                        ons.merge(trig, 1, Integer::sum);
                        String k = CallGraph.key(m);
                        if (k != null && graph.waits.contains(k)) {
                            waitingOns.merge(trig, 1, Integer::sum);
                        }
                    }
                }
            }
        }
        w.println("## Triggers");
        w.println();
        w.println("Top-level plugin classes whose type hierarchy reaches each trigger interface (`AbstractShop` included),");
        w.println("the `block*`/`on*` methods they declare themselves, and the `on*` methods that can wait.");
        w.println();
        w.println("| Trigger | Classes | `block*` declared | `on*` declared | `on*` that can wait |");
        w.println("|---|---|---|---|---|");
        classes.entrySet().stream().sorted(Map.Entry.<String, Integer>comparingByValue().reversed())
                .forEach(e -> w.printf("| %s | %d | %d | %d | %d |%n", e.getKey(), e.getValue(),
                        blocks.getOrDefault(e.getKey(), 0), ons.getOrDefault(e.getKey(), 0), waitingOns.getOrDefault(e.getKey(), 0)));
        w.println();
        List<String> clashes = simpleNames.entrySet().stream().filter(e -> e.getValue().size() > 1)
                .map(e -> "`" + e.getKey() + "`: " + String.join(", ", e.getValue())).toList();
        w.println("Plugin events are de-duplicated on the class's simple name and the method (`PluginHandler.java:252`,");
        w.println("`GameTickEventStore.java:172-226`), so trigger classes sharing a simple name share keys:");
        w.println();
        if (clashes.isEmpty()) {
            w.println("- none.");
        }
        clashes.forEach(c -> w.println("- " + c));
        w.println();
    }

    private void pluginSide(PrintWriter w) {
        int methods = 0;
        int waiting = 0;
        int ctx = 0;
        int drawing = 0;
        int recursive = 0;
        Set<String> waitingFiles = new TreeSet<>();
        Set<String> contextFiles = new TreeSet<>();
        Set<String> drawFiles = new TreeSet<>();
        for (Map.Entry<String, CompilationUnit> e : sources.pluginUnits.entrySet()) {
            for (CallableDeclaration<?> d : e.getValue().findAll(CallableDeclaration.class)) {
                String k = CallGraph.key(d);
                if (k == null) {
                    continue;
                }
                methods++;
                if (graph.waits.contains(k)) {
                    waiting++;
                    waitingFiles.add(e.getKey());
                    if (graph.callees.getOrDefault(k, Set.of()).contains(k)) {
                        recursive++;
                    }
                }
                if (graph.context.contains(k)) {
                    ctx++;
                    contextFiles.add(e.getKey());
                }
                if (graph.draws.contains(k)) {
                    drawing++;
                    drawFiles.add(e.getKey());
                }
            }
        }
        Set<String> needsHandle = new TreeSet<>(waitingFiles);
        needsHandle.addAll(contextFiles);
        needsHandle.addAll(drawFiles);
        w.println("## The plugin side");
        w.println();
        w.println("Plugin methods and constructors, and what the codemod has to thread a script handle through.");
        w.println();
        w.println("| | Callables | Files |");
        w.println("|---|---|---|");
        w.printf("| Declared in the plugin tree | %,d | %d |%n", methods, sources.pluginUnits.size());
        w.printf("| Can wait | %,d | %d |%n", waiting, waitingFiles.size());
        w.printf("| Read the plugin context | %,d | %d |%n", ctx, contextFiles.size());
        w.printf("| Draw from the dispatch stream | %,d | %d |%n", drawing, drawFiles.size());
        w.printf("| Any of the three | | %d |%n", needsHandle.size());
        w.printf("| Can wait and call themselves (batch recursion) | %,d | |%n", recursive);
        w.println();
        section(w, "Waiting calls inside a `try` that catches the interrupt (`Exception`, `Throwable`, …)",
                "Upstream's interrupt (`PluginTask.java:111-124`, thrown from the pause at `:89-100`) would be caught here and the plugin would go on.",
                catchHazards);
        section(w, "`finally` blocks around a wait", "These would run when upstream interrupts the plugin.", finallyHazards);
        section(w, "Waiting calls inside a lambda", "Synchronous lambdas (`forEach`) wait as the method around them does.", lambdaWaits);
        section(w, "Waiting calls inside an anonymous class",
                "An event's or listener's body runs on the game thread with no plugin task: `delay` returns at once and"
                        + " context reads throw (`Functions.java:159-165`).", anonymousWaits);
        section(w, "`block*` methods that wait, read the plugin context or draw",
                "A block runs on the game thread (`PluginHandler.java:208-209`): no task, so `delay` returns at once and a"
                        + " context read throws, which counts as not blocking (`:214-216`).", blockHazards);
        section(w, "Loops that call `delay` directly",
                "Polling loops; with continuations each pass is one resume per tick.", delayLoops);
    }

    private static void section(PrintWriter w, String title, String note, List<String> items) {
        w.println("### " + title + " (" + items.size() + ")");
        w.println();
        w.println(note);
        w.println();
        if (items.isEmpty()) {
            w.println("- none");
        }
        items.forEach(i -> w.println("- `" + i + "`"));
        w.println();
    }

    private void topTypes(PrintWriter w, List<Element> all) {
        Map<String, List<Element>> by = all.stream().filter(e -> !e.kind.equals("constant"))
                .collect(Collectors.groupingBy(e -> e.type));
        w.println("## Core types by use");
        w.println();
        w.println("Methods, constructors and fields (constants apart), by declaring type: the surface a facade keeping");
        w.println("upstream's types would have to offer.");
        w.println();
        w.println("| Type | Elements | Uses | Files |");
        w.println("|---|---|---|---|");
        by.entrySet().stream()
                .sorted(Comparator.comparingInt((Map.Entry<String, List<Element>> e) -> e.getValue().stream().mapToInt(x -> x.uses).sum()).reversed())
                .limit(40)
                .forEach(e -> {
                    Set<String> files = new TreeSet<>();
                    e.getValue().forEach(x -> files.addAll(x.files));
                    w.printf("| `%s` | %d | %,d | %d |%n", Areas.simple(e.getKey()), e.getValue().size(),
                            e.getValue().stream().mapToInt(x -> x.uses).sum(), files.size());
                });
        w.printf("%n%d types in all.%n%n", by.size());
    }

    private void chains(PrintWriter w) {
        int total = chainShapes.values().stream().mapToInt(i -> i).sum();
        long once = chainShapes.values().stream().filter(i -> i == 1).count();
        w.println("## Call chains on core types");
        w.println();
        w.printf("Outermost calls whose receiver is itself a core call (`player.getCarriedItems().getInventory().add`):%n"
                + "%,d uses of %,d distinct shapes, %,d of them used once. A codemod onto a reshaped API needs a rule per%n"
                + "shape.%n", total, chainShapes.size(), once);
        w.println();
        w.println("| Shape | Uses |");
        w.println("|---|---|");
        chainShapes.entrySet().stream().sorted(Map.Entry.<String, Integer>comparingByValue().reversed()).limit(25)
                .forEach(e -> w.printf("| `%s` | %,d |%n", e.getKey(), e.getValue()));
        w.println();
    }

    private void constants(PrintWriter w, List<Element> all) {
        Map<String, List<Element>> by = all.stream().filter(e -> e.kind.equals("constant"))
                .collect(Collectors.groupingBy(e -> e.type));
        w.println("## Constants, by type");
        w.println();
        w.println("| Type | Constants | Uses |");
        w.println("|---|---|---|");
        by.entrySet().stream()
                .sorted(Comparator.comparingInt((Map.Entry<String, List<Element>> e) -> e.getValue().stream().mapToInt(x -> x.uses).sum()).reversed())
                .limit(25)
                .forEach(e -> w.printf("| `%s` | %,d | %,d |%n", Areas.simple(e.getKey()), e.getValue().size(),
                        e.getValue().stream().mapToInt(x -> x.uses).sum()));
        w.println();
    }

    private void libraries(PrintWriter w) {
        w.println("## Outside the server");
        w.println();
        w.println("Calls into the JDK and `server/lib`, by package prefix; the port keeps these as they are.");
        w.println();
        w.println("| Package | Calls |");
        w.println("|---|---|");
        libraries.entrySet().stream().sorted(Map.Entry.<String, Integer>comparingByValue().reversed()).limit(20)
                .forEach(e -> w.printf("| `%s` | %,d |%n", e.getKey(), e.getValue()));
        w.println();
        w.println("## Unresolved names");
        w.println();
        w.println("| Name | Uses |");
        w.println("|---|---|");
        unresolved.entrySet().stream().sorted(Map.Entry.<String, Integer>comparingByValue().reversed()).limit(20)
                .forEach(e -> w.printf("| `%s` | %,d |%n", e.getKey(), e.getValue()));
        w.println();
    }

    private static String label(Element e) {
        String simple = Areas.simple(e.type);
        if (e.kind.equals("supertype") || e.kind.equals("anonymous subclass")) {
            return simple;
        }
        String member = e.member;
        if (e.kind.endsWith("method") || e.kind.equals("constructor")) {
            member = member.replaceAll("[a-z0-9_]+\\.(?=[A-Za-z])", "");
        }
        return e.kind.equals("constructor") ? "new " + member : simple + "." + member;
    }

    private static String flags(Element e) {
        List<String> f = new ArrayList<>();
        if (e.waits) {
            f.add("waits");
        }
        if (e.context) {
            f.add("context");
        }
        if (e.draws) {
            f.add("draws");
        }
        return String.join(", ", f);
    }
}
