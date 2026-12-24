package fastrsc.tools.content;

import com.github.javaparser.JavaParser;
import com.github.javaparser.ParseResult;
import com.github.javaparser.ParserConfiguration;
import com.github.javaparser.ast.CompilationUnit;
import com.github.javaparser.ast.body.TypeDeclaration;
import com.github.javaparser.resolution.TypeSolver;
import com.github.javaparser.resolution.declarations.ResolvedReferenceTypeDeclaration;
import com.github.javaparser.resolution.model.SymbolReference;
import com.github.javaparser.symbolsolver.JavaSymbolSolver;
import com.github.javaparser.symbolsolver.javaparsermodel.JavaParserFacade;
import com.github.javaparser.symbolsolver.resolution.typesolvers.CombinedTypeSolver;
import com.github.javaparser.symbolsolver.resolution.typesolvers.JarTypeSolver;
import com.github.javaparser.symbolsolver.resolution.typesolvers.JavaParserTypeSolver;
import com.github.javaparser.symbolsolver.resolution.typesolvers.ReflectionTypeSolver;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Stream;

/**
 * The reference server's sources, parsed with symbols resolved: the core ({@code server/src}), the
 * plugin tree ({@code server/plugins}) and the jars of {@code server/lib}. Upstream compiles both
 * trees as Java 8 ({@code build.xml}), so they parse at that level.
 */
final class Sources {

    final Path server;
    final Path core;
    final Path plugins;
    /** The analysis parse: symbols resolved, no token lists kept. */
    final ParserConfiguration config;
    /** A parse to rewrite and print as it was: its tokens kept, for the lexical-preserving printer. */
    final ParserConfiguration lexical;
    /** The symbol solver's types: the JDK, both trees and the libraries. */
    final CombinedTypeSolver types;
    /** Every plugin file, by its path relative to {@link #plugins}, in path order. */
    final Map<String, CompilationUnit> pluginUnits = new LinkedHashMap<>();
    /** Every core file, by its path relative to {@link #core}, in path order. */
    final Map<String, CompilationUnit> coreUnits = new LinkedHashMap<>();
    /** The qualified name of every type the plugin tree declares, nested types included. */
    final Set<String> pluginTypes = new HashSet<>();

    /** The roots {@link #load} parses as core: {@link #core}, and for fastrsc's own tree the generated API beside it. */
    final List<Path> coreRoots;

    Sources(Path server) throws IOException {
        this(server, List.of(server.resolve("src")), server.resolve("plugins"), List.of(), jarsOf(server.resolve("lib")),
                ParserConfiguration.LanguageLevel.JAVA_8);
    }

    /**
     * fastrsc's own content: the plugins of {@code content}, with {@code content-api}'s two roots as the core and the
     * engine's modules resolved but not parsed up front. The translator to Rust reads this tree.
     *
     * @param jars the libraries the content API names in its signatures
     */
    static Sources ofFastrsc(Path checkout, List<Path> jars) throws IOException {
        return new Sources(checkout,
                List.of(checkout.resolve("content-api/src/main/java"), checkout.resolve("content-api/src/generated/java")),
                checkout.resolve("content/src/main/java"),
                List.of(checkout.resolve("server/src/main/java"), checkout.resolve("world/src/main/java"),
                        checkout.resolve("net/src/main/java"), checkout.resolve("prelogin/src/main/java")),
                jars, ParserConfiguration.LanguageLevel.RAW);
    }

    /**
     * {@code level} set on {@code c}. The parser's newest level refuses the unnamed variable ({@code var _}) fastrsc's
     * own tree uses, so that tree parses raw, with no validation, and with the one post-processing step its sources
     * need: {@code var} as a type of its own.
     */
    private static ParserConfiguration configured(ParserConfiguration c, ParserConfiguration.LanguageLevel level) {
        c.setLanguageLevel(level);
        if (level == ParserConfiguration.LanguageLevel.RAW) {
            com.github.javaparser.ast.validator.postprocessors.Java10PostProcessor var =
                    new com.github.javaparser.ast.validator.postprocessors.Java10PostProcessor();
            c.getProcessors().add(() -> new com.github.javaparser.Processor() {
                @Override
                public void postProcess(ParseResult<? extends com.github.javaparser.ast.Node> result, ParserConfiguration configuration) {
                    var.postProcess(result, configuration);
                }
            });
        }
        return c;
    }

    private static List<Path> jarsOf(Path lib) throws IOException {
        try (Stream<Path> jars = Files.list(lib)) {
            return jars.filter(p -> p.toString().endsWith(".jar")).sorted().toList();
        }
    }

