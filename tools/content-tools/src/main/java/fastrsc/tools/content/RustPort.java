package fastrsc.tools.content;

import com.github.javaparser.ast.CompilationUnit;
import com.github.javaparser.ast.body.ClassOrInterfaceDeclaration;
import com.github.javaparser.ast.body.TypeDeclaration;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Translates fastrsc's content to Rust: every plugin file to a module of {@code rust/content}, the core files the
 * codemod took whole and the content-support classes to modules of {@code rust/content-api}, and a signature in
 * {@code rust/content-api} for every other member they use. A build-time tool, to be deleted with the Java content.
 *
 * <p>Arguments: the checkout; the library jars, comma separated; the report file; the compiled content and content
 * API (class directories or jars, comma separated), which the anonymous classes' binary names are held to.
 */
public final class RustPort {

    private RustPort() {}

    private static final Pattern MARKER = Pattern.compile("a deliberate\\s+deviation \\(design §2, ([^)]+)\\)");

    public static void main(String[] args) throws IOException {
        Path checkout = Path.of(args[0]);
        List<Path> jars = new ArrayList<>();
        for (String j : args[1].split(",")) {
            if (!j.isBlank()) {
                jars.add(Path.of(j));
            }
        }
        Path report = Path.of(args[2]);
        // What is written by hand, and why: rust/content/hand-ported.tsv (member, forward or omit, the reason).
        Map<String, String[]> hand = new TreeMap<>();
        for (String line : Files.readAllLines(checkout.resolve("rust/content/hand-ported.tsv"))) {
            if (!line.isBlank() && !line.startsWith("#")) {
                String[] f = line.split("\t", 3);
                hand.put(f[0], new String[] {f[1], f[2]});
            }
        }
        RustEmit.hand = hand;
        Sources src = Sources.ofFastrsc(checkout, jars).load(true);
        RustSolve.types = src.types;
        CallGraph graph = new CallGraph(src, CallGraph.SCRIPT_PAUSE).build();
        RustModel model = new RustModel(src, graph).build();
        List<CompilationUnit> named = new ArrayList<>(model.pluginUnits.values());
        named.addAll(model.coreTranslated.values());
        model.binaryNames = new RustBinaryNames(named);
        List<Path> compiled = new ArrayList<>();
        for (String c : args[3].split(",")) {
            compiled.add(Path.of(c));
        }
        model.binaryNames.verify(compiled);
        RustTypes types = new RustTypes(model);
        RustFacade.built = RustFacade.scanBuilt(checkout.resolve("rust/content-api/src/eng"));
        RustFacade facade = new RustFacade(model, types);
        List<CompilationUnit> units = new java.util.ArrayList<>(model.pluginUnits.values());
        units.addAll(model.coreTranslated.values());
        for (CompilationUnit cu : units) {
            for (com.github.javaparser.ast.expr.MethodCallExpr call : cu.findAll(com.github.javaparser.ast.expr.MethodCallExpr.class)) {
                try {
                    var d = RustSolve.method(call);
                    if (d != null) {
                        facade.calls.merge(d.getQualifiedSignature(), 1, Integer::sum);
                    }
                } catch (RuntimeException | StackOverflowError e) {
                    // A call that does not resolve counts for no overload.
                }
            }
            for (com.github.javaparser.ast.expr.ObjectCreationExpr call : cu.findAll(com.github.javaparser.ast.expr.ObjectCreationExpr.class)) {
                try {
                    var d = RustSolve.constructor(call);
                    if (d != null) {
                        facade.calls.merge(d.getQualifiedSignature(), 1, Integer::sum);
                    }
                } catch (RuntimeException | StackOverflowError e) {
                    // As above.
                }
            }
        }
        Map<String, Integer> met = new TreeMap<>();
        Map<String, List<String>> unsupported = new TreeMap<>();
        StringBuilder markers = new StringBuilder();
        int[] markerCounts = new int[2];
        StringBuilder table = new StringBuilder();
        java.util.Set<String> allTriggers = new java.util.TreeSet<>();
        // Once with every file in one crate, to see which file names which; then dealt out to crates, and written.
        Map<String, String> whole = plugins(model, types, facade, src, new TreeMap<>(), new TreeMap<>(), new StringBuilder(), new int[2], new StringBuilder(), new java.util.TreeSet<>());
        Map<String, String> crateOfModule = deal(model, types, whole);
        Map<String, String> pluginFiles = plugins(model, types, facade, src, met, unsupported, markers, markerCounts, table, allTriggers);
        int markerFiles = markerCounts[0];
        int markerCount = markerCounts[1];
        for (Map.Entry<String, CompilationUnit> e : model.coreTranslated.entrySet()) {
            CompilationUnit cu = e.getValue();
            RustEmit emit = new RustEmit(model, types, facade, "api", met);
            String text = emit.unit(cu);
            String qn = cu.getPrimaryType().orElse(cu.getType(0)).getFullyQualifiedName().orElseThrow();
            facade.translated.put(types.module(qn), text);
            if (!emit.unsupported.isEmpty()) {
                unsupported.put("content-api:" + e.getKey(), emit.unsupported);
            }
        }
        // The plugin crates: in each a module per file and a mod.rs per package; and the table of what the registry may make.
        Path content = checkout.resolve("rust/content");
        java.util.Set<String> crates = new java.util.TreeSet<>(crateOfModule.values());
        Map<String, java.util.Set<String>> uses = new TreeMap<>();
        for (String c : crates) {
            Map<String, String> tree = new TreeMap<>();
            Map<String, java.util.Set<String>> kids = new TreeMap<>();
            java.util.Set<String> needs = uses.computeIfAbsent(c, k -> new java.util.TreeSet<>());
            for (Map.Entry<String, String> e : pluginFiles.entrySet()) {
                if (!crateOfModule.get(e.getKey()).equals(c)) {
                    continue;
                }
                String[] parts = e.getKey().split("::");
                tree.put("src/" + String.join("/", parts) + ".rs", e.getValue());
                for (int i = 1; i < parts.length; i++) {
                    kids.computeIfAbsent(String.join("/", java.util.Arrays.copyOfRange(parts, 0, i)), k -> new java.util.TreeSet<>()).add(parts[i]);
                }
                for (String other : crates) {
                    if (!other.equals(c) && e.getValue().contains(RustTypes.crateIdent(other) + "::")) {
                        needs.add(other);
                    }
                }
            }
            for (Map.Entry<String, java.util.Set<String>> e : kids.entrySet()) {
                StringBuilder b = new StringBuilder(WRITTEN);
                for (String k : e.getValue()) {
                    b.append("pub mod ").append(k).append(";\n");
                }
                tree.put("src/" + e.getKey() + "/mod.rs", b.toString());
            }
            boolean byHand = false;
            for (String member : RustEmit.hand.keySet()) {
                String owner = member.substring(0, member.indexOf('#'));
                if (RustTypes.crateOf(owner).equals(c)) {
                    byHand = true;
                    Path file = content.resolve("crates/" + c + "/src/" + types.module(owner).replaceFirst("^plugins::", "hand::").replace("::", "/") + ".rs");
                    if (!Files.exists(file)) {
                        throw new IllegalStateException(member + " is on the hand-port list, and its file's crate is " + c + ": its hand-written module belongs at " + file);
                    }
                }
            }
            StringBuilder deps = new StringBuilder();
            for (String other : needs) {
                deps.append("fastrsc-content-").append(other).append(" = { path = \"../").append(other).append("\" }\n");
            }
            tree.put("Cargo.toml", "# " + WRITTEN.substring(3) + "[package]\nname = \"fastrsc-content-" + c + "\"\n"
                    + "description = \"Content plugins translated from the Java plugins by tools/content-tools (RustPort): " + c + ".\"\n"
                    + "version.workspace = true\nedition.workspace = true\npublish.workspace = true\nlicense.workspace = true\n\n[dependencies]\n"
                    + "fastrsc-content-api = { path = \"../../../content-api\" }\n" + deps + "fastrsc-java = { path = \"../../../java\" }\n");
            tree.put("src/lib.rs", WRITTEN + "\n//! Content plugins, one module per Java plugin file, written by `tools/content-tools` (RustPort) and not edited by\n"
                    + "//! hand: a change is made in the translator, or in the Java until the Java is retired." + (byHand ? " `hand` is what\n//! `rust/content/hand-ported.tsv` lists, written by hand.\n" : "\n")
                    + "\n" + ALLOW + "\n" + (byHand ? "pub mod hand;\n" : "") + "pub mod plugins;\n");
            tree.put("tests/wrap.rs", WRITTEN + "\n" + WRAP);
            Path dir = content.resolve("crates/" + c);
            deleteTree(dir.resolve("src/plugins"));
            RustFacade.writeAll(dir, tree);
        }
        // A crate no file is dealt to any more goes, unless something written by hand is still in it.
        if (Files.isDirectory(content.resolve("crates"))) {
            try (var gone = Files.list(content.resolve("crates"))) {
                for (Path dir : gone.sorted().toList()) {
                    if (!crates.contains(dir.getFileName().toString())) {
                        if (Files.exists(dir.resolve("src/hand"))) {
                            throw new IllegalStateException(dir + " has hand-written modules and no plugin file any more: move them to their files' crates");
                        }
                        deleteTree(dir);
                    }
                }
            }
        }
        StringBuilder all = new StringBuilder();
        for (String c : crates) {
            all.append("fastrsc-content-").append(c).append(" = { path = \"crates/").append(c).append("\" }\n");
        }
        Map<String, String> top = new TreeMap<>();
        top.put("Cargo.toml", "# " + WRITTEN.substring(3) + "[package]\nname = \"fastrsc-content\"\n"
                + "description = \"The content plugins, translated from the Java plugins by tools/content-tools (RustPort): the table of them all.\"\n"
                + "version.workspace = true\nedition.workspace = true\npublish.workspace = true\nlicense.workspace = true\n\n[dependencies]\n"
                + "fastrsc-content-api = { path = \"../content-api\" }\n" + all);
        top.put("src/lib.rs", WRITTEN + "\n//! The content plugins: the crates under `crates/`, dealt out by RustPort so that no file of one names a file of\n"
                + "//! another but through `common`, and the table of every plugin class.\n\npub mod table;\n");
        top.put("src/table.rs", WRITTEN + "\n"
                + "//! Each plugin class the registry may make, by its Java name: the counterpart of the build's `PortedPlugins`.\n\n"
                + "use fastrsc_content_api::prelude::*;\nuse fastrsc_content_api::registry::{Plugin, Triggers};\n\n"
                + "/// The plugin of that class name, made for the world of `cx`; `None` for a name that is no plugin.\n"
                + "pub fn make(cx: &Cx, name: &str) -> Result<Option<Plugin>> {\nOk(Some(match name {\n"
                // A plugin of every trigger leaves no field to default.
                + table.toString().replace("@REST " + allTriggers.size() + "@", "").replaceAll("@REST \\d+@", "..Triggers::default()\n") + "_ => return Ok(None),\n}))\n}\n");
        deleteTree(content.resolve("src/plugins"));
        RustFacade.writeAll(content, top);
        // The workspace (the repository's, at the root) leaves Java's wrapping int arithmetic unchecked in each of the
        // plugin crates.
        Path workspace = checkout.resolve("Cargo.toml");
        String cargo = Files.readString(workspace);
        int from = cargo.indexOf(PROFILES_BEGIN);
        int to = cargo.indexOf(PROFILES_END);
        if (from < 0 || to < from) {
            throw new IllegalStateException(workspace + " has no block between \"" + PROFILES_BEGIN + "\" and \"" + PROFILES_END + "\"");
        }
        StringBuilder profiles = new StringBuilder(PROFILES_BEGIN).append("\n");
        for (String c : crates) {
            for (String profile : List.of("dev", "release")) {
                profiles.append("[profile.").append(profile).append(".package.fastrsc-content-").append(c).append("]\noverflow-checks = false\n");
            }
        }
        Files.writeString(workspace, cargo.substring(0, from) + profiles + cargo.substring(to));
        StringBuilder fields = new StringBuilder("\n/// A plugin under each trigger it implements.\n#[derive(Clone, Default)]\npub struct Triggers {\n");
        for (String t : allTriggers) {
            facade.type(t);
            String simple = t.substring(t.lastIndexOf('.') + 1);
            fields.append("pub ").append(RustNames.snake(simple.substring(0, simple.length() - "Trigger".length()))).append(": Option<std::rc::Rc<dyn ")
                    .append(RustNames.snake(simple)).append("::").append(simple).append(">>,\n");
        }
        facade.translated.put("api::plugins::triggers", fields.append("}\n").toString());
        Map<String, String> api = facade.files();
        api.put("api/plugins/triggers/mod.rs", api.get("api/plugins/triggers/mod.rs").replace(fields, "") + fields);
        for (String generated : List.of("api", "rt", "ext")) {
            deleteTree(checkout.resolve("rust/content-api/src").resolve(generated));
        }
        RustFacade.writeAll(checkout.resolve("rust/content-api/src"), api);

        StringBuilder r = new StringBuilder();
        r.append("plugin files\t").append(model.pluginUnits.size()).append('\n');
        r.append("plugin files with no unsupported construct\t").append(model.pluginUnits.size() - unsupported.keySet().stream().filter(k -> !k.startsWith("content-api:")).count()).append('\n');
        r.append("methods that wait (async)\t").append(model.async.size()).append('\n');
        r.append("async methods in a cycle (boxed calls)\t").append(model.cycle.size()).append('\n');
        r.append("marker files\t").append(markerFiles).append("\nmarkers\t").append(markerCount).append('\n');
        r.append("marker mismatches\t").append(markers.isEmpty() ? "none" : "\n" + markers).append('\n');
        int stubs = 0;
        Map<String, Integer> areas = new TreeMap<>();
        for (Map.Entry<String, Map<String, RustFacade.Stub>> e : facade.methods.entrySet()) {
            stubs += e.getValue().size();
            areas.merge(area(e.getKey()), e.getValue().size(), Integer::sum);
        }
        int fieldStubs = 0;
        for (Map.Entry<String, Map<String, RustFacade.FieldStub>> e : facade.fields.entrySet()) {
            fieldStubs += e.getValue().size();
            areas.merge(area(e.getKey()), e.getValue().size(), Integer::sum);
        }
        r.append("facade types\t").append(facade.usedTypes.size()).append("\nfacade methods and constructors\t").append(stubs)
                .append("\nfacade fields\t").append(fieldStubs).append('\n');
        r.append("facade members written by hand (eng)\t").append(facade.forwarded.size()).append("\nfacade members not built\t")
                .append(facade.notBuilt.size()).append('\n');
        java.util.Set<String> unreached = new java.util.TreeSet<>(RustFacade.built);
        unreached.removeAll(facade.forwarded);
        r.append("hand-written functions no signature calls\t").append(unreached.isEmpty() ? "none" : String.join(", ", unreached)).append('\n');
        // The work queue: each member with no body, most called first.
        StringBuilder queue = new StringBuilder("# The facade members with no body yet (a not_built), by the call sites the translated plugins and core\n"
                + "# classes have of them, most called first: written by tools/content-tools (RustPort).\n");
        facade.notBuilt.entrySet().stream()
                .sorted(Map.Entry.<String, Integer>comparingByValue().reversed().thenComparing(Map.Entry.comparingByKey()))
                .forEach(e -> queue.append(e.getValue()).append('\t').append(e.getKey()).append('\n'));
        Files.writeString(checkout.resolve("rust/content-api/not-built.tsv"), queue.toString());
        r.append("\n# facade members by area\n");
        areas.forEach((k, v) -> r.append(v).append('\t').append(k).append('\n'));
        r.append("\n# constructs\n");
        met.forEach((k, v) -> r.append(v).append('\t').append(k).append('\n'));
        r.append("\n# unsupported, by file\n");
        unsupported.forEach((k, v) -> r.append(k).append('\t').append(v.size()).append('\t').append(String.join("; ", v)).append('\n'));
        Files.writeString(report, r.toString());
    }

