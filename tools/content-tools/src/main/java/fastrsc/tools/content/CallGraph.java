package fastrsc.tools.content;

import com.github.javaparser.ast.CompilationUnit;
import com.github.javaparser.ast.Node;
import com.github.javaparser.ast.body.CallableDeclaration;
import com.github.javaparser.ast.body.ClassOrInterfaceDeclaration;
import com.github.javaparser.ast.body.ConstructorDeclaration;
import com.github.javaparser.ast.body.MethodDeclaration;
import com.github.javaparser.ast.expr.Expression;
import com.github.javaparser.ast.expr.MethodCallExpr;
import com.github.javaparser.ast.expr.ObjectCreationExpr;
import com.github.javaparser.resolution.declarations.ResolvedMethodDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedMethodLikeDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedReferenceTypeDeclaration;
import com.github.javaparser.resolution.types.ResolvedReferenceType;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Deque;
import java.util.HashMap;
import java.util.HashSet;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;

/**
 * Calls between the reference's methods, core and plugins alike, and three properties carried up the
 * callers:
 * <ul>
 *   <li><b>waits</b>: reaches {@code PluginTask.pause}, the one place a plugin thread gives the tick
 *       back ({@code PluginTask.java:89-100});</li>
 *   <li><b>context</b>: reaches {@code PluginTask.getContextPluginTask}, the plugin thread's ambient
 *       task (its script context: owner, interacting entity, batch);</li>
 *   <li><b>draws</b>: reaches a {@code DataConversions} draw without entering a stream scope of its own
 *       first, so it draws from the dispatch context's stream ({@code plugin:<class>} in a plugin). A
 *       method that enters a scope ({@code Rng.scope}, {@code Rng.enter}, or a helper that does) stops
 *       the climb, whatever else it draws.</li>
 * </ul>
 * A call inside a lambda belongs to the method around it (the lambdas plugins pass run at once:
 * {@code forEach}, {@code Optional.ifPresent}); a method of an anonymous or local class is a node of its
 * own, since those are events and listeners that run later. A call to a method also reaches every
 * override the sources declare (class hierarchy analysis), so it over-approximates.
 */
final class CallGraph {

    static final String PAUSE = "com.openrsc.server.event.rsc.PluginTask.pause(int)";
    static final String CONTEXT = "com.openrsc.server.event.rsc.PluginTask.getContextPluginTask()";
    private static final String DRAW_PREFIX = "com.openrsc.server.util.rsc.DataConversions.";
    private static final Set<String> DRAWS = Set.of(
            DRAW_PREFIX + "random(int)", DRAW_PREFIX + "random(int, int)", DRAW_PREFIX + "random(double, double)",
            DRAW_PREFIX + "getRandom()", DRAW_PREFIX + "randomDouble()", "java.lang.Math.random()");
    private static final String RNG = "com.openrsc.server.util.rng.Rng.";

    private final Sources sources;
    /** Resolved callee of each call expression seen, or null where resolution failed. */
    final Map<Expression, String> resolved = new IdentityHashMap<>();
    final Map<String, Set<String>> callees = new HashMap<>();
    final Map<String, Set<String>> callers = new HashMap<>();
    /** Each declared callable, by key, with its declaration. */
    final Map<String, CallableDeclaration<?>> declared = new HashMap<>();
    final Set<String> waits = new HashSet<>();
    final Set<String> context = new HashSet<>();
    final Set<String> draws = new HashSet<>();
    final Set<String> scoped = new HashSet<>();
    int resolvedCalls;
    int unresolvedCalls;

    /** The one suspension primitive the waits climb from. */
    private final String pause;

    CallGraph(Sources sources) {
        this(sources, PAUSE);
    }

    /** A graph whose waits start at {@code pause}: fastrsc's own tree waits in {@link #SCRIPT_PAUSE}. */
    CallGraph(Sources sources, String pause) {
        this.sources = sources;
        this.pause = pause;
    }

    /** fastrsc's suspension primitive, the port of {@link #PAUSE}. */
    static final String SCRIPT_PAUSE = "fastrsc.content.runtime.Script.pause(int)";

