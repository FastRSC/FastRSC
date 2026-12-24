package fastrsc.tools.content;

import com.github.javaparser.ast.Node;
import com.github.javaparser.ast.expr.Expression;
import com.github.javaparser.ast.expr.LambdaExpr;
import com.github.javaparser.ast.expr.MethodCallExpr;
import com.github.javaparser.ast.expr.NameExpr;
import com.github.javaparser.ast.expr.ObjectCreationExpr;
import com.github.javaparser.resolution.MethodUsage;
import com.github.javaparser.resolution.TypeSolver;
import com.github.javaparser.resolution.declarations.ResolvedMethodDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedMethodLikeDeclaration;
import com.github.javaparser.resolution.declarations.ResolvedReferenceTypeDeclaration;
import com.github.javaparser.resolution.types.ResolvedReferenceType;
import com.github.javaparser.resolution.types.ResolvedType;
import java.util.ArrayList;
import java.util.IdentityHashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;

/**
 * What the symbol solver leaves unresolved around lambdas, resolved by the rules Java itself uses where they are
 * unambiguous: a lambda's parameter has the type its functional interface gives it, taken from the parameter of the
 * method the lambda is handed to; a call on such a parameter, or of a class's method the solver could not choose for
 * its lambda arguments, is the one method of that name and arity. Where two fit, nothing is resolved.
 */
final class RustSolve {

    private RustSolve() {}

    /** The solver's types, for a call whose scope is a class's qualified name. */
    static TypeSolver types;

    private static final Map<Node, Optional<ResolvedMethodDeclaration>> METHODS = new IdentityHashMap<>();
    private static final Map<Node, Optional<ResolvedType>> TYPES = new IdentityHashMap<>();

    static ResolvedMethodDeclaration method(MethodCallExpr call) {
        Optional<ResolvedMethodDeclaration> known = METHODS.get(call);
        if (known == null) {
            ResolvedMethodDeclaration d;
            try {
                d = shadowed(call, call.resolve());
            } catch (RuntimeException | StackOverflowError x) {
                METHODS.put(call, Optional.empty());
                try {
                    d = fallback(call);
                } catch (RuntimeException | StackOverflowError y) {
                    d = null;
                }
            }
            known = Optional.ofNullable(d);
            METHODS.put(call, known);
        }
        return known.orElse(null);
    }

    /**
     * JLS 6.4.1: a single-static-import of a method's name shadows every static-import-on-demand of it; the solver
     * picks among both. An unqualified call the solver gave to an on-demand import's class, where a single-static
     * import of the same name names another, is that one's, resolved as if qualified with its class.
     */
    private static ResolvedMethodDeclaration shadowed(MethodCallExpr call, ResolvedMethodDeclaration d) {
        if (call.getScope().isPresent() || !d.isStatic()) {
            return d;
        }
        var unit = call.findCompilationUnit().orElse(null);
        if (unit == null) {
            return d;
        }
        String owner = d.declaringType().getQualifiedName();
        String name = call.getNameAsString();
        boolean onDemand = false;
        String single = null;
        for (var i : unit.getImports()) {
            if (!i.isStatic()) {
                continue;
            }
            if (i.isAsterisk()) {
                onDemand |= i.getNameAsString().equals(owner);
            } else if (i.getName().getIdentifier().equals(name)) {
                single = i.getName().getQualifier().map(Object::toString).orElse(null);
            }
        }
        if (!onDemand || single == null || single.equals(owner)) {
            return d;
        }
        call.setScope(com.github.javaparser.StaticJavaParser.parseExpression(single));
        try {
            return call.resolve();
        } finally {
            call.removeScope();
        }
    }

    static ResolvedType type(Expression e) {
        Optional<ResolvedType> known = TYPES.get(e);
        if (known == null) {
            ResolvedType t;
            try {
                t = e.calculateResolvedType();
            } catch (RuntimeException | StackOverflowError x) {
                TYPES.put(e, Optional.empty());
                try {
                    t = typeFallback(e);
                } catch (RuntimeException | StackOverflowError y) {
                    t = null;
                }
            }
            // A lambda's parameter is of the type its interface constrains it to.
            if (t != null && t.isConstraint()) {
                t = t.asConstraintType().getBound();
            }
            known = Optional.ofNullable(t);
            TYPES.put(e, known);
        }
        return known.orElse(null);
    }