    private static final String WRITTEN = "// Written by tools/content-tools (RustPort); not edited by hand.\n";
    private static final String PROFILES_BEGIN = "# The plugin crates' profiles, written by tools/content-tools (RustPort).";
    private static final String PROFILES_END = "# The end of the plugin crates' profiles.";

    /** What a mechanical translation of Java leaves that rustc and clippy would have a person tidy: allowed, crate-wide. */
    private static final String ALLOW = """
            // What a mechanical translation of Java leaves, and rustc and clippy would have a person tidy.
            #![allow(
                unused_variables,
                unused_mut,
                unused_imports,
                unused_parens,
                unused_assignments,
                unused_labels,
                unreachable_code,
                unreachable_patterns,
                dead_code,
                non_snake_case,
                non_camel_case_types,
                non_upper_case_globals,
                clippy::all
            )]
            """;

    private static final String WRAP = """
            //! The translated plugins write Java's `int` arithmetic with the plain operators, so the profile this crate is built
            //! in must leave overflow unchecked (the workspace's `profile.*.package` tables, which RustPort writes). This fails,
            //! by a panic, where it does not.

            use std::hint::black_box;

            #[test]
            fn int_arithmetic_wraps_as_javas_does() {
                assert_eq!(black_box(i32::MAX) + black_box(1), i32::MIN);
                assert_eq!(black_box(i32::MIN) - black_box(1), i32::MAX);
                assert_eq!(black_box(65_536) * black_box(65_536), 0);
                assert_eq!(black_box(i64::MAX) + black_box(1_i64), i64::MIN);
                assert_eq!(-black_box(i32::MIN), i32::MIN);
            }
            """;