    CallGraph build() {
        List<CompilationUnit> units = new ArrayList<>(sources.coreUnits.values());
        units.addAll(sources.pluginUnits.values());
        for (CompilationUnit cu : units) {
            for (CallableDeclaration<?> d : cu.findAll(CallableDeclaration.class)) {
                String key = key(d);
                if (key != null) {
                    declared.put(key, d);
                    callees.computeIfAbsent(key, k -> new HashSet<>());
                }
            }
            for (MethodCallExpr call : cu.findAll(MethodCallExpr.class)) {
                edge(call, resolve(call));
            }
            for (ObjectCreationExpr call : cu.findAll(ObjectCreationExpr.class)) {
                edge(call, resolve(call));
            }
        }
        for (CompilationUnit cu : units) {
            for (ClassOrInterfaceDeclaration c : cu.findAll(ClassOrInterfaceDeclaration.class)) {
                overrides(c);
            }
        }
        for (Map.Entry<String, Set<String>> e : callees.entrySet()) {
            for (String callee : e.getValue()) {
                if (DRAWS.contains(callee)) {
                    draws.add(e.getKey());
                }
                if (callee.startsWith(RNG + "scope(") || callee.startsWith(RNG + "enter(")) {
                    scoped.add(e.getKey());
                }
            }
        }
        // A method that enters its scope through a helper (SkillCapes.scope, EnchantedCrowns.scope) is
        // scoped too: one level, the shape those helpers have.
        Set<String> factories = new HashSet<>(scoped);
        for (Map.Entry<String, Set<String>> e : callees.entrySet()) {
            for (String callee : e.getValue()) {
                if (factories.contains(callee)) {
                    scoped.add(e.getKey());
                }
            }
        }
        propagate(Set.of(pause), waits, Set.of());
        propagate(Set.of(CONTEXT), context, Set.of());
        Set<String> drawSeeds = new HashSet<>(draws);
        draws.clear();
        propagate(drawSeeds, draws, scoped);
        return this;
    }

    /** The callable a call expression resolves to, or null. */
    String resolve(Expression call) {
        if (resolved.containsKey(call)) {
            return resolved.get(call);
        }
        String key = resolveOnce(call);
        if (key == null && RustSolve.types != null && call instanceof MethodCallExpr mc && RustSolve.method(mc) != null) {
            key = RustSolve.method(mc).getQualifiedSignature();
        }
        if (key == null && RustSolve.types != null && call instanceof ObjectCreationExpr o && RustSolve.constructor(o) != null) {
            key = RustSolve.constructor(o).getQualifiedSignature();
        }
        if (key != null) {
            resolvedCalls++;
        } else {
            unresolvedCalls++;
        }
        resolved.put(call, key);
        return key;
    }

    /** The callable a call expression resolves to, or null, remembered nowhere. */
    static String resolveOnce(Expression call) {
        try {
            ResolvedMethodLikeDeclaration m = call instanceof MethodCallExpr mc ? mc.resolve()
                    : ((ObjectCreationExpr) call).resolve();
            return m.getQualifiedSignature();
        } catch (RuntimeException | StackOverflowError e) {
            return null;
        }
    }

    private void edge(Expression call, String callee) {
        if (callee == null) {
            return;
        }
        Optional<CallableDeclaration<?>> around = enclosing(call);
        if (around.isEmpty()) {
            return;
        }
        String caller = key(around.get());
        if (caller == null) {
            return;
        }
        callees.computeIfAbsent(caller, k -> new HashSet<>()).add(callee);
        callers.computeIfAbsent(callee, k -> new HashSet<>()).add(caller);
    }

