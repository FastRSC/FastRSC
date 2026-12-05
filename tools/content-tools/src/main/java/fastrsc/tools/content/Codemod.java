package fastrsc.tools.content;

import com.github.javaparser.JavaParser;
import com.github.javaparser.StaticJavaParser;
import com.github.javaparser.ast.CompilationUnit;
import com.github.javaparser.ast.ImportDeclaration;
import com.github.javaparser.ast.Node;
import com.github.javaparser.ast.body.CallableDeclaration;
import com.github.javaparser.ast.body.MethodDeclaration;
import com.github.javaparser.ast.body.Parameter;
import com.github.javaparser.ast.body.VariableDeclarator;
import com.github.javaparser.ast.expr.Expression;
import com.github.javaparser.ast.expr.FieldAccessExpr;
import com.github.javaparser.ast.expr.MethodCallExpr;
import com.github.javaparser.ast.expr.NameExpr;
import com.github.javaparser.ast.expr.ObjectCreationExpr;
import com.github.javaparser.ast.type.ClassOrInterfaceType;
import com.github.javaparser.printer.lexicalpreservation.LexicalPreservingPrinter;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.TreeMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Rewrites reference plugin sources onto fastrsc's content API, keeping every line it does not have to
 * touch as it was (javaparser's lexical-preserving printer), so a ported file reviews as a small diff
 * against its source.
 *
 * <p>The rewrite is a function of the whole reference tree, never of the slice being ported: the call
 * graph that decides a method's signature is built over every plugin and core file, so a method gets
 * the same signature whichever slice ports it, and slices ported apart compile together.
 *
 * <ol>
 *   <li><b>Names.</b> {@code com.openrsc.server.plugins.{authentic,custom,retro,shared}.*} becomes
 *       {@code fastrsc.content.plugins.*}; every other {@code com.openrsc.server.*} becomes
 *       {@code fastrsc.content.api.*}, in packages, imports and fully qualified names alike. The content
 *       API keeps upstream's types, names and semantics under that root.</li>
 *   <li><b>The script handle.</b> Every trigger's {@code on*} method, and every plugin method the call
 *       graph says can wait, reads the plugin context or draws from the dispatch stream, takes
 *       {@code Script script} first; every call to such a method, plugin or core, passes {@code script}
 *       first. Nothing else can wait, so every place a script can pause shows in its signature.</li>
 *   <li><b>Code that runs off the plugin task</b> (a {@code block*} method, an anonymous class's body)
 *       has no script: a call there to a helper that needs one becomes {@code Detached.<helper>}, which
 *       does what upstream's does on a thread with no plugin task ({@code delay} returns at once, a
 *       context read throws), and is reported for review.</li>
 * </ol>
 *
 * <p>What it reports instead of rewriting: a named class's override of a core method that would need
 * the script (the content API decides that signature), constructors that would need it, a name
 * {@code script} already in use, and direct uses of {@code PluginTask}, threads or monitors.
 *
 * <p>Usage: {@code Codemod <reference server dir> <out source root> <files, comma separated>}: plugin
 * files relative to {@code server/plugins}, or {@code src:} and a core file relative to {@code server/src}
 * for data the content API takes over unchanged (an id enum).
 */
public final class Codemod {

    static final String SCRIPT_TYPE = "fastrsc.content.runtime.Script";
    static final String DETACHED_TYPE = "fastrsc.content.runtime.Detached";
    static final String PARAM = "script";
    /** A file of {@code server/src} rather than the plugin tree: data the content API takes over as it is (ids, enums). */
    static final String CORE_PREFIX = "src:";
    private static final Pattern PLUGIN_TREE = Pattern.compile("^com\\.openrsc\\.server\\.plugins\\.(authentic|custom|retro|shared)(\\.|$)");
    private static final String OLD_ROOT = "com.openrsc.server";

    /**
     * Core methods whose facade signature takes the script although upstream's neither waits nor reads
     * the context:
     * <ul>
     *   <li>overrides that do, and that upstream runs on the plugin's thread. A quest's or a minigame's
     *       {@code handleReward} runs inside {@code sendQuestComplete} or {@code sendMiniGameComplete}
     *       (Player.java:2770-2786), in the plugin that completes it. Every override takes the script too;</li>
     *   <li>{@code DataConversions.getRandom()}, the generator itself (DataConversions.java:420-422): the
     *       call graph marks its callers as drawing, but it draws nothing until its caller does, so only
     *       this names it. The facade's is a {@code java.util.Random} over the script's stream.</li>
     * </ul>
     */
    static final Set<String> SCRIPTED_CORE = Set.of(
            "com.openrsc.server.plugins.QuestInterface.handleReward(com.openrsc.server.model.entity.player.Player)",
            "com.openrsc.server.plugins.MiniGameInterface.handleReward(com.openrsc.server.model.entity.player.Player)",
            "com.openrsc.server.util.rsc.DataConversions.getRandom()");

    /**
     * Core static fields that upstream's one world per process fills at boot and content reads, by class and name: a
     * read becomes a call of the same name, which the facade answers from the running script's world, since one JVM
     * holds several worlds. {@code CaptchaGenerator}'s sleep word lists (CaptchaGenerator.java:29-34).
     */
    static final Map<String, Set<String>> WORLD_STATICS = Map.of("CaptchaGenerator", Set.of("prerenderedSleepwordsSize",
            "prerenderedSleepwordsSpecialSize", "usingPrerenderedSleepwords", "usingPrerenderedSleepwordsSpecial", "prerenderedSleepwords",
            "prerenderedSleepwordsSpecial"));

    private final Sources sources;
    private final CallGraph graph;
    private final Set<String> needs = new HashSet<>();
    private final Map<String, List<String>> report = new TreeMap<>();

    Codemod(Sources sources, CallGraph graph) {
        this.sources = sources;
        this.graph = graph;
        needs.addAll(graph.waits);
        needs.addAll(graph.context);
        needs.addAll(graph.draws);
    }

    public static void main(String[] args) throws IOException {
        if (args.length != 3 || args[2].isBlank()) {
            System.err.println("usage: Codemod <reference server dir> <out source root> <plugin files, comma separated>");
            System.exit(2);
        }
        Sources sources = new Sources(Path.of(args[0])).load(true);
        CallGraph graph = new CallGraph(sources).build();
        Codemod c = new Codemod(sources, graph);
        Path out = Path.of(args[1]);
        for (String rel : args[2].split(",")) {
            c.port(rel.trim(), out);
        }
        c.printReport();
    }

    void printReport() {
        report.forEach((file, lines) -> {
            System.out.println(file);
            lines.forEach(l -> System.out.println("  " + l));
        });
    }

    /** Names: the plugin tree to {@code fastrsc.content.plugins}, the rest of the server to {@code fastrsc.content.api}. */
    static String rename(String qualified) {
        Matcher m = PLUGIN_TREE.matcher(qualified);
        if (m.find()) {
            return "fastrsc.content.plugins." + qualified.substring("com.openrsc.server.plugins.".length());
        }
        if (qualified.equals(OLD_ROOT) || qualified.startsWith(OLD_ROOT + ".")) {
            return "fastrsc.content.api" + qualified.substring(OLD_ROOT.length());
        }
        return qualified;
    }

    /**
     * What one file's rewrite does, decided on its own parse: the calls' resolved keys are kept here, not
     * in the graph, so the parse is let go once the file is written.
     */
    private record Plan(Set<CallableDeclaration<?>> takesScript, Map<MethodCallExpr, Boolean> scriptCalls, Map<MethodCallExpr, String> keys) {}

    void port(String rel, Path outRoot) throws IOException {
        Path source = rel.startsWith(CORE_PREFIX) ? sources.core.resolve(rel.substring(CORE_PREFIX.length()))
                : sources.plugins.resolve(rel);
        CompilationUnit cu = new JavaParser(sources.lexical).parse(source).getResult().orElseThrow();
        List<String> notes = report.computeIfAbsent(rel, k -> new ArrayList<>());
        Plan plan = plan(cu, notes);
        LexicalPreservingPrinter.setup(cu);
        apply(cu, plan, notes);
        String pkg = cu.getPackageDeclaration().map(p -> p.getNameAsString()).orElse("");
        Path out = outRoot.resolve(pkg.replace('.', '/')).resolve(source.getFileName());
        Files.createDirectories(out.getParent());
        Files.writeString(out, LexicalPreservingPrinter.print(cu));
        notes.addFirst("-> " + outRoot.relativize(out));
    }

    /**
     * Whether a callable takes the script handle in fastrsc: the one rule declarations and call sites
     * share, so every file ported, plugin or core, agrees on a signature.
     * <ul>
     *   <li>A trigger's {@code on*} method always does: the trigger interface's own, and every
     *       implementation's.</li>
     *   <li>Otherwise one that waits, reads the plugin context or draws, unless it is a {@code block*}
     *       method, sits in an anonymous class, is abstract, overrides a core or library method, or is a
     *       core method plugin code overrides: those keep upstream's signature, and their calls that
     *       need the script run detached.</li>
     * </ul>
     */
    boolean takesScript(String key) {
        CallableDeclaration<?> d = graph.declared.get(key);
        if (!(d instanceof MethodDeclaration m)) {
            return false;
        }
        if (isTriggerOn(m) || isTriggerInterfaceOn(m) || scripted(key)) {
            return true;
        }
        if (!needs.contains(key) || inAnonymous(m) || isBlock(m) || m.isAbstract() || isInterfaceAbstract(m)) {
            return false;
        }
        return !overridesCore(m) && !overriddenByPlugin(key) && !overridesLibrary(key);
    }

    /** Each condition of {@link #takesScript} for one callable, for checking a decision. */
    String explain(String key) {
        CallableDeclaration<?> d = graph.declared.get(key);
        if (!(d instanceof MethodDeclaration m)) {
            return key + ": not a declared method";
        }
        return key + ": trigger=" + (isTriggerOn(m) || isTriggerInterfaceOn(m)) + " scripted=" + scripted(key) + " needs=" + needs.contains(key)
                + " anonymous=" + inAnonymous(m) + " block=" + isBlock(m) + " abstract=" + (m.isAbstract() || isInterfaceAbstract(m))
                + " overridesCore=" + overridesCore(m) + " overriddenByPlugin=" + overriddenByPlugin(key)
                + " overridesLibrary=" + overridesLibrary(key) + " callers=" + graph.callers.getOrDefault(key, Set.of()).size();
    }

    /** One of {@link #SCRIPTED_CORE}, or an override of one. */
    private boolean scripted(String key) {
        return SCRIPTED_CORE.contains(key) || overridesScripted(key);
    }

    private boolean overridesScripted(String key) {
        String signature = key.substring(key.lastIndexOf('.', key.indexOf('(')));
        for (String base : graph.callers.getOrDefault(key, Set.of())) {
            if (SCRIPTED_CORE.contains(base) && base.endsWith(signature) && graph.callees.getOrDefault(base, Set.of()).contains(key)) {
                return true;
            }
        }
        return false;
    }

    /** True when the method overrides one a library or the JDK declares, whose signature is fixed. */
    private boolean overridesLibrary(String key) {
        String signature = key.substring(key.lastIndexOf('.', key.indexOf('(')));
        for (String base : graph.callers.getOrDefault(key, Set.of())) {
            if (base.endsWith(signature) && !graph.declared.containsKey(base)
                    && graph.callees.getOrDefault(base, Set.of()).contains(key)) {
                return true;
            }
        }
        return false;
    }

    /** Every decision, made on the unmodified tree, where symbols still resolve. */
    private Plan plan(CompilationUnit cu, List<String> notes) {
        Set<CallableDeclaration<?>> takes = java.util.Collections.newSetFromMap(new IdentityHashMap<>());
        for (MethodDeclaration m : cu.findAll(MethodDeclaration.class)) {
            String key = CallGraph.keyOnce(m);
            boolean trigger = isTriggerOn(m) || isTriggerInterfaceOn(m) || key != null && scripted(key);
            boolean needed = key != null && needs.contains(key);
            if (!trigger && !needed) {
                continue;
            }
            if (key == null ? trigger : takesScript(key)) {
                takes.add(m);
                if (declares(m, PARAM)) {
                    notes.add(where(m) + " " + m.getNameAsString() + " already names something '" + PARAM + "'");
                }
                continue;
            }
            if (inAnonymous(m)) {
                continue;
            }
            if (overridesCore(m)) {
                notes.add(where(m) + " " + m.getNameAsString() + " overrides a core method and needs the script:"
                        + " the content API's signature decides; left as it is");
            } else if (isBlock(m)) {
                notes.add(where(m) + " " + m.getNameAsString() + " is a block and needs the script: its calls run detached");
            } else {
                notes.add(where(m) + " " + m.getNameAsString() + " is overridden by plugin code and needs the script:"
                        + " left as it is");
            }
        }
        for (var ctor : cu.findAll(com.github.javaparser.ast.body.ConstructorDeclaration.class)) {
            String key = CallGraph.keyOnce(ctor);
            if (key != null && needs.contains(key)) {
                notes.add(where(ctor) + " a constructor that needs the script: left as it is");
            }
        }
        Map<MethodCallExpr, Boolean> calls = new IdentityHashMap<>();
        Map<MethodCallExpr, String> keys = new IdentityHashMap<>();
        for (MethodCallExpr call : cu.findAll(MethodCallExpr.class)) {
            String key = CallGraph.resolveOnce(call);
            keys.put(call, key);
            if (key == null) {
                if (looksLikeHelper(call)) {
                    notes.add(where(call) + " " + call.getNameAsString() + " did not resolve");
                }
                continue;
            }
            if (!takesScript(key)) {
                if (key.startsWith("com.openrsc.server.event.rsc.PluginTask.")) {
                    notes.add(where(call) + " uses PluginTask directly");
                }
                continue;
            }
            Optional<CallableDeclaration<?>> around = CallGraph.enclosing(call);
            boolean hasScript = around.isPresent() && takes.contains(around.get());
            calls.put(call, hasScript);
            if (!hasScript) {
                notes.add(where(call) + " " + call.getNameAsString() + " runs off the plugin task: "
                        + (isCoreHelper(key) ? "Detached." + call.getNameAsString() : "passes Detached.NO_SCRIPT"));
            }
        }
        for (ObjectCreationExpr n : cu.findAll(ObjectCreationExpr.class)) {
            if (n.getTypeAsString().equals("Thread")) {
                notes.add(where(n) + " starts a thread");
            }
        }
        cu.findAll(com.github.javaparser.ast.stmt.SynchronizedStmt.class)
                .forEach(s -> notes.add(where(s) + " synchronized block"));
        return new Plan(takes, calls, keys);
    }

    private void apply(CompilationUnit cu, Plan plan, List<String> notes) {
        int params = 0;
        int args = 0;
        int detached = 0;
        for (CallableDeclaration<?> d : plan.takesScript()) {
            d.getParameters().addFirst(new Parameter(new ClassOrInterfaceType(null, "Script"), PARAM));
            params++;
        }
        for (Map.Entry<MethodCallExpr, Boolean> e : plan.scriptCalls().entrySet()) {
            MethodCallExpr call = e.getKey();
            if (e.getValue()) {
                call.getArguments().addFirst(new NameExpr(PARAM));
                args++;
            } else if (isCoreHelper(plan.keys().get(call)) && (call.getScope().isEmpty() || isStaticHelperScope(call))) {
                call.setScope(new NameExpr("Detached"));
                detached++;
            } else {
                // A core or plugin method that takes the script, called with no task: none, as upstream has none
                // there, so its helpers behave as off the task.
                call.getArguments().addFirst(new FieldAccessExpr(new NameExpr("Detached"), "NO_SCRIPT"));
                detached++;
            }
        }
        cu.getPackageDeclaration().ifPresent(p -> p.setName(rename(p.getNameAsString())));
        for (ImportDeclaration imp : cu.getImports()) {
            String renamed = rename(imp.getNameAsString());
            if (!renamed.equals(imp.getNameAsString())) {
                imp.setName(renamed);
            }
        }
        for (ClassOrInterfaceType t : cu.findAll(ClassOrInterfaceType.class)) {
            String written = t.asString();
            if (written.startsWith(OLD_ROOT + ".")) {
                String renamed = rename(t.getNameWithScope());
                t.replace(StaticJavaParser.parseClassOrInterfaceType(renamed + t.getTypeArguments().map(a -> "<" + a + ">").orElse("")));
            }
        }
        int worldStatics = 0;
        for (FieldAccessExpr f : cu.findAll(FieldAccessExpr.class)) {
            if (f.getScope() instanceof NameExpr scope && WORLD_STATICS.getOrDefault(scope.getNameAsString(), Set.of()).contains(f.getNameAsString())
                    && cu.getImports().stream().anyMatch(i -> i.getNameAsString().endsWith(".util.rsc." + scope.getNameAsString()))) {
                f.replace(new MethodCallExpr(scope.clone(), f.getNameAsString()));
                worldStatics++;
            }
        }
        if (worldStatics > 0) {
            notes.add(worldStatics + " reads of a core static became the running world's");
        }
        for (FieldAccessExpr f : cu.findAll(FieldAccessExpr.class)) {
            if (f.getParentNode().orElse(null) instanceof FieldAccessExpr) {
                continue;
            }
            String written = f.toString();
            if (written.startsWith(OLD_ROOT + ".")) {
                f.replace(StaticJavaParser.parseExpression(rename(written)));
            }
        }
        if (params > 0 || args > 0) {
            cu.addImport(SCRIPT_TYPE);
        }
        if (detached > 0) {
            cu.addImport(DETACHED_TYPE);
        }
        notes.addFirst(params + " signatures take the script, " + args + " calls pass it, " + detached + " calls run detached");
    }

    private static boolean isTriggerOn(MethodDeclaration m) {
        return CallGraph.isTriggerMethod(m, "on");
    }

    /** An {@code on*} method of a trigger interface itself. */
    private static boolean isTriggerInterfaceOn(MethodDeclaration m) {
        if (!m.getNameAsString().startsWith("on") || m.getParameters().isEmpty()) {
            return false;
        }
        return m.getParentNode().orElse(null) instanceof com.github.javaparser.ast.body.ClassOrInterfaceDeclaration c && c.isInterface()
                && c.getFullyQualifiedName().orElse("").startsWith(CallGraph.TRIGGERS);
    }

    private static boolean isInterfaceAbstract(MethodDeclaration m) {
        return m.getParentNode().orElse(null) instanceof com.github.javaparser.ast.body.ClassOrInterfaceDeclaration c && c.isInterface()
                && !m.isDefault() && !m.isStatic() && m.getBody().isEmpty();
    }

    /** True when a plugin type declares an override of this method: the override keeps the signature. */
    private boolean overriddenByPlugin(String key) {
        String signature = key.substring(key.lastIndexOf('.', key.indexOf('(')));
        String own = key.substring(0, key.lastIndexOf('.', key.indexOf('(')));
        if (!sources.isCore(own)) {
            return false;
        }
        if (graph.declared.get(key) instanceof MethodDeclaration self && (self.isStatic() || self.isPrivate())) {
            return false;
        }
        for (String o : graph.callees.getOrDefault(key, Set.of())) {
            if (o.equals(key) || !o.endsWith(signature)
                    || graph.declared.get(o) instanceof MethodDeclaration od && (od.isStatic() || od.isPrivate())) {
                continue;
            }
            String type = o.substring(0, o.lastIndexOf('.', o.indexOf('(')));
            if (!sources.isCore(type) && graph.callers.getOrDefault(o, Set.of()).contains(key)) {
                return true;
            }
        }
        return false;
    }

    private static boolean isBlock(MethodDeclaration m) {
        return CallGraph.isTriggerMethod(m, "block");
    }

    private static boolean inAnonymous(Node n) {
        return CallGraph.ancestor(n, ObjectCreationExpr.class).isPresent();
    }

    /** True when a named class's method overrides one a core type declares (not a trigger's). */
    private boolean overridesCore(MethodDeclaration m) {
        if (m.isStatic() || m.isPrivate()) {
            return false;
        }
        String signature;
        List<com.github.javaparser.resolution.types.ResolvedReferenceType> ancestors;
        try {
            signature = m.resolve().getSignature();
            Node type = CallGraph.ancestor(m, com.github.javaparser.ast.body.TypeDeclaration.class, ObjectCreationExpr.class).orElse(null);
            if (!(type instanceof com.github.javaparser.ast.body.TypeDeclaration<?> t)) {
                return false;
            }
            ancestors = t.resolve().getAllAncestors();
        } catch (RuntimeException | StackOverflowError e) {
            return false;
        }
        for (var a : ancestors) {
            var decl = a.getTypeDeclaration().orElse(null);
            if (decl == null || !sources.isCore(decl.getQualifiedName()) || decl.getQualifiedName().startsWith(CallGraph.TRIGGERS)) {
                continue;
            }
            try {
                for (var u : decl.getDeclaredMethods()) {
                    if (!u.isStatic() && u.getSignature().equals(signature)) {
                        return true;
                    }
                }
            } catch (RuntimeException | StackOverflowError e) {
                // An ancestor whose methods do not resolve cannot be matched.
            }
        }
        return false;
    }

    private static boolean declares(CallableDeclaration<?> d, String name) {
        for (Parameter p : d.getParameters()) {
            if (p.getNameAsString().equals(name)) {
                return true;
            }
        }
        return d.findAll(VariableDeclarator.class).stream().anyMatch(v -> v.getNameAsString().equals(name));
    }

    /** A callable the content API declares: anything of the core outside the plugin tree. */
    private static boolean isCoreHelper(String key) {
        return key.startsWith("com.openrsc.server.plugins.Functions.") || key.startsWith("com.openrsc.server.plugins.RuneScript.");
    }

    private static boolean isStaticHelperScope(MethodCallExpr call) {
        Expression scope = call.getScope().orElse(null);
        return scope instanceof NameExpr n && (n.getNameAsString().equals("Functions") || n.getNameAsString().equals("RuneScript"));
    }

    private static boolean looksLikeHelper(MethodCallExpr call) {
        return call.getScope().isEmpty();
    }

    private static String where(Node n) {
        return ":" + n.getBegin().map(p -> p.line).orElse(0);
    }
}