    private Sources(Path server, List<Path> coreRoots, Path plugins, List<Path> resolvedOnly, List<Path> jars,
            ParserConfiguration.LanguageLevel level) throws IOException {
        this.server = server;
        this.coreRoots = coreRoots;
        this.core = coreRoots.get(0);
        this.plugins = plugins;
        CombinedTypeSolver types = new CombinedTypeSolver();
        this.types = types;
        types.add(new ReflectionTypeSolver(true));
        types.add(parsed);
        ParserConfiguration parse = configured(new ParserConfiguration(), level);
        for (Path root : coreRoots) {
            types.add(new JavaParserTypeSolver(root, parse));
        }
        types.add(new JavaParserTypeSolver(plugins, parse));
        for (Path root : resolvedOnly) {
            if (Files.isDirectory(root)) {
                types.add(new JavaParserTypeSolver(root, parse));
            }
        }
        for (Path jar : jars) {
            types.add(new JarTypeSolver(jar));
        }
        JavaSymbolSolver solver = new JavaSymbolSolver(types);
        // The type solvers' own parses resolve too: a declaration reached through toAst() is one of them.
        parse.setSymbolResolver(solver);
        // The translation to Rust keeps comments, which a parse without tokens drops.
        this.config = configured(new ParserConfiguration(), level)
                .setStoreTokens(level == ParserConfiguration.LanguageLevel.RAW)
                .setSymbolResolver(solver);
        this.lexical = configured(new ParserConfiguration(), level)
                .setSymbolResolver(solver);
    }

    /**
     * Parses the plugin tree, and the core too when {@code withCore}. A type these files declare
     * resolves to its declaration here ({@link Parsed}), so a file is held once, not again by the
     * directory solvers, which then serve only what was not parsed.
     */
    Sources load(boolean withCore) throws IOException {
        JavaParser parser = new JavaParser(config);
        for (Path p : javaFiles(plugins)) {
            CompilationUnit cu = parse(parser, p);
            pluginUnits.put(plugins.relativize(p).toString(), cu);
            for (TypeDeclaration<?> t : cu.findAll(TypeDeclaration.class)) {
                t.getFullyQualifiedName().ifPresent(pluginTypes::add);
            }
            parsed.add(cu);
        }
        if (withCore) {
            for (Path root : coreRoots) {
                for (Path p : javaFiles(root)) {
                    CompilationUnit cu = parse(parser, p);
                    coreUnits.put(root.relativize(p).toString(), cu);
                    parsed.add(cu);
                }
            }
        }
        return this;
    }

    private final Parsed parsed = new Parsed();

    /** The types of the files {@link #load} parsed, by qualified name: their declarations in those parses. */
    private static final class Parsed implements TypeSolver {
        private final Map<String, TypeDeclaration<?>> byName = new HashMap<>();
        private final Map<String, SymbolReference<ResolvedReferenceTypeDeclaration>> solved = new HashMap<>();
        private TypeSolver parent;

        void add(CompilationUnit cu) {
            for (TypeDeclaration<?> t : cu.findAll(TypeDeclaration.class)) {
                t.getFullyQualifiedName().ifPresent(n -> byName.putIfAbsent(n, t));
            }
        }

        @Override
        public TypeSolver getParent() {
            return parent;
        }

        @Override
        public void setParent(TypeSolver parent) {
            this.parent = parent;
        }

        @Override
        public SymbolReference<ResolvedReferenceTypeDeclaration> tryToSolveType(String name) {
            SymbolReference<ResolvedReferenceTypeDeclaration> s = solved.get(name);
            if (s != null) {
                return s;
            }
            TypeDeclaration<?> t = byName.get(name);
            if (t == null) {
                return SymbolReference.unsolved();
            }
            s = SymbolReference.solved(JavaParserFacade.get(this).getTypeDeclaration(t));
            solved.put(name, s);
            return s;
        }
    }

    CompilationUnit parse(JavaParser parser, Path p) {
        try {
            ParseResult<CompilationUnit> r = parser.parse(p);
            if (!r.isSuccessful() || r.getResult().isEmpty()) {
                throw new IllegalStateException(p + ": " + r.getProblems());
            }
            return r.getResult().get();
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    static List<Path> javaFiles(Path root) throws IOException {
        try (Stream<Path> walk = Files.walk(root)) {
            return new ArrayList<>(walk.filter(p -> p.toString().endsWith(".java")).sorted().toList());
        }
    }

    /** The plugin tree's packages; the plugin API itself ({@code com.openrsc.server.plugins}) is core. */
    static final List<String> PLUGIN_PACKAGES = List.of(
            "com.openrsc.server.plugins.authentic.", "com.openrsc.server.plugins.custom.",
            "com.openrsc.server.plugins.retro.", "com.openrsc.server.plugins.shared.");

    static boolean inPluginTree(String qualifiedType) {
        for (String p : PLUGIN_PACKAGES) {
            if (qualifiedType.startsWith(p)) {
                return true;
            }
        }
        return false;
    }

    /** True for a type the core declares: under {@code com.openrsc.server} and not in the plugin tree. */
    boolean isCore(String qualifiedType) {
        return qualifiedType.startsWith("com.openrsc.server.") && !inPluginTree(qualifiedType)
                && !pluginTypes.contains(qualifiedType);
    }
}