    /** Every plugin file as its module's text, each written for the crate it is dealt to. */
    private static Map<String, String> plugins(RustModel model, RustTypes types, RustFacade facade, Sources src, Map<String, Integer> met,
            Map<String, List<String>> unsupported, StringBuilder markers, int[] markerCounts, StringBuilder table, java.util.Set<String> allTriggers) throws IOException {
        Map<String, String> pluginFiles = new TreeMap<>();
        for (Map.Entry<String, CompilationUnit> e : model.pluginUnits.entrySet()) {
            CompilationUnit cu = e.getValue();
            TypeDeclaration<?> top = cu.getPrimaryType().orElse(cu.getType(0));
            String qn = top.getFullyQualifiedName().orElseThrow();
            RustEmit emit = new RustEmit(model, types, facade, RustTypes.crateOf(qn), met);
            String text = emit.unit(cu);
            pluginFiles.put(types.module(qn), text);
            if (!emit.unsupported.isEmpty()) {
                unsupported.put(e.getKey(), emit.unsupported);
            }
            String java = Files.readString(src.plugins.resolve(e.getKey()));
            Map<String, Integer> want = markersOf(java);
            Map<String, Integer> have = markersOf(text);
            if (!want.isEmpty()) {
                markerCounts[0]++;
            }
            for (int n : want.values()) {
                markerCounts[1] += n;
            }
            if (!want.equals(have)) {
                markers.append(e.getKey()).append(": Java ").append(want).append(", Rust ").append(have).append('\n');
            }
            pluginEntry(types, top, qn, table, allTriggers);
        }
        return pluginFiles;
    }