    /** Links each method a class's ancestors declare to the class's override of it. */
    private void overrides(ClassOrInterfaceDeclaration c) {
        List<ResolvedReferenceType> ancestors;
        try {
            ancestors = c.resolve().getAllAncestors();
        } catch (RuntimeException | StackOverflowError e) {
            return;
        }
        for (MethodDeclaration m : c.getMethods()) {
            String own = key(m);
            if (own == null) {
                continue;
            }
            String signature = own.substring(own.lastIndexOf('.', own.indexOf('(')) + 1);
            for (ResolvedReferenceType a : ancestors) {
                Optional<ResolvedReferenceTypeDeclaration> decl = a.getTypeDeclaration();
                if (decl.isEmpty()) {
                    continue;
                }
                Set<ResolvedMethodDeclaration> methods;
                try {
                    methods = decl.get().getDeclaredMethods();
                } catch (RuntimeException | StackOverflowError e) {
                    continue;
                }
                for (ResolvedMethodDeclaration u : methods) {
                    try {
                        if (u.getSignature().equals(signature)) {
                            String base = u.getQualifiedSignature();
                            callees.computeIfAbsent(base, k -> new HashSet<>()).add(own);
                            callers.computeIfAbsent(own, k -> new HashSet<>()).add(base);
                        }
                    } catch (RuntimeException e) {
                        // An ancestor's method whose parameter types do not resolve cannot match.
                    }
                }
            }
        }
    }

    private void propagate(Collection<String> seeds, Set<String> marked, Set<String> barriers) {
        Deque<String> todo = new ArrayDeque<>(seeds);
        marked.addAll(seeds);
        while (!todo.isEmpty()) {
            String m = todo.removeFirst();
            for (String caller : callers.getOrDefault(m, Set.of())) {
                if (!barriers.contains(caller) && marked.add(caller)) {
                    todo.addLast(caller);
                }
            }
        }
    }

    /** A declared callable's key, the resolved qualified signature, or null when it does not resolve. */
    static String key(CallableDeclaration<?> d) {
        Map<CallableDeclaration<?>, String> cache = KEYS.get();
        if (cache.containsKey(d)) {
            return cache.get(d);
        }
        String k = keyOnce(d);
        cache.put(d, k);
        return k;
    }

    /** {@link #key}, remembered nowhere: for a parse that is let go. */
    static String keyOnce(CallableDeclaration<?> d) {
        try {
            return d instanceof MethodDeclaration m ? m.resolve().getQualifiedSignature()
                    : ((ConstructorDeclaration) d).resolve().getQualifiedSignature();
        } catch (RuntimeException | StackOverflowError e) {
            return null;
        }
    }

    private static final ThreadLocal<Map<CallableDeclaration<?>, String>> KEYS =
            ThreadLocal.withInitial(IdentityHashMap::new);

    /** The method or constructor a node sits in, lambdas looked through. */
    static Optional<CallableDeclaration<?>> enclosing(Node n) {
        for (Node p = n.getParentNode().orElse(null); p != null; p = p.getParentNode().orElse(null)) {
            if (p instanceof CallableDeclaration<?> c) {
                return Optional.of(c);
            }
        }
        return Optional.empty();
    }

    static final String TRIGGERS = "com.openrsc.server.plugins.triggers.";

    /**
     * True when {@code m} is {@code <prefix><Verb>} in a named class that implements {@code <Verb>Trigger}.
     * A helper that only shares the prefix, such as {@code LegendsQuestGameObjects.blockDescendBeamPostQuest},
     * is not one.
     */
    static boolean isTriggerMethod(MethodDeclaration m, String prefix) {
        String name = m.getNameAsString();
        if (!name.startsWith(prefix) || m.getParameters().isEmpty()) {
            return false;
        }
        Optional<Node> type = ancestor(m, ClassOrInterfaceDeclaration.class, ObjectCreationExpr.class);
        if (type.isEmpty() || !(type.get() instanceof ClassOrInterfaceDeclaration c)) {
            return false;
        }
        String trigger = TRIGGERS + name.substring(prefix.length()) + "Trigger";
        try {
            for (ResolvedReferenceType a : c.resolve().getAllAncestors()) {
                if (a.getQualifiedName().equals(trigger)) {
                    return true;
                }
            }
        } catch (RuntimeException | StackOverflowError e) {
            return false;
        }
        return false;
    }

    /** The nearest ancestor of a node that is one of {@code types}. */
    @SafeVarargs
    static Optional<Node> ancestor(Node n, Class<? extends Node>... types) {
        for (Node p = n.getParentNode().orElse(null); p != null; p = p.getParentNode().orElse(null)) {
            for (Class<? extends Node> t : types) {
                if (t.isInstance(p)) {
                    return Optional.of(p);
                }
            }
        }
        return Optional.empty();
    }
}