    private static ResolvedType typeFallback(Expression e) {
        if (e instanceof NameExpr n) {
            for (Node p = n.getParentNode().orElse(null); p != null; p = p.getParentNode().orElse(null)) {
                if (p instanceof com.github.javaparser.ast.stmt.ForEachStmt f && f.getVariable().getVariable(0).getNameAsString().equals(n.getNameAsString())) {
                    return declared(f.getVariable().getVariable(0).getType());
                }
                if (p instanceof LambdaExpr l) {
                    for (int i = 0; i < l.getParameters().size(); i++) {
                        if (l.getParameter(i).getNameAsString().equals(n.getNameAsString())) {
                            return l.getParameter(i).getType().isUnknownType() ? lambdaParam(l, i) : l.getParameter(i).getType().resolve();
                        }
                    }
                }
            }
            return null;
        }
        if (e instanceof com.github.javaparser.ast.expr.EnclosedExpr p) {
            return type(p.getInner());
        }
        if (e instanceof com.github.javaparser.ast.expr.CastExpr c) {
            return declared(c.getType());
        }
        if (e instanceof ObjectCreationExpr o) {
            return declared(o.getType());
        }
        if (e instanceof com.github.javaparser.ast.expr.ConditionalExpr c) {
            ResolvedType then = type(c.getThenExpr());
            return then == null || then.isNull() ? type(c.getElseExpr()) : then;
        }
        if (e instanceof com.github.javaparser.ast.expr.BinaryExpr b) {
            // Java's own rules for an operator's type, from its operands'.
            ResolvedType l = type(b.getLeft());
            ResolvedType r = type(b.getRight());
            switch (b.getOperator()) {
                case OR, AND, EQUALS, NOT_EQUALS, LESS, GREATER, LESS_EQUALS, GREATER_EQUALS:
                    return com.github.javaparser.resolution.types.ResolvedPrimitiveType.BOOLEAN;
                case LEFT_SHIFT, SIGNED_RIGHT_SHIFT, UNSIGNED_RIGHT_SHIFT:
                    return l == null ? null : promoted(l, l);
                default:
                    break;
            }
            boolean string = (l != null && l.isReferenceType() && l.asReferenceType().getQualifiedName().equals("java.lang.String"))
                    || (r != null && r.isReferenceType() && r.asReferenceType().getQualifiedName().equals("java.lang.String"));
            if (b.getOperator() == com.github.javaparser.ast.expr.BinaryExpr.Operator.PLUS && string) {
                return l != null && l.isReferenceType() && l.asReferenceType().getQualifiedName().equals("java.lang.String") ? l : r;
            }
            return l == null || r == null ? null : promoted(l, r);
        }
        if (e instanceof MethodCallExpr c && c.getScope().isPresent()) {
            ResolvedMethodDeclaration d = method(c);
            ResolvedType on = type(c.getScope().get());
            if (d == null) {
                return null;
            }
            return on != null && on.isReferenceType() ? on.asReferenceType().useThisTypeParametersOnTheGivenType(d.getReturnType()) : d.getReturnType();
        }
        return null;
    }

    private static ResolvedType promoted(ResolvedType l, ResolvedType r) {
        com.github.javaparser.resolution.types.ResolvedPrimitiveType a = primitive(l);
        com.github.javaparser.resolution.types.ResolvedPrimitiveType b = primitive(r);
        if (a == null || b == null || a.isBoolean() || b.isBoolean()) {
            return null;
        }
        for (var wide : List.of(com.github.javaparser.resolution.types.ResolvedPrimitiveType.DOUBLE, com.github.javaparser.resolution.types.ResolvedPrimitiveType.FLOAT,
                com.github.javaparser.resolution.types.ResolvedPrimitiveType.LONG)) {
            if (a == wide || b == wide) {
                return wide;
            }
        }
        return com.github.javaparser.resolution.types.ResolvedPrimitiveType.INT;
    }

    private static com.github.javaparser.resolution.types.ResolvedPrimitiveType primitive(ResolvedType t) {
        if (t.isPrimitive()) {
            return t.asPrimitive();
        }
        if (t.isReferenceType() && t.asReferenceType().isUnboxable()) {
            return t.asReferenceType().toUnboxedType().orElse(null);
        }
        return null;
    }

    /** The constructor a creation calls: the solver's, or the class's one constructor of that arity. */
    static com.github.javaparser.resolution.declarations.ResolvedConstructorDeclaration constructor(ObjectCreationExpr o) {
        try {
            return o.resolve();
        } catch (RuntimeException | StackOverflowError x) {
            try {
                ResolvedType t = declared(o.getType());
                com.github.javaparser.resolution.declarations.ResolvedConstructorDeclaration found = null;
                for (var k : t.asReferenceType().getTypeDeclaration().orElseThrow().getConstructors()) {
                    if (k.getNumberOfParams() == o.getArguments().size()) {
                        if (found != null) {
                            return null;
                        }
                        found = k;
                    }
                }
                return found;
            } catch (RuntimeException | StackOverflowError y) {
                return null;
            }
        }
    }