    /**
     * Deals the plugin files out to crates, and answers each module's crate. A file's crate is its package's
     * ({@code authentic-npcs}, {@code authentic-quests-members}, {@code custom}); but a file that one of another
     * package names is in {@code common} with the shared package, and so is every file such a file names: each crate
     * then needs only {@code common}, and Java's cycles between packages stay inside it.
     */
    private static Map<String, String> deal(RustModel model, RustTypes types, Map<String, String> whole) {
        Map<String, java.util.Set<String>> names = new TreeMap<>();
        Pattern path = Pattern.compile("crate::(plugins::[a-z_0-9:]+)");
        for (Map.Entry<String, String> e : whole.entrySet()) {
            java.util.Set<String> to = names.computeIfAbsent(e.getKey(), k -> new java.util.TreeSet<>());
            Matcher m = path.matcher(e.getValue());
            while (m.find()) {
                String module = m.group(1);
                while (!module.isEmpty() && !whole.containsKey(module)) {
                    module = module.contains("::") ? module.substring(0, module.lastIndexOf("::")) : "";
                }
                if (!module.isEmpty() && !module.equals(e.getKey())) {
                    to.add(module);
                }
            }
        }
        java.util.Set<String> common = new java.util.TreeSet<>();
        java.util.ArrayDeque<String> todo = new java.util.ArrayDeque<>();
        for (Map.Entry<String, java.util.Set<String>> e : names.entrySet()) {
            if (packageCrate(e.getKey()).equals("common") && common.add(e.getKey())) {
                todo.add(e.getKey());
            }
            for (String named : e.getValue()) {
                if (!packageCrate(named).equals(packageCrate(e.getKey())) && common.add(named)) {
                    todo.add(named);
                }
            }
        }
        while (!todo.isEmpty()) {
            for (String named : names.get(todo.removeFirst())) {
                if (common.add(named)) {
                    todo.add(named);
                }
            }
        }
        Map<String, String> crateOfModule = new TreeMap<>();
        for (Map.Entry<String, CompilationUnit> e : model.pluginUnits.entrySet()) {
            String qn = e.getValue().getPrimaryType().orElse(e.getValue().getType(0)).getFullyQualifiedName().orElseThrow();
            String module = types.module(qn);
            String crate = common.contains(module) ? "common" : packageCrate(module);
            crateOfModule.put(module, crate);
            RustTypes.CRATES.put(qn, crate);
        }
        return crateOfModule;
    }

    /** The crate of a module's package: the top-level one, authentic's by its packages, its quests by theirs. */
    private static String packageCrate(String module) {
        String[] p = module.split("::");
        if (p[1].equals("shared")) {
            return "common";
        }
        int depth = !p[1].equals("authentic") ? 1 : p[2].equals("quests") && p.length > 4 ? 3 : 2;
        return String.join("-", java.util.Arrays.copyOfRange(p, 1, Math.min(1 + depth, p.length - 1)));
    }

    private static void deleteTree(Path dir) throws IOException {
        if (!Files.exists(dir)) {
            return;
        }
        try (var walk = Files.walk(dir)) {
            for (Path p : walk.sorted(java.util.Comparator.reverseOrder()).toList()) {
                Files.delete(p);
            }
        }
    }

    private static String area(String qn) {
        String[] p = qn.split("\\.");
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < p.length - 1 && !Character.isUpperCase(p[i].charAt(0)); i++) {
            b.append(b.length() == 0 ? "" : ".").append(p[i]);
        }
        return b.toString();
    }

    private static Map<String, Integer> markersOf(String text) {
        Map<String, Integer> out = new TreeMap<>();
        Matcher m = MARKER.matcher(text);
        while (m.find()) {
            out.merge(m.group(1), 1, Integer::sum);
        }
        return out;
    }

    /** The fields of the registry's plugin beside its triggers, each with the type whose implementors fill it. */
    private static final String[][] REGISTERED = {
        {"mini_game", RustModel.API + "plugins.MiniGameInterface"},
        {"quest", RustModel.API + "plugins.QuestInterface"},
        {"registrar", RustModel.API + "plugins.AbstractRegistrar"},
        {"shop", RustModel.API + "plugins.AbstractShop"},
        {"resumer", RustModel.API + "content.ResumableCrossings.Resumer"},
    };

    /** A table arm for a concrete top-level class with a public constructor of no arguments, as the build's pluginMaker lists them. */
    private static void pluginEntry(RustTypes types, TypeDeclaration<?> top, String qn, StringBuilder table, java.util.Set<String> all) {
        if (!(top instanceof ClassOrInterfaceDeclaration c) || c.isInterface() || c.isAbstract()) {
            return;
        }
        boolean constructible = c.getConstructors().isEmpty() || c.getConstructors().stream().anyMatch(k -> k.isPublic() && k.getParameters().isEmpty());
        if (!constructible) {
            return;
        }
        java.util.Set<String> triggers = new java.util.TreeSet<>();
        java.util.Set<String> ancestors = new java.util.HashSet<>();
        try {
            for (var a : c.resolve().getAllAncestors()) {
                ancestors.add(a.getQualifiedName());
                if (RustModel.isTrigger(a.getQualifiedName())) {
                    triggers.add(a.getQualifiedName());
                }
            }
        } catch (RuntimeException | StackOverflowError e) {
            return;
        }
        String path = RustTypes.root(qn, "content") + types.module(qn) + "::" + types.rustName(qn);
        table.append('"').append(qn).append("\" => {\nlet p = ").append(path).append("::new(cx)?;\ncx.register_plugin(p.clone());\n")
                .append("Plugin { name: \"").append(qn).append("\", triggers: Triggers {\n");
        all.addAll(triggers);
        for (String t : triggers) {
            String simple = t.substring(t.lastIndexOf('.') + 1);
            table.append(RustNames.snake(simple.substring(0, simple.length() - "Trigger".length()))).append(": Some(p.clone()),\n");
        }
        table.append("@REST ").append(triggers.size()).append("@}, instance: p.clone()");
        // What the registry registers of a plugin as it loads (PluginHandler.java:82-114), and what resumes a crossing.
        for (String[] role : REGISTERED) {
            table.append(", ").append(role[0]).append(": ").append(ancestors.contains(role[1]) ? "Some(p.clone())" : "None");
        }
        table.append(" }\n}\n");
    }
}