    /**
     * A declared type, where the solver cannot name it: a nested type named through a subclass of its owner
     * ({@code HashMap.Entry}, which is {@code Map.Entry}).
     */
    static ResolvedType declared(com.github.javaparser.ast.type.Type t) {
        try {
            return t.resolve();
        } catch (RuntimeException | StackOverflowError x) {
            if (!(t instanceof com.github.javaparser.ast.type.ClassOrInterfaceType c) || c.getScope().isEmpty()) {
                return null;
            }
            try {
                ResolvedType outer = c.getScope().get().removeTypeArguments().resolve();
                List<ResolvedReferenceType> owners = new ArrayList<>(outer.asReferenceType().getAllAncestors());
                for (ResolvedReferenceType owner : owners) {
                    for (ResolvedReferenceTypeDeclaration inner : owner.getTypeDeclaration().orElseThrow().internalTypes()) {
                        if (inner.getName().equals(c.getNameAsString())) {
                            List<ResolvedType> args = new ArrayList<>();
                            for (com.github.javaparser.ast.type.Type a : c.getTypeArguments().orElse(new com.github.javaparser.ast.NodeList<>())) {
                                args.add(a.resolve());
                            }
                            return new com.github.javaparser.resolution.model.typesystem.ReferenceTypeImpl(inner, args);
                        }
                    }
                }
            } catch (RuntimeException | StackOverflowError y) {
                return null;
            }
            return null;
        }
    }

    /** The type of a lambda's parameter, or of what it returns for {@code i < 0}; null where it is not known. */
    static ResolvedType lambdaParam(LambdaExpr l, int i) {
        ResolvedType t = type(l);
        if (t == null || !t.isReferenceType()) {
            t = null;
            Node up = l.getParentNode().orElse(null);
            ResolvedMethodLikeDeclaration d = up instanceof MethodCallExpr c ? method(c) : null;
            if (d == null && up instanceof ObjectCreationExpr o) {
                try {
                    d = o.resolve();
                } catch (RuntimeException | StackOverflowError x) {
                    d = null;
                }
            }
            List<Expression> args = up instanceof MethodCallExpr c ? c.getArguments() : up instanceof ObjectCreationExpr o ? o.getArguments() : List.of();
            for (int a = 0; d != null && a < args.size() && a < d.getNumberOfParams(); a++) {
                if (args.get(a) == l) {
                    t = d.getParam(a).getType();
                    if (up instanceof MethodCallExpr c && c.getScope().isPresent()) {
                        ResolvedType on = type(c.getScope().get());
                        if (on != null && on.isReferenceType()) {
                            t = on.asReferenceType().useThisTypeParametersOnTheGivenType(t);
                        }
                    }
                }
            }
        }
        if (t == null || !t.isReferenceType()) {
            return null;
        }
        ResolvedReferenceType ref = t.asReferenceType();
        for (MethodUsage u : ref.getTypeDeclaration().orElseThrow().getAllMethods()) {
            ResolvedMethodDeclaration md = u.getDeclaration();
            if (md.isAbstract() && md.getNumberOfParams() == l.getParameters().size() && !md.declaringType().getQualifiedName().equals("java.lang.Object")) {
                ResolvedType got = ref.useThisTypeParametersOnTheGivenType(i < 0 ? md.getReturnType() : md.getParam(i).getType());
                if (got.isWildcard() && got.asWildcard().isBounded()) {
                    got = got.asWildcard().getBoundedType();
                }
                return got;
            }
        }
        return null;
    }

    private static ResolvedMethodDeclaration fallback(MethodCallExpr call) {
        Expression scope = call.getScope().orElse(null);
        if (scope == null) {
            return null;
        }
        ResolvedReferenceTypeDeclaration decl = null;
        boolean onClass = false;
        ResolvedType st = type(scope);
        if (st != null && st.isReferenceType()) {
            decl = st.asReferenceType().getTypeDeclaration().orElse(null);
        } else if (st == null && types != null && scope.toString().matches("[a-z][a-z0-9_]*(\\.[a-z][a-z0-9_]*)*(\\.[A-Z]\\w*)+")) {
            var solved = types.tryToSolveType(scope.toString());
            if (solved.isSolved()) {
                decl = solved.getCorrespondingDeclaration();
                onClass = true;
            }
        }
        if (decl == null) {
            return null;
        }
        Map<String, ResolvedMethodDeclaration> fit = new LinkedHashMap<>();
        List<ResolvedMethodDeclaration> all = new ArrayList<>();
        for (MethodUsage u : decl.getAllMethods()) {
            all.add(u.getDeclaration());
        }
        int n = call.getArguments().size();
        for (ResolvedMethodDeclaration d : all) {
            boolean arity = d.getNumberOfParams() == n || (d.hasVariadicParameter() && n >= d.getNumberOfParams() - 1);
            if (d.getName().equals(call.getNameAsString()) && arity && (!onClass || d.isStatic())) {
                fit.putIfAbsent(d.getQualifiedSignature(), d);
            }
        }
        // An override and what it overrides are one method: the most derived declaration is listed first.
        if (fit.size() > 1) {
            Map<String, ResolvedMethodDeclaration> bySignature = new LinkedHashMap<>();
            for (ResolvedMethodDeclaration d : fit.values()) {
                bySignature.putIfAbsent(d.getSignature(), d);
            }
            fit = bySignature;
        }
        return fit.size() == 1 ? fit.values().iterator().next() : null;
    }
}
